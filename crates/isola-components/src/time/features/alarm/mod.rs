//! 闹钟按本地日期枚举，不能把相邻两个自然日当作固定的 86400 秒。
use jiff::ZonedDateTime;
#[cfg(windows)]
pub(crate) mod view;
/// 时间和重复偏好。星期一从最低位开始，零表示下一次。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    /// 零点起算的分钟。
    pub minute: u16,
    /// 七个星期位。
    pub days: u8,
}
impl Rule {
    /// 返回严格晚于当前时刻的首次触发。夏令时跳跃遵循 Jiff 的兼容解释。
    pub fn next(self, now: &ZonedDateTime) -> Option<i64> {
        self.next_with(now, &Default::default())
    }
    /// 星期掩码 31 和 96 表示班休预设，未知年份按星期回退。
    pub fn next_with(self, now: &ZonedDateTime, h: &isola_core::calendar::Holidays) -> Option<i64> {
        use isola_core::calendar::DayKind;
        if self.minute >= 1440 || self.days > 127 {
            return None;
        }
        let mut date = now.date();
        for _ in 0..370 {
            let matches = match self.days {
                31 | 96 => {
                    let work = match h.kind(date) {
                        DayKind::Work | DayKind::Makeup => true,
                        DayKind::Rest { .. } | DayKind::Weekend => false,
                        DayKind::Unknown => date.weekday().to_monday_zero_offset() < 5,
                    };
                    work == (self.days == 31)
                }
                0 => true,
                mask => mask & (1 << date.weekday().to_monday_zero_offset()) != 0,
            };
            if matches {
                let ts = date
                    .at((self.minute / 60) as i8, (self.minute % 60) as i8, 0, 0)
                    .to_zoned_datetime(now.time_zone().clone())
                    .ok()?
                    .timestamp()
                    .as_second();
                if ts > now.timestamp().as_second() {
                    return Some(ts);
                }
            }
            date = date.tomorrow().ok()?;
        }
        None
    }
    /// 面板和上岛提示使用同一格式。
    pub fn label(self) -> String {
        format!("{:02}:{:02}", self.minute / 60, self.minute % 60)
    }
}
/// 宿主持有的持久记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alarm {
    /// 用户输入的简短说明。
    pub label: String,
    /// 数据库稳定主键。
    pub id: i64,
    /// 本地时间规则。
    pub rule: Rule,
    /// 无计划代表关闭。
    pub due: Option<i64>,
    /// 是否在等待用户处理。
    pub ringing: bool,
    /// 稍后提醒不随时区改变。
    pub snoozed: bool,
}
/// 数据库更新只由宿主执行。
#[derive(Clone, Debug)]
pub enum Action {
    /// 用户退出独占显示，仍保留未处理提示。
    Collapse,
    /// 用户正在查看操作区，暂缓自动收起。
    Inspect(bool),
    /// 恢复最近删除或跳过的记录。
    Undo,
    /// 清除未处理标记。
    Seen,
    /// 无主键时创建，编辑后重新启用。
    Save(Option<i64>, Rule, String),
    /// 仅跳过预告中这一期，过期点击不能跳过下一期。
    Skip(i64, i64),
    /// 重新打开数据库。
    Retry,
    /// 设置启用状态。
    Enable(i64, bool),
    /// 删除指定记录。
    Delete(i64),
    /// 确认本次提醒。
    Dismiss(i64),
    /// 五分钟后再次提醒。
    Snooze(i64),
}
/// 数据不可用时，仍允许其他时间功能运行。
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// 由运行时验证过的整岛震动时间。
    pub shake_ms: u64,
    /// 独占期结束不等于确认。
    pub exclusive: bool,
    /// 本次运行中错过的提醒。
    pub missed: Vec<String>,
    /// 可撤销操作的说明。
    pub undo: Option<&'static str>,
    /// 设置中的稍后提醒间隔。
    pub snooze: String,
    /// 本次发布对应一次成功的编辑提交。
    pub saved: bool,
    /// 处于预告期内的最早记录。
    pub upcoming: Option<i64>,
    /// 按时间排序的所有闹钟。
    pub rows: Vec<Alarm>,
    /// 失败时展示明确状态，不伪造保存成功。
    pub failed: bool,
    /// 全局提醒关闭时只在页内显示。
    pub notify: bool,
}
#[test]
fn weekdays_and_exact_boundaries() {
    let now: ZonedDateTime = "2026-12-30T08:00:00+08:00[Asia/Shanghai]".parse().unwrap();
    let next = |days| Rule { minute: 480, days }.next(&now).unwrap() - now.timestamp().as_second();
    assert_eq!(next(0), 86400);
    assert_eq!(next(127), 86400);
    assert_eq!(next(4), 7 * 86400);
    assert!(
        Rule {
            minute: 1440,
            days: 0
        }
        .next(&now)
        .is_none()
    );
}

#[test]
fn dst_day_is_not_a_fixed_duration() {
    let now: ZonedDateTime = "2026-03-07T08:00:00-05:00[America/New_York]"
        .parse()
        .unwrap();
    assert_eq!(
        Rule {
            minute: 480,
            days: 127
        }
        .next(&now)
        .unwrap()
            - now.timestamp().as_second(),
        23 * 3600
    );
}
#[test]
fn workdays_follow_exceptions_and_custom_weekdays_remain_literal() {
    let mut h = isola_core::calendar::Holidays::default();
    h.install(2030,r#"{"schema_version":1,"year":2030,"revision":1,"source":{"title":"例","document":"例","published_at":"2029-11-10"},"holidays":[{"id":"test","name":"测试","start":"2030-01-01","end":"2030-01-02","workdays":["2030-01-05"]}]}"#).unwrap();
    let at = |s: &str| {
        format!("{s}T07:30:00[Asia/Shanghai]")
            .parse::<ZonedDateTime>()
            .unwrap()
    };
    let next = |d: &str, days| Rule { minute: 450, days }.next_with(&at(d), &h).unwrap();
    assert_eq!(
        next("2029-12-31", 31),
        at("2030-01-03").timestamp().as_second()
    );
    assert_eq!(
        next("2030-01-04", 31),
        at("2030-01-05").timestamp().as_second()
    );
    assert_eq!(
        next("2030-01-04", 96),
        at("2030-01-06").timestamp().as_second()
    );
    assert_eq!(
        next("2029-12-31", 2),
        at("2030-01-01").timestamp().as_second()
    );
}
