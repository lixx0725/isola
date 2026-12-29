//! 单次模拟指令。只在内存构建快照，既不修改地点也不落入天气缓存。
use isola_core::weather::{Day, Forecast, Hour, Sample, Warning};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// 临时测试天气，参数互斥。
#[derive(clap::Args)]
#[command(group(clap::ArgGroup::new("source").required(true).args(["scene","json","file","clear"])))]
pub struct Mock {
    /// 内建场景。
    #[arg(value_enum)]
    scene: Option<Scene>,
    /// 覆盖模拟字段的 JSON 对象。
    #[arg(long)]
    json: Option<String>,
    /// UTF-8 场景文件。
    #[arg(long)]
    file: Option<PathBuf>,
    /// 立即撤销。
    #[arg(long)]
    clear: bool,
    /// 存活时间，例如 30s、10m。
    #[arg(long,default_value="10m",value_parser=seconds)]
    ttl: u32,
}
/// 支持的测试场景。
#[derive(Default, Clone, Copy, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
enum Scene {
    /// 无降水。
    #[default]
    Cloudy,
    /// 即将降水。
    Soon,
    /// 正在降雨。
    Rain,
    /// 正在降雪。
    Snow,
    /// 官方预警的模拟样式。
    Alert,
}
/// 只允许可展示字段，不接受 URL、密钥、文件路径或任意时间戳。
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Input {
    /// 基础场景。
    scene: Scene,
    /// 模拟城市。
    city: Option<String>,
    /// 主温度。
    temperature: Option<i16>,
    /// 自定义预警标题。
    title: Option<String>,
    /// 预警说明。
    detail: Option<String>,
    /// 级别 1 至 4。
    rank: Option<u8>,
}
/// 进程间一次性消息。
#[derive(Serialize, Deserialize)]
struct Packet {
    /// 指令有效期，禁止重启重放。
    sent: i64,
    /// 模拟结束时间。
    end: i64,
    /// 空值表示清除。
    input: Option<Input>,
}
fn seconds(s: &str) -> Result<u32, String> {
    let (n, k) = if let Some(n) = s.strip_suffix('m') {
        (n, 60)
    } else {
        (s.strip_suffix('s').unwrap_or(s), 1)
    };
    n.parse::<u32>()
        .ok()
        .and_then(|n| n.checked_mul(k))
        .filter(|n| (1..=3600).contains(n))
        .ok_or_else(|| "Expected 1s to 60m".into())
}
impl Mock {
    /// 文件和行内对象使用同一套校验。
    fn packet(self, now: i64) -> Result<Packet, String> {
        let input = if self.clear {
            None
        } else if let Some(scene) = self.scene {
            Some(Input {
                scene,
                ..Default::default()
            })
        } else {
            let text = if let Some(path) = self.file {
                if std::fs::metadata(&path)
                    .map_err(|_| "Cannot open scenario")?
                    .len()
                    > 16384
                {
                    return Err("Scenario too large".into());
                }
                std::fs::read_to_string(path).map_err(|_| "Cannot read scenario")?
            } else {
                self.json.ok_or("Missing scenario")?
            };
            let text = text.trim_start_matches('\u{feff}');
            if text.len() > 16384 || !text.trim_start().starts_with('{') {
                return Err("Expected a small JSON object".into());
            }
            let input: Input = serde_json::from_str(text).map_err(|_| "Invalid scenario JSON")?;
            input.validate()?;
            Some(input)
        };
        Ok(Packet {
            sent: now,
            end: now + i64::from(self.ttl),
            input,
        })
    }
    /// 先原子写入再通知，未运行时撤回指令。
    #[cfg(windows)]
    pub fn send(self, root: &std::path::Path) -> Result<String, String> {
        let packet = self.packet(jiff::Timestamp::now().as_second())?;
        let path = root.join("runtime/mock/weather.json");
        crate::settings::write(
            &path,
            &serde_json::to_string(&packet).map_err(|_| "Invalid mock")?,
            false,
        )
        .map_err(|_| "Cannot submit mock")?;
        if !isola_platform::notify_running() {
            let _ = std::fs::remove_file(path);
            return Err("Start Isola first".into());
        }
        Ok("Simulation requested".into())
    }
}
impl Input {
    fn validate(&self) -> Result<(), String> {
        if !(1..=4).contains(&self.rank.unwrap_or(3))
            || !(-100..=100).contains(&self.temperature.unwrap_or(16))
            || [(&self.city, 24), (&self.title, 48), (&self.detail, 2048)]
                .iter()
                .any(|(s, max)| {
                    s.as_ref().is_some_and(|s| {
                        s.chars().count() > *max || s.chars().any(char::is_control)
                    })
                })
        {
            return Err("Invalid mock values".into());
        }
        Ok(())
    }
    /// 相对当前时间生成预报，避免固定日期导致演示数据过期。
    fn build(self, t: i64, end: i64) -> Forecast {
        let temp = self.temperature.unwrap_or(16);
        let snow = matches!(self.scene, Scene::Snow);
        let wet = matches!(self.scene, Scene::Rain | Scene::Snow);
        let mut f = Forecast {
            simulated: true,
            name: self.city.unwrap_or_else(|| "示例".into()),
            temperature: Some(temp),
            condition: if snow {
                "小雪"
            } else if wet {
                "小雨"
            } else {
                "多云"
            }
            .into(),
            wet,
            observed: t,
            issued: t,
            feels: Some(temp - 2),
            humidity: Some(65),
            wind: "东北风2级".into(),
            air: Some("优 32".into()),
            ..Default::default()
        };
        let now = jiff::ZonedDateTime::now();
        for n in 0..7 {
            f.days.push(Day {
                label: now
                    .date()
                    .checked_add(jiff::Span::new().days(n))
                    .unwrap_or(now.date())
                    .to_string(),
                low: temp - 5 + n as i16 % 4,
                high: temp + 3 + n as i16 % 3,
                text: f.condition.clone(),
            });
            f.hours.push(Hour {
                at: t + 3600 * (n + 1),
                label: format!("{:02}:00", (i64::from(now.hour()) + n + 1) % 24),
                text: f.condition.clone(),
                temp: temp - n as i16 / 2,
            });
        }
        if wet || matches!(self.scene, Scene::Soon) {
            f.rain_until = end;
            f.intensity = wet.then_some(1.2);
            f.amount = wet.then_some(0.6);
            for i in 0..24 {
                f.samples.push(Sample {
                    at: t + 300 * i,
                    mm: if i < 9 && (wet || i >= 3) {
                        0.03 * (1 + i % 4) as f64
                    } else {
                        0.
                    },
                    snow,
                })
            }
        }
        if matches!(self.scene, Scene::Alert) {
            let rank = self.rank.unwrap_or(3);
            let (color, label) = [
                (0x62b6ff, "蓝"),
                (0xffd655, "黄"),
                (0xffa13a, "橙"),
                (0xff6264, "红"),
            ][rank as usize - 1];
            f.alerts.push(Warning {
                id: "mock".into(),
                origin: "mock".into(),
                issued: Some(t),
                title: self.title.unwrap_or_else(|| format!("暴雨{label}色预警")),
                detail: self
                    .detail
                    .unwrap_or_else(|| "仅用于界面测试，非真实气象信息。".into()),
                rank,
                color,
                expires: end,
            });
        }
        f
    }
}
/// 读取后立即清除一次性消息，不影响缓存读写。
#[cfg(windows)]
pub(super) fn receive(path: &std::path::Path) -> Option<Option<(Forecast, i64)>> {
    let raw = std::fs::read(path).ok()?;
    std::fs::remove_file(path).ok()?;
    let p: Packet = serde_json::from_slice(&raw).ok()?;
    let t = jiff::Timestamp::now().as_second();
    if !(0..=30).contains(&t.saturating_sub(p.sent)) {
        return None;
    }
    let Some(input) = p.input else {
        return Some(None);
    };
    input.validate().ok()?;
    if !(1..=3600).contains(&p.end.saturating_sub(t)) {
        return None;
    }
    Some(Some((input.build(t, p.end), p.end)))
}
#[test]
fn scenario_boundaries() {
    use clap::Parser;
    #[derive(Parser)]
    struct Args {
        #[command(flatten)]
        mock: Mock,
    }
    let parse = |a: &[&str]| {
        Args::try_parse_from(a)
            .map_err(|e| e.to_string())
            .and_then(|a| a.mock.packet(100))
    };
    let p = parse(&["mock", "alert", "--ttl", "2m"]).unwrap();
    assert_eq!(p.end, 220);
    let f = p.input.unwrap().build(100, p.end);
    assert!(f.simulated && f.primary(101).is_some() && f.primary(220).is_none());
    assert!(parse(&["mock", "--clear", "rain"]).is_err());
    assert!(parse(&["mock", "--json", r#"{"rank":0}"#]).is_err());
    assert!(
        parse(&["mock", "--json", r#"{"scene":"rain","temperature":22}"#])
            .unwrap()
            .input
            .unwrap()
            .build(100, 700)
            .wet
    );
    assert!(parse(&["mock", "rain", "--ttl", "0s"]).is_err());
}
