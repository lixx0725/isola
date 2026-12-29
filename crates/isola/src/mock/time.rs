//! 离线格式化与实时模拟共享时钟模型。只接受有单位的正整数推进量。
use super::{MockProvider, Session};
use isola_components::time::Readout;
use isola_core::services::time::{Clock, MockClock};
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
            "freeze YYYY-MM-DD HH:mm:ss[.SSS]",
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
        // 设计约定：修改会话前完成所有可能失败的配置读取，损坏的配置也允许 resume。
        let effective = match words.as_slice() {
            ["freeze" | "advance" | "status", ..] => zone(session)?,
            _ => jiff::tz::TimeZone::UTC,
        };
        let clock = match words.as_slice() {
            ["freeze", parts @ ..] => {
                let at = parse_freeze(parts, effective.clone())?;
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
            |c| {
                format!(
                    "Frozen {}",
                    c.sample().now.with_time_zone(effective).datetime()
                )
            },
        ))
    }
}

/// 冻结和查询均使用当前配置指定的时区。
fn zone(session: &Session) -> Result<jiff::tz::TimeZone, Box<dyn std::error::Error>> {
    Ok(crate::config::load(&session.config)?
        .system
        .time
        .zone()?
        .unwrap_or_else(jiff::tz::TimeZone::system))
}
/// 设计约定：终端可以拆词或保留引号。只接收完整本地时间，避免静默丢弃时区。
fn parse_freeze(
    parts: &[&str],
    zone: jiff::tz::TimeZone,
) -> Result<jiff::ZonedDateTime, &'static str> {
    let invalid = "Expected YYYY-MM-DD HH:mm:ss[.SSS] or YYYY-MM-DDTHH:mm:ss[.SSS]";
    let (date, time) = match parts {
        [date, time] => (*date, *time),
        [value] => value.trim().split_once(['T', 't', ' ']).ok_or(invalid)?,
        _ => return Err(invalid),
    };
    let time = time.trim();
    let (hms, ms) = time.split_once('.').unwrap_or((time, ""));
    if date.len() != 10
        || hms.len() != 8
        || time.ends_with('.')
        || ms.len() > 3
        || !ms.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(invalid);
    }
    let dt = format!("{date}T{time}")
        .parse::<jiff::civil::DateTime>()
        .map_err(|_| invalid)?;
    zone.to_ambiguous_zoned_datetime(dt)
        .unambiguous()
        .map_err(|_| "Ambiguous or nonexistent local time")
}

#[test]
fn freeze_inputs() {
    let parse = |v: &[&str]| parse_freeze(v, jiff::tz::TimeZone::UTC);
    let at = parse(&["2027-01-01", "07:59:50"]).unwrap();
    for arg in [
        "2027-01-01T07:59:50",
        "2027-01-01 07:59:50",
        "2027-01-01  07:59:50.000",
    ] {
        assert_eq!(parse(&[arg]).unwrap(), at);
    }
    for arg in [
        "2027-02-29 07:59:50",
        "2027-01-01 25:00:00",
        "2027-01-01",
        "2027-01-01T07:59:50Z",
    ] {
        assert!(parse(&[arg]).is_err());
    }
}
