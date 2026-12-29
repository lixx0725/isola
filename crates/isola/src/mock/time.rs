//! 离线格式化与实时模拟共享时钟模型。只接受有单位的正整数推进量。
use super::{MockProvider, Session};
use isola_core::{
    features::time::Readout,
    services::time::{Clock, MockClock},
};
use std::time::Duration;

/// 时间场景提供者不依赖时间组件的启用开关。
pub(super) struct TimeProvider;
/// 解析无歧义的时长，先检查乘法再创建 Duration。
fn duration(value: &str) -> Result<Duration, &'static str> {
    for (unit, scale) in [
        ("ms", 1),
        ("s", 1000),
        ("m", 60000),
        ("h", 3600000),
        ("d", 86400000),
    ] {
        if let Some(n) = value.strip_suffix(unit) {
            return n
                .parse::<u64>()
                .ok()
                .and_then(|v| v.checked_mul(scale))
                .filter(|v| *v > 0)
                .map(Duration::from_millis)
                .ok_or("Expected a positive duration");
        }
    }
    Err("Expected ms, s, m, h or d")
}
impl MockProvider for TimeProvider {
    fn name(&self) -> &'static str {
        "time"
    }
    fn scenarios(&self) -> &'static [&'static str] {
        &[
            "HH:mm:ss[.SSS] [--milliseconds]",
            "freeze YYYY-MM-DDTHH:mm:ss[.SSS]",
            "advance 5s",
            "status",
            "resume",
        ]
    }
    fn execute(
        &self,
        session: &Session,
        args: &[String],
    ) -> Result<String, Box<dyn std::error::Error>> {
        let words = args.iter().map(String::as_str).collect::<Vec<_>>();
        let clock = match words.as_slice() {
            ["freeze", value] => {
                let at = value
                    .parse()
                    .map_err(|_| "Expected a local date and time")?;
                session.edit(|_| Ok(Some(MockClock::freeze(at))))?
            }
            ["advance", amount] => {
                let by = duration(amount)?;
                session.edit(|old| {
                    let mut c = old.ok_or("Freeze time before advancing")?;
                    c.advance(by)?;
                    Ok(Some(c))
                })?
            }
            ["resume"] => session.edit(|_| Ok(None))?,
            ["status"] => session.current()?,
            [at] | [at, "--milliseconds"] => {
                let time = at
                    .parse()
                    .map_err(|_| "Expected HH:mm:ss or a time scenario")?;
                return Ok(Readout {
                    milliseconds: args.len() == 2,
                }
                .readout(time));
            }
            _ => return Err("Invalid time scenario. Try mock list".into()),
        };
        Ok(clock.map_or_else(
            || "System clock".into(),
            |c| format!("Frozen {}", c.sample().local),
        ))
    }
}
