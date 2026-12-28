//! 单地点天气。配置、系统凭据、可丢弃缓存和请求计数独立保存。
#[cfg(windows)]
mod client;
mod data;
#[cfg(windows)]
mod worker;
#[cfg(windows)]
pub use client::{Operation, prepare, run};
#[cfg(windows)]
pub use worker::{Request, start};

use crate::settings;
use data::Feed;
use isola_core::config::weather::WeatherSettings;
use isola_core::weather::Forecast;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

/// 本机所有进程共用月份与计数。
#[derive(Serialize, Deserialize)]
struct Usage {
    /// 本地年月。
    month: i32,
    /// 本月已预留的请求次数。
    count: u32,
}
/// 先计数再发请求，跨进程锁独立于被原子替换的数据文件。损坏时停止请求。
fn reserve(dir: &Path, limit: u32, month: i32) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let guard = fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("requests.lock"))?;
    guard.lock()?;
    let path = dir.join("usage.json");
    let mut usage: Usage = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Usage { month, count: 0 },
        Err(e) => return Err(e),
    };
    if month > usage.month {
        usage = Usage { month, count: 0 }
    }
    if usage.count >= limit {
        return Err(io::Error::other("Local weather request limit reached"));
    }
    usage.count += 1;
    settings::write(&path, &serde_json::to_string(&usage)?, false)
}

/// 顺序与缓存的时间戳、署名一一对应，零间隔表示关闭。
fn schedule(p: &WeatherSettings) -> [(Feed, u32); 5] {
    [
        (Feed::Current, p.current_minutes),
        (Feed::Hourly, p.hourly_minutes),
        (Feed::Daily, p.daily_minutes),
        (
            Feed::Alerts,
            if p.alert.enabled {
                p.alert.interval_minutes
            } else {
                0
            },
        ),
        (
            Feed::Rain,
            if p.precipitation.enabled {
                p.precipitation.interval_minutes
            } else {
                0
            },
        ),
    ]
}
/// 只保存当前地点。序列化提醒记录，避免重启重复弹出。
#[derive(Default, Serialize, Deserialize)]
struct Cache {
    /// 最近有效数据。
    forecast: Forecast,
    /// 各接口上次成功时间。
    updated: [i64; 5],
    /// 各接口最近一次失败时间。
    failed: [i64; 5],
    /// 仍在生效的各条预警链和已提示的最高等级。
    warned: std::collections::BTreeMap<String, u8>,
    /// 降水提示冷却起点。
    rain_notice: i64,
}
impl Cache {
    /// 断网时保留上一次数据，失败后至少等待五分钟。
    fn due(&self, i: usize, minutes: u32, now: i64, force: bool) -> bool {
        let last = self.updated[i].max(self.failed[i]);
        minutes > 0
            && (last == 0
                || last > now
                || now - last
                    >= if force {
                        30
                    } else if self.failed[i] > 0 {
                        300
                    } else {
                        i64::from(minutes) * 60
                    })
    }
    /// 仅在新预警、等级上升或降水即将开始时提示。
    fn notify(&mut self, now: i64) -> bool {
        self.warned.retain(|id, _| {
            self.forecast
                .alerts
                .iter()
                .any(|w| w.origin == *id && w.expires > now)
        });
        if let Some(w) = self.forecast.primary(now) {
            if self
                .warned
                .get(&w.origin)
                .is_some_and(|rank| *rank >= w.rank)
            {
                return false;
            }
            self.warned.insert(w.origin.clone(), w.rank);
            return true;
        }
        if self
            .forecast
            .rain
            .as_ref()
            .is_some_and(|(at, _)| (1..=1800).contains(&(at - now)))
            && (self.rain_notice == 0 || now - self.rain_notice >= 3600)
        {
            self.rain_notice = now;
            return true;
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn warning_updates_do_not_replay() {
        let mut c = Cache::default();
        for (id, old, color, show) in [
            ("a", "", "blue", true),
            ("b", "a", "blue", false),
            ("c", "b", "orange", true),
        ] {
            let v = serde_json::json!({"alerts":[{"id":id,"messageType":{"supersedes":[old]},"color":{"code":color}}]});
            data::apply(&mut c.forecast, Feed::Alerts, 3, &v, 100).unwrap();
            assert_eq!(c.notify(101), show);
            c = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
            assert!(!c.notify(102));
        }
        assert!(c.forecast.primary(3701).is_none());
    }
    #[test]
    fn budget_and_rollover() {
        let d = tempfile::tempdir().unwrap();
        reserve(d.path(), 1, 202612).unwrap();
        assert!(reserve(d.path(), 1, 202612).is_err());
        reserve(d.path(), 1, 202701).unwrap();
        fs::write(d.path().join("usage.json"), "broken").unwrap();
        assert!(reserve(d.path(), 10, 202701).is_err());
    }
    #[test]
    fn independent_intervals() {
        let mut c = Cache::default();
        c.updated[0] = 100;
        assert!(!c.due(0, schedule(&WeatherSettings::default())[0].1, 500, false));
        assert!(c.due(0, 20, 500, true));
        assert!(!c.due(0, 0, 500, true));
        c.forecast.rain = Some((900, "雨".into()));
        assert!(c.notify(500));
        assert!(!c.notify(550));
    }
}
