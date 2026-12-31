//! 月历快速定位与日期边界。
use jiff::{Span, civil::Date};

/// 导航失败保留原选择，输入框就地呈现错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JumpError {
    /// 格式错误或不存在的日号。
    Invalid,
    /// 超过可浏览范围。
    Range,
}
use JumpError::{Invalid, Range};

/// 公历显示范围。加月或加年时 Jiff 自动夹到目标月末。
pub fn shift(date: Date, span: Span) -> Result<Date, JumpError> {
    let next = date.checked_add(span).map_err(|_| Range)?;
    bounded(next)
}
/// 年份边界同样约束步进。
fn bounded(d: Date) -> Result<Date, JumpError> {
    if (1900..=2100).contains(&d.year()) {
        Ok(d)
    } else {
        Err(Range)
    }
}
/// 按公历验证年月日。
fn build(year: i16, m: &str, d: &str) -> Result<Date, JumpError> {
    if m.len() > 2 || d.len() > 2 {
        return Err(Invalid);
    }
    if !(1900..=2100).contains(&year) {
        return Err(Range);
    }
    Date::new(
        year,
        m.parse().map_err(|_| Invalid)?,
        d.parse().map_err(|_| Invalid)?,
    )
    .map_err(|_| Invalid)
}
/// 有符号偏移始终相对今天。无单位按天计算，超大输入不得触发整数溢出。
fn relative(text: &str, today: Date) -> Result<Date, JumpError> {
    let (number, unit) = match text.as_bytes().last() {
        Some(b @ (b'w' | b'm' | b'y' | b'd')) => (&text[..text.len() - 1], *b),
        _ => (text, b'd'),
    };
    let n = number.parse::<i64>().map_err(|_| Invalid)?;
    let span = match unit {
        b'y' => Span::new().try_years(n),
        b'm' => Span::new().try_months(n),
        b'w' => Span::new().try_weeks(n),
        _ => Span::new().try_days(n),
    }
    .map_err(|_| Range)?;
    shift(today, span)
}
/// 单独日号取当前浏览月，月日取今天所在年份。年份或年月缺省为首日。
pub fn parse(text: &str, today: Date, selected: Date) -> Result<Date, JumpError> {
    let text = text.trim();
    if text.is_empty() || !text.is_ascii() || text.len() > 16 {
        return Err(Invalid);
    }
    if text.eq_ignore_ascii_case("today") {
        return bounded(today);
    }
    if text.starts_with(['+', '-']) {
        return relative(&text.to_ascii_lowercase(), today);
    }
    let year = |s: &str| s.parse::<i16>().map_err(|_| Invalid);
    let parts = text.split(['-', '/', '.']).collect::<Vec<_>>();
    if parts
        .iter()
        .any(|s| s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()))
    {
        return Err(Invalid);
    }
    match parts.as_slice() {
        [s] => match s.len() {
            1 | 2 => build(selected.year(), &selected.month().to_string(), s),
            4 => build(year(s)?, "1", "1"),
            6 => build(year(&s[..4])?, &s[4..], "1"),
            8 => build(year(&s[..4])?, &s[4..6], &s[6..]),
            _ => Err(Invalid),
        },
        [y, m] if y.len() == 4 => build(year(y)?, m, "1"),
        [m, d] => build(today.year(), m, d),
        [y, m, d] if y.len() == 4 => build(year(y)?, m, d),
        _ => Err(Invalid),
    }
}
/// 计算自然日差，不让夏令时改变相对天数。
pub fn distance(today: Date, date: Date) -> String {
    let days = today.duration_until(date).as_secs() / 86400;
    match days.cmp(&0) {
        std::cmp::Ordering::Less => format!("{} 天前", -days),
        std::cmp::Ordering::Greater => format!("{days} 天后"),
        _ => String::new(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jump_formats() {
        let now = "2026-12-28".parse().unwrap();
        let selected = "2028-02-10".parse().unwrap();
        for (text, expected) in [
            ("2027", "2027-01-01"),
            ("2027-5", "2027-05-01"),
            ("202705", "2027-05-01"),
            ("20270508", "2027-05-08"),
            ("2027/05/08", "2027-05-08"),
            ("2027-5-8", "2027-05-08"),
            ("05-08", "2026-05-08"),
            ("5.8", "2026-05-08"),
            ("29", "2028-02-29"),
            ("today", "2026-12-28"),
            ("+7", "2027-01-04"),
            ("-30", "2026-11-28"),
            ("+2w", "2027-01-11"),
            ("+3m", "2027-03-28"),
            ("+1y", "2027-12-28"),
        ] {
            assert_eq!(
                parse(text, now, selected).unwrap().to_string(),
                expected,
                "{text}"
            );
        }
        for text in [
            "",
            "1899",
            "2101",
            "2026-02-29",
            "-",
            "0",
            "1/2/3",
            "2026-13",
            "20260132",
            "-99999999999999y",
            "一月",
            "2026..1",
        ] {
            assert!(parse(text, now, selected).is_err(), "{text}")
        }
        assert_eq!(distance(now, parse("+7", now, selected).unwrap()), "7 天后");
        assert_eq!(
            distance(now, parse("-30", now, selected).unwrap()),
            "30 天前"
        );
    }
    #[test]
    fn month_boundaries() {
        let d = "2024-01-31".parse().unwrap();
        let leap = shift(d, Span::new().months(1)).unwrap();
        assert_eq!(leap.to_string(), "2024-02-29");
        assert_eq!(
            shift(leap, Span::new().years(1)).unwrap().to_string(),
            "2025-02-28"
        );
        assert_eq!(
            shift("2100-12-31".parse().unwrap(), Span::new().days(1)),
            Err(Range)
        );
    }
}
