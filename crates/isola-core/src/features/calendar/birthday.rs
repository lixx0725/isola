//! 公历生日不携带时区。仅在输入时检查是否晚于本地今天。
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// 只允许规范十位日期，避免日期时间被意外截断。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Birthday(Date);

impl TryFrom<String> for Birthday {
    type Error = &'static str;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse_at(&value, jiff::ZonedDateTime::now().date()).map_err(|_| "invalid_birthday")
    }
}
impl Birthday {
    /// 配置读写共用严格规则，测试可指定本地今天。
    pub(crate) fn parse_at(value: &str, today: Date) -> Result<Self, crate::config::Code> {
        use crate::config::Code;
        let date: Date = value.parse().map_err(|_| Code::InvalidDate)?;
        if value.len() != 10 || date.year() < 1 || date.to_string() != value {
            return Err(Code::InvalidDate);
        }
        if date > today {
            return Err(Code::FutureDate);
        }
        Ok(Self(date))
    }
}
impl From<Birthday> for String {
    fn from(value: Birthday) -> Self {
        value.0.to_string()
    }
}
impl Birthday {
    /// 闰日生日在平年按二月末处理。
    pub fn age_on(self, date: Date) -> Option<i16> {
        (date >= self.0
            && date.month() == self.0.month()
            && date.day() == self.0.day().min(date.days_in_month()))
        .then_some(date.year() - self.0.year())
    }
    /// 只在一周内提供提示，跨年同样有效。
    pub fn hint(self, date: Date) -> Option<String> {
        self.hint_within(date, 7)
    }
    /// 零天仍允许当天文案。
    pub fn hint_within(self, mut date: Date, limit: u16) -> Option<String> {
        for days in 0..=limit {
            if self.age_on(date).is_some() {
                return Some(match days {
                    0 => "生日快乐".into(),
                    1 => "明天生日".into(),
                    _ => format!("距生日 {days} 天"),
                });
            }
            date = date.tomorrow().ok()?;
        }
        None
    }
}
#[test]
fn dates_and_anniversaries() {
    for value in ["2000-2-01", "2021-02-29", "9999-01-01", "2000-01-01T12:00"] {
        assert!(Birthday::try_from(value.to_string()).is_err());
    }
    let b = Birthday::try_from("2000-02-29".to_string()).unwrap();
    assert_eq!(b.age_on("2025-02-28".parse().unwrap()), Some(25));
    assert_eq!(b.age_on("2024-02-28".parse().unwrap()), None);
    assert_eq!(b.age_on("2024-02-29".parse().unwrap()), Some(24));
    let b = Birthday::try_from("1990-01-01".to_string()).unwrap();
    assert_eq!(
        b.hint("2026-12-31".parse().unwrap()).as_deref(),
        Some("明天生日")
    );
}
