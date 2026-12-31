//! 公历由 Jiff 处理，农历和节气本地计算，官方班休安排独立查询。

mod holidays;
pub mod navigation;

pub use holidays::{DayKind, Holidays};
use jiff::civil::Date;
use tyme4rs::tyme::{Culture, solar::SolarDay};

/// 一个公历日的显示数据，在日期变化或切换月份时计算。
pub struct Day {
    /// 公历日期。
    pub date: Date,
    /// 包含闰月标记的完整农历日期。
    pub lunar: String,
    /// 月历格第二行，初一显示月份。
    pub short: String,
    /// 不含节日覆盖的农历短名称。
    pub phase: String,
    /// 单独保存节气，支持独立显示。
    pub term: Option<String>,
    /// 当日节日及节气，节日优先显示。
    pub events: Vec<String>,
    /// 官方放假、调休或普通日期。
    pub kind: DayKind,
}
impl Day {
    /// 节气只在交节当天出现。除夕按腊月实际天数判断。
    pub fn new(date: Date, h: &Holidays) -> Self {
        if !(1899..=2101).contains(&date.year()) {
            return Self {
                date,
                lunar: String::new(),
                short: String::new(),
                events: vec![],
                kind: h.kind(date),
                term: None,
                phase: String::new(),
            };
        }
        let solar = SolarDay::from_ymd(
            date.year() as isize,
            date.month() as usize,
            date.day() as usize,
        );
        let lunar = solar.get_lunar_day();
        let month = lunar.get_lunar_month();
        let mut events = vec![];
        let festival = match (month.get_month_value(), lunar.get_day()) {
            (1, 1) => "春节",
            (1, 15) => "元宵节",
            (5, 5) => "端午节",
            (7, 7) => "七夕",
            (8, 15) => "中秋节",
            (9, 9) => "重阳节",
            (12, 8) => "腊八节",
            (12, day) if day == month.get_day_count() => "除夕",
            _ => "",
        };
        if !festival.is_empty() {
            events.push(festival.to_owned());
        }
        match (date.month(), date.day()) {
            (1, 1) => events.push("元旦".into()),
            (5, 1) => events.push("劳动节".into()),
            (10, 1) => events.push("国庆节".into()),
            _ => {}
        }
        let term = solar.get_term_day();
        let term_name = (term.get_day_index() == 0).then(|| term.get_solar_term().get_name());
        if term_name.is_some() {
            events.push(term.get_solar_term().get_name())
        }
        let short = events.first().cloned().unwrap_or_else(|| {
            if lunar.get_day() == 1 {
                month.get_name()
            } else {
                lunar.get_name()
            }
        });
        Self {
            date,
            lunar: format!("{}{}", month.get_name(), lunar.get_name()),
            short,
            term: term_name,
            phase: if lunar.get_day() == 1 {
                month.get_name()
            } else {
                lunar.get_name()
            },
            events,
            kind: h.kind(date),
        }
    }
    /// 预览只补充一条信息。明日补班优先于节日，普通日期不凑文案。
    pub fn summary(&self, h: &Holidays) -> Option<String> {
        self.summary_within(h, 7)
    }
    /// 控制摘要搜索范围。
    pub fn summary_within(&self, h: &Holidays, limit: u16) -> Option<String> {
        let next = self.date.tomorrow().ok().map(|d| h.kind(d));
        if next == Some(DayKind::Makeup) {
            return Some("明天补班".into());
        }
        if self.kind == DayKind::Makeup {
            return Some("今日补班".into());
        }
        if matches!(self.kind, DayKind::Rest { .. }) && next == Some(DayKind::Work) {
            return Some("明天上班".into());
        }
        if let Some(event) = self.events.first() {
            return Some(event.clone());
        }
        if let DayKind::Rest { name, index, total } = &self.kind {
            return Some(format!("{name}假期 {index}/{total}"));
        }
        let mut d = self.date;
        for i in 1..=limit {
            d = d.tomorrow().ok()?;
            if let DayKind::Rest { name, index: 1, .. } = h.kind(d) {
                let label = if Day::new(d, h).events.contains(&name) {
                    name.as_str()
                } else {
                    "放假"
                };
                return Some(if i == 1 {
                    format!("明天{label}")
                } else {
                    format!("距{label} {i} 天")
                });
            }
        }
        None
    }
}
/// 周一为首列，固定六行，月首月末展示相邻月份的日期。
pub fn grid(date: Date, h: &Holidays) -> Vec<Day> {
    grid_start(date, h, false)
}
/// 首列按显示偏好排列，星期掩码维持周一为最低位。
pub fn grid_start(date: Date, h: &Holidays, sunday: bool) -> Vec<Day> {
    let mut d = date.first_of_month();
    for _ in 0..(d.weekday().to_monday_zero_offset() + i8::from(sunday)) % 7 {
        d = d.yesterday().expect("supported calendar range")
    }
    (0..42)
        .map(|_| {
            let day = Day::new(d, h);
            d = d.tomorrow().expect("supported calendar range");
            day
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lunar_and_terms() {
        let h = Holidays::default();
        let day = |s: &str| Day::new(s.parse().unwrap(), &h);
        assert_eq!(day("2027-02-06").lunar, "正月初一");
        assert_eq!(day("2027-02-05").short, "除夕");
        assert_eq!(day("2026-02-17").short, "春节");
        assert_eq!(day("2026-04-05").short, "清明");
        assert_eq!(day("2026-04-06").summary(&h), None);
        assert!(day("2025-07-25").lunar.starts_with('闰'));
    }
    #[test]
    fn fixed_grid_spans_leap_day() {
        let cells = grid("2028-02-01".parse().unwrap(), &Holidays::default());
        assert_eq!(cells.len(), 42);
        assert_eq!(cells[0].date.weekday().to_monday_zero_offset(), 0);
        assert!(
            cells
                .iter()
                .any(|cell| cell.date.to_string() == "2028-02-29")
        );
    }
}
