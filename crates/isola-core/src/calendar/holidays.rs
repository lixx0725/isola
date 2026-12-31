//! 年度安排只记录公告中的例外。完整校验后再替换，错误文件不会污染现有索引。
use jiff::civil::Date;
use serde::Deserialize;
use std::collections::BTreeMap;

/// 公告元数据，便于人工复核。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    /// 公告标题。
    title: String,
    /// 公告文号。
    document: String,
    /// 发布日期。
    published_at: String,
}
/// 一个放假区间，可涵盖多个节日。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Period {
    /// 与中文名称无关的标识。
    id: String,
    /// 展示名称。
    name: String,
    /// 放假首日，包含当天。
    start: String,
    /// 放假末日，包含当天。
    end: String,
    /// 放假前后需要补班的日子。
    #[serde(default)]
    workdays: Vec<String>,
}
/// 年度文件格式与应用版本独立演进。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Year {
    /// 当前支持格式一。
    schema_version: u16,
    /// 公告适用年份。
    year: i16,
    /// 同年只接受更高修订号。
    revision: u32,
    /// 公告依据。
    source: Source,
    /// 放假及调休安排。
    holidays: Vec<Period>,
}
/// 每日工作状态不受农历节日名称影响。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DayKind {
    /// 已知年份内的普通工作日。
    Work,
    /// 已知年份内的普通周末。
    Weekend,
    /// 官方连休区间。
    Rest {
        /// 对应假期名称。
        name: String,
        /// 从一开始的天数。
        index: usize,
        /// 整个假期的自然日数。
        total: usize,
    },
    /// 公告明确指定的上班日。
    Makeup,
    /// 未覆盖年份，不能为工作日闹钟提供确定结论。
    Unknown,
}
/// 日历和后续工作日闹钟共享的只读查询索引。
#[derive(Default, Clone, PartialEq, Eq)]
pub struct Holidays {
    /// 读取失败的年份与没有年度文件分开提示，不改变已校验的索引。
    pub invalid: std::collections::BTreeSet<i16>,
    /// 已通过校验的年度修订号。
    revisions: BTreeMap<i16, u32>,
    /// 日期到公告年份和具体例外的映射。
    days: BTreeMap<Date, (i16, DayKind)>,
}
/// 只接受完整的公历日期。
fn parse(s: &str) -> Result<Date, &'static str> {
    let d: Date = s.parse().map_err(|_| "invalid_date")?;
    if d.to_string() != s {
        return Err("invalid_date");
    }
    Ok(d)
}
impl Holidays {
    /// 允许跨年连休。对同一日期的多个归属拒绝猜测，保留原始数据。
    pub fn install(&mut self, year: i16, text: &str) -> Result<bool, &'static str> {
        let file: Year = serde_json::from_str(text).map_err(|_| "invalid_json")?;
        if file.schema_version != 1
            || file.year != year
            || !(1900..=2100).contains(&year)
            || file.revision == 0
            || file.holidays.is_empty()
            || file.source.title.trim().is_empty()
            || file.source.document.trim().is_empty()
        {
            return Err("invalid_header");
        }
        parse(&file.source.published_at)?;
        if self
            .revisions
            .get(&year)
            .is_some_and(|r| *r >= file.revision)
        {
            return Ok(false);
        }
        let mut days = BTreeMap::new();
        for h in file.holidays {
            let mut d = parse(&h.start)?;
            let end = parse(&h.end)?;
            if d > end
                || (d.year() != year && end.year() != year)
                || h.id.trim().is_empty()
                || h.name.trim().is_empty()
                || h.name.len() > 96
                || h.name.chars().any(char::is_control)
            {
                return Err("invalid_period");
            }
            let mut range = vec![d];
            while d < end {
                if range.len() >= 31 {
                    return Err("invalid_length");
                }
                d = d.tomorrow().map_err(|_| "invalid_date")?;
                range.push(d)
            }
            let total = range.len();
            for (i, date) in range.into_iter().enumerate() {
                let kind = DayKind::Rest {
                    name: h.name.clone(),
                    index: i + 1,
                    total,
                };
                if days.insert(date, (year, kind)).is_some() {
                    return Err("conflicting_dates");
                }
            }
            for s in h.workdays {
                let date = parse(&s)?;
                if date.year() != year || days.insert(date, (year, DayKind::Makeup)).is_some() {
                    return Err("invalid_workday");
                }
            }
        }
        if days
            .keys()
            .any(|d| self.days.get(d).is_some_and(|(owner, _)| *owner != year))
        {
            return Err("conflicting_years");
        }
        self.days.retain(|_, (owner, _)| *owner != year);
        self.days.extend(days);
        self.revisions.insert(year, file.revision);
        Ok(true)
    }
    /// 先查例外，再判定普通星期。未知年份保留未知状态。
    pub fn kind(&self, date: Date) -> DayKind {
        if let Some((_, kind)) = self.days.get(&date) {
            return kind.clone();
        }
        if !self.revisions.contains_key(&date.year()) {
            DayKind::Unknown
        } else if date.weekday().to_monday_zero_offset() >= 5 {
            DayKind::Weekend
        } else {
            DayKind::Work
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_conflicts_without_losing_previous_year() {
        let raw = r#"{"schema_version":1,"year":2030,"revision":1,
        "source":{"title":"例","document":"例","published_at":"2029-11-10"},
        "holidays":[{"id":"test","name":"测试","start":"2030-01-01","end":"2030-01-02","workdays":["2030-01-05"]}]}"#;
        let mut h = Holidays::default();
        assert_eq!(h.install(2030, raw), Ok(true));
        let new = raw.replace("revision\":1", "revision\":2");
        assert!(h.install(2030, &new.replace("01-05", "01-01")).is_err());
        assert_eq!(h.kind(parse("2030-01-05").unwrap()), DayKind::Makeup);
        assert_eq!(h.install(2030, &new), Ok(true));
        assert_eq!(h.kind(parse("2029-12-31").unwrap()), DayKind::Unknown);
    }
}

#[test]
fn concise_holiday_and_custom_window() {
    let raw = r#"{"schema_version":1,"year":2027,"revision":1,"source":{"title":"例","document":"例","published_at":"2026-12-01"},"holidays":[{"id":"example","name":"元旦","start":"2027-01-01","end":"2027-01-03","workdays":[]}]}"#;
    let mut h = Holidays::default();
    h.install(2027, raw).unwrap();
    let day = super::Day::new(parse("2026-12-28").unwrap(), &h);
    assert_eq!(day.summary(&h).as_deref(), Some("距元旦 4 天"));
    assert_eq!(day.summary_within(&h, 3), None);
    assert_eq!(
        super::Day::new(parse("2026-12-31").unwrap(), &h)
            .summary(&h)
            .as_deref(),
        Some("明天元旦")
    );
}
