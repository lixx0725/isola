//! 单地点天气。配置、系统凭据、可丢弃缓存和请求计数独立保存。
#[cfg(windows)]
mod client;
mod data;
mod host;
#[cfg(windows)]
mod worker;
#[cfg(windows)]
pub use client::{Operation, prepare, run};
#[cfg(windows)]
pub use worker::{Request, start};

mod budget;
pub mod mock;
use budget::reserve;
use data::Feed;
use isola_core::config::weather::WeatherSettings;
use isola_core::weather::Forecast;
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::fs;
/// 顺序与缓存的时间戳、署名一一对应，零间隔表示关闭。
fn schedule(p: &WeatherSettings, locked: bool) -> [(Feed, u32); 6] {
    [
        (
            Feed::Current,
            if locked {
                p.current_minutes.max(60)
            } else {
                p.current_minutes
            },
        ),
        (
            Feed::Hourly,
            if p.hourly.enabled && !locked {
                p.hourly_minutes
            } else {
                0
            },
        ),
        (
            Feed::Daily,
            if p.daily.enabled && !locked {
                p.daily_minutes
            } else {
                0
            },
        ),
        (
            Feed::Alerts,
            if p.alert.enabled {
                p.alert.interval_minutes.max(if locked { 15 } else { 0 })
            } else {
                0
            },
        ),
        (
            Feed::Rain,
            if p.precipitation.enabled && !locked {
                p.precipitation.interval_minutes
            } else {
                0
            },
        ),
        (
            Feed::Air,
            if p.air_quality.enabled && !locked {
                60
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
    updated: [i64; 6],
    /// 各接口最近一次失败时间。
    failed: [i64; 6],
    /// 仍在生效的各条预警链和已提示的最高等级。
    warned: std::collections::BTreeMap<String, u8>,
    /// 降水提示冷却起点。
    rain_notice: i64,
}
impl Cache {
    /// 断网时保留上一次数据，失败后至少等待五分钟。
    fn due(&self, i: usize, minutes: u32, now: i64, force: bool) -> bool {
        let last = self.updated[i].max(self.failed[i]);
        if minutes == 0 {
            return false;
        }
        if last == 0 || last > now {
            return true;
        }
        let wait = if force {
            30
        } else if self.failed[i] > 0 {
            300
        } else {
            i64::from(minutes) * 60
        };
        now - last >= wait
    }
    /// 将服务发布时间与客户端成功获取时间分别用于判断新鲜度。
    fn received(&mut self, feed: Feed, i: usize, now: i64, minutes: u32) {
        let ttl = i64::from(minutes) * 60;
        let f = &mut self.forecast;
        f.expiry[i] = match feed {
            Feed::Current => now.min(f.observed) + ttl + 900,
            Feed::Rain => f.rain_until.min(now + ttl + 300),
            _ => now + ttl + 60,
        };
        self.updated[i] = now;
        self.failed[i] = 0;
    }
    /// 仅在新预警、等级上升或降水即将开始时提示。
    fn notify(&mut self, now: i64, feed: Feed, p: &WeatherSettings) -> bool {
        self.warned.retain(|id, _| {
            self.forecast
                .alerts
                .iter()
                .any(|w| w.origin == *id && w.expires > now)
        });
        if let Some(w) = self.forecast.primary(now) {
            if feed != Feed::Alerts || !p.alert.notify {
                return false;
            }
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
        if feed == Feed::Rain
            && p.precipitation.notify
            && self
                .forecast
                .upcoming(now, p.precipitation.advance_minutes)
                .is_some()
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
            assert_eq!(
                c.notify(101, Feed::Alerts, &WeatherSettings::default()),
                show
            );
            c = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
            assert!(!c.notify(102, Feed::Alerts, &WeatherSettings::default()));
        }
        assert!(c.forecast.primary(3701).is_none());
    }
    #[test]
    fn budget_and_rollover() {
        let d = tempfile::tempdir().unwrap();
        reserve(d.path(), 1, 1, 20261201).unwrap();
        assert!(reserve(d.path(), 1, 1, 20261201).is_err());
        reserve(d.path(), 1, 1, 20270101).unwrap();
        fs::write(d.path().join("usage.json"), "broken").unwrap();
        assert!(reserve(d.path(), 10, 10, 20270101).is_err());
    }
    #[test]
    fn independent_intervals() {
        let mut c = Cache::default();
        c.updated[0] = 100;
        assert!(!c.due(
            0,
            schedule(&WeatherSettings::default(), false)[0].1,
            500,
            false
        ));
        assert!(c.due(0, 20, 500, true));
        assert!(!c.due(0, 0, 500, true));
        let mut p = WeatherSettings::default();
        c.forecast.rain_until = 1200;
        c.forecast.samples = [900, 1200]
            .map(|at| isola_core::weather::Sample {
                at,
                mm: 0.2,
                snow: false,
            })
            .to_vec();
        p.precipitation.notify = false;
        assert!(!c.notify(450, Feed::Rain, &p));
        p.precipitation.notify = true;
        assert!(c.notify(500, Feed::Rain, &p));
        assert!(!c.notify(550, Feed::Rain, &p));
    }
    #[test]
    fn expiry_and_reconnection() {
        let mut c = Cache::default();
        c.forecast.observed = 100;
        c.received(Feed::Current, 0, 200, 15);
        assert!(!c.forecast.cached(300));
        assert!(c.forecast.cached(1900));
        assert!(!c.due(0, 15, 229, true));
        assert!(c.due(0, 15, 230, true));
        c.failed[0] = 1500;
        assert!(!c.due(0, 15, 1650, false));
        c.failed.fill(0);
        assert!(c.due(0, 15, 1650, false));
    }
    #[test]
    fn legacy_budget_preserved() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("usage.json"),
            r#"{"month":202612,"count":19999}"#,
        )
        .unwrap();
        reserve(dir.path(), 20000, 1000, 20261228).unwrap();
        assert!(reserve(dir.path(), 20000, 1000, 20261229).is_err());
    }
    #[test]
    fn lock_screen_and_limits() {
        let mut p = WeatherSettings::default();
        assert_eq!(schedule(&p, false).map(|r| r.1), [15, 30, 180, 5, 5, 0]);
        assert_eq!(schedule(&p, true).map(|r| r.1), [60, 0, 0, 15, 0, 0]);
        p.hourly.enabled = false;
        assert_eq!(schedule(&p, false)[1].1, 0);
        let dir = tempfile::tempdir().unwrap();
        let use_one = |day| reserve(dir.path(), 2, 1, day);
        use_one(20261201).unwrap();
        assert!(use_one(20261201).is_err());
        use_one(20261202).unwrap();
        assert!(use_one(20261203).is_err());
        use_one(20270101).unwrap();
    }
}
