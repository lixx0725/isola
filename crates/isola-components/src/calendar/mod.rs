//! 日历显示。
use isola_core::settings::Editor;
use serde::{Deserialize, Serialize};
/// 日历显示可选项。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, isola_macros::SettingValue)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// 英文
    English,
    /// 中文
    Chinese,
    /// 日期
    Date,
    /// 星期
    Weekday,
    /// 农历
    Lunar,
}
/// 日历显示可选项。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, isola_macros::SettingValue)]
#[serde(rename_all = "lowercase")]
pub enum WeekStart {
    /// 周一
    Monday,
    /// 周日
    Sunday,
}
/// 设置页与 CLI 使用同一份声明。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, isola_macros::Settings)]
#[settings(path = "calendar")]
#[serde(default, deny_unknown_fields)]
pub struct CalendarConfig {
    /// 显示日期入口。
    #[setting(cli,title="日历",editor=Editor::Toggle)]
    pub enabled: bool,
    /// 仅改变常驻读数。
    #[setting(cli,title="日期格式",editor=Editor::Choice(Style::OPTIONS))]
    pub style: Style,
    /// 仅改变日期排列。
    #[setting(cli,title="周首",editor=Editor::Choice(WeekStart::OPTIONS))]
    pub week_start: WeekStart,
    /// 显示农历副标题。
    #[setting(cli,title="农历",editor=Editor::Toggle)]
    pub lunar: bool,
    /// 显示交节日。
    #[setting(cli,title="节气",editor=Editor::Toggle)]
    pub solar_terms: bool,
    /// 显示公历及传统节日。
    #[setting(cli,title="节日",editor=Editor::Toggle)]
    pub festivals: bool,
    /// 显示年度班休标记。
    #[setting(cli,title="班休",editor=Editor::Toggle)]
    pub holidays: bool,
    /// 悬停时显示单行摘要。
    #[setting(cli,title="日期预览",editor=Editor::Toggle)]
    pub preview: bool,
}
impl Default for CalendarConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            style: Style::English,
            week_start: WeekStart::Monday,
            lunar: true,
            solar_terms: true,
            festivals: true,
            holidays: true,
            preview: true,
        }
    }
}
#[cfg(windows)]
pub(crate) mod view;
use isola_core::calendar::navigation;
use jiff::{Span, civil::Date};
/// 跨月保留原期望日号。二月末夹取不影响三月，显式选日才重置锚点。
#[derive(Default, Clone, Copy)]
pub struct Cursor {
    /// 空值自动跟随今天。
    pub selected: Option<Date>,
    /// 连续翻月前的日期。
    anchor: Option<i8>,
}
impl Cursor {
    /// 日步进、跳转与点击使用同一边界。
    pub fn choose(&mut self, d: Date) -> bool {
        if !(1900..=2100).contains(&d.year()) {
            return false;
        }
        self.selected = Some(d);
        self.anchor = None;
        true
    }
    /// 一次只改变月份或日期，回到今天恢复午夜跟随。
    pub fn step(&mut self, today: Date, months: i32, days: i32) -> bool {
        let start = self.selected.unwrap_or(today);
        if months != 0 {
            let Ok(m) = navigation::shift(start.first_of_month(), Span::new().months(months))
            else {
                return false;
            };
            let desired = *self.anchor.get_or_insert(start.day());
            self.selected = Date::new(m.year(), m.month(), desired.min(m.days_in_month())).ok();
            true
        } else if days != 0 {
            navigation::shift(start, Span::new().days(days)).is_ok_and(|d| self.choose(d))
        } else {
            *self = Self::default();
            true
        }
    }
}
#[test]
fn remember_day_and_cross_year() {
    let d = "2027-01-31".parse().unwrap();
    let mut c = Cursor::default();
    for expected in ["2027-02-28", "2027-03-31"] {
        assert!(c.step(d, 1, 0));
        assert_eq!(c.selected.unwrap().to_string(), expected);
    }
    let grid =
        isola_core::calendar::grid_start("2026-12-30".parse().unwrap(), &Default::default(), true);
    assert_eq!(grid[28].date.to_string(), "2026-12-27");
    assert_eq!(grid[34].date.to_string(), "2027-01-02");
}
