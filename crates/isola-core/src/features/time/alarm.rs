//! 本地时区的分钟级计划。周一位于最低位，零表示仅一次。
use jiff::ZonedDateTime;

/// 数据库分配且永不复用的标识。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
pub struct AlarmId(pub i64);
/// 编辑草稿和存储共享的数据，不含展示状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// 午夜起算的分钟数。
    pub minute: u16,
    /// 星期位图，0 为仅一次，127 为每天，128 和 129 分别表示工作日和休息日。
    pub days: u8,
    /// 可选的短标签。
    pub label: String,
    /// 用户启用开关。
    pub enabled: bool,
}
/// 持久化记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alarm {
    /// 稳定主键。
    pub id: AlarmId,
    /// 用户定义的重复规则。
    pub rule: Rule,
    /// 持久化下一次截止秒，避免调时和重启后重复投递。
    pub scheduled: Option<i64>,
}
/// 当前计划中一次具体发生。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// 原始记录。
    pub alarm: Alarm,
    /// 下一次发生的 Unix 秒，禁用时为空。
    pub next: Option<i64>,
}
/// 特殊重复模式在数据库单独保存，普通星期仍使用低七位。
pub const WORKDAY: u8 = 128;
/// 休息日包含法定放假，排除调休上班。
pub const RESTDAY: u8 = 129;
/// 星期按钮按周一到周日排列。
pub const DAYS: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];
impl Rule {
    /// UI 与存储共用校验。
    pub fn valid(&self) -> bool {
        self.minute < 1440
            && self.days <= RESTDAY
            && self.label.graphemes(true).count() <= 16
            && !self.label.chars().any(char::is_control)
    }
    /// 用本地日历逐日枚举，避免把一天固定为 86400 秒。
    pub fn next(&self, now: &ZonedDateTime) -> Option<i64> {
        self.next_with(now, &Default::default())
    }
    /// 年度表不覆盖的日期使用普通周末规则。
    pub fn matches_date(
        &self,
        date: jiff::civil::Date,
        holidays: &crate::calendar::Holidays,
    ) -> bool {
        use crate::calendar::DayKind;
        let weekday = date.weekday().to_monday_zero_offset();
        match self.days {
            WORKDAY | RESTDAY => {
                let work = match holidays.kind(date) {
                    DayKind::Work | DayKind::Makeup => true,
                    DayKind::Weekend | DayKind::Rest { .. } => false,
                    DayKind::Unknown => weekday < 5,
                };
                work == (self.days == WORKDAY)
            }
            0 => true,
            mask => mask & (1 << weekday) != 0,
        }
    }
    /// 长假可能超过一周，逐日搜索并保留跨年调休。
    pub fn next_with(
        &self,
        now: &ZonedDateTime,
        holidays: &crate::calendar::Holidays,
    ) -> Option<i64> {
        if !self.enabled || !self.valid() {
            return None;
        }
        let mut date = now.date();
        for _ in 0..370 {
            if self.matches_date(date, holidays) {
                let local = date.at((self.minute / 60) as i8, (self.minute % 60) as i8, 0, 0);
                let sec = local
                    .to_zoned_datetime(now.time_zone().clone())
                    .ok()?
                    .timestamp()
                    .as_second();
                if sec > now.timestamp().as_second() {
                    return Some(sec);
                }
            }
            date = date.tomorrow().ok()?;
        }
        None
    }
    /// 固定两位时分。
    pub fn time(&self) -> String {
        format!("{:02}:{:02}", self.minute / 60, self.minute % 60)
    }
    /// 折叠常用组合，其余以星期列表显示。
    pub fn repeat(&self) -> String {
        match self.days {
            0 => "仅一次".into(),
            WORKDAY => "工作日".into(),
            RESTDAY => "休息日".into(),
            127 => "每天".into(),
            31 => "周一至周五".into(),
            96 => "周末".into(),
            mask => format!(
                "周{}",
                DAYS.into_iter()
                    .enumerate()
                    .filter_map(|(i, d)| (mask & (1 << i) != 0).then_some(d))
                    .collect::<Vec<_>>()
                    .join("、")
            ),
        }
    }
}
/// 根据下次时间排序，同一时刻按主键稳定排序。已经过期的单次任务不能重新排程。
pub fn entries(rows: &[Alarm], now: &ZonedDateTime) -> Vec<Entry> {
    let mut list: Vec<_> = rows
        .iter()
        .cloned()
        .map(|mut alarm| {
            let next = alarm
                .scheduled
                .filter(|t| alarm.rule.enabled && *t > now.timestamp().as_second());
            alarm.rule.enabled = next.is_some();
            Entry { alarm, next }
        })
        .collect();
    list.sort_by_key(|e| (e.next.unwrap_or(i64::MAX), e.alarm.rule.minute, e.alarm.id));
    list
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn week_rolls_at_exact_minute() {
        let now: ZonedDateTime = "2026-12-25T07:30:00Z[UTC]".parse().unwrap();
        let mut r = Rule {
            minute: 450,
            days: 31,
            label: String::new(),
            enabled: true,
        };
        assert_eq!(r.next(&now), Some(now.timestamp().as_second() + 3 * 86400));
        r.days = 1 << 4;
        assert_eq!(r.next(&now), Some(now.timestamp().as_second() + 7 * 86400));
        r.days = 0;
        assert_eq!(r.next(&now), Some(now.timestamp().as_second() + 86400));
        r.enabled = false;
        assert_eq!(r.next(&now), None);
    }
}

use unicode_segmentation::UnicodeSegmentation;
impl Rule {
    /// 按可见字符截断，避免拆开组合音标和表情。输入法与粘贴共用。
    pub fn append_label(&mut self, text: &str) {
        self.label.extend(text.chars().filter(|c| !c.is_control()));
        if let Some((end, _)) = self.label.grapheme_indices(true).nth(16) {
            self.label.truncate(end);
        }
    }
    /// 退格删除整个字素簇。
    pub fn pop_label(&mut self) {
        if let Some((start, _)) = self.label.grapheme_indices(true).next_back() {
            self.label.truncate(start);
        }
    }
}
#[test]
fn grapheme_boundaries() {
    let mut r = Rule {
        minute: 0,
        days: 0,
        label: "舟".repeat(15),
        enabled: true,
    };
    r.append_label("\n👩‍💻X");
    assert!(r.valid());
    assert!(r.label.ends_with("👩‍💻"));
    r.pop_label();
    assert_eq!(r.label, "舟".repeat(15));
}

/// 一次计划的展示阶段。到期事件由调度器投递，重绘本身不会触发事件。
#[derive(Debug, PartialEq, Eq)]
pub enum Stage {
    /// 尚未进入提前窗口。
    Waiting,
    /// 已上岛。
    Upcoming,
    /// 最后一分钟。
    Imminent,
    /// 已到期。
    Due,
}
/// 从同一个截止时间推导展示和下次唤醒，保证修改提前量后两者仍一致。
pub struct Timeline {
    /// 到期的 Unix 秒。
    due: i64,
    /// 提前驻留的 Unix 秒。
    start: i64,
}
impl Timeline {
    /// 提前量为零时跳过两个预告阶段。
    pub fn new(due: i64, lead: i64) -> Self {
        Self {
            due,
            start: due.saturating_sub(lead.max(0)),
        }
    }
    /// 由当前 Unix 秒直接计算，休眠后不重放过期阶段。
    pub fn stage(&self, now: i64) -> Stage {
        if now >= self.due {
            Stage::Due
        } else if now < self.start {
            Stage::Waiting
        } else if self.due.saturating_sub(now) <= 60 {
            Stage::Imminent
        } else {
            Stage::Upcoming
        }
    }
    /// 仅在允许驻留时给出剩余秒数，主岛与悬停卡片共用。
    pub fn remaining(&self, now: i64) -> Option<i64> {
        matches!(self.stage(now), Stage::Upcoming | Stage::Imminent)
            .then(|| self.due.saturating_sub(now))
    }
    /// 下次阶段变化，过期条目立即唤醒。
    pub fn boundary(&self, now: i64) -> i64 {
        match self.stage(now) {
            Stage::Waiting => self.start,
            Stage::Upcoming => self.due - 60,
            Stage::Imminent | Stage::Due => self.due,
        }
    }
}
#[test]
fn timeline_respects_lead_and_skips_missed_stages() {
    let t = Timeline::new(1000, 300);
    assert_eq!(t.boundary(650), 700);
    assert_eq!(t.stage(700), Stage::Upcoming);
    assert_eq!(t.boundary(700), 940);
    assert_eq!(t.stage(940), Stage::Imminent);
    assert_eq!(t.remaining(999), Some(1));
    assert_eq!(t.remaining(1000), None);
    let silent = Timeline::new(1000, 0);
    assert_eq!(silent.boundary(999), 1000);
    assert_eq!(silent.stage(999), Stage::Waiting);
    assert_eq!(silent.stage(1100), Stage::Due);
}

#[test]
fn future_boundaries_always_advance() {
    for lead in [0, 1, 59, 60, 61, 300, 86400] {
        let timeline = Timeline::new(100000, lead);
        for now in [0, 13599, 13600, 99699, 99700, 99939, 99940, 99999] {
            let next = timeline.boundary(now);
            assert!(next > now && next <= 100000);
            assert_ne!(timeline.stage(next), timeline.stage(now));
            assert_eq!(timeline.remaining(now).is_some(), 100000 - now <= lead);
        }
    }
}
