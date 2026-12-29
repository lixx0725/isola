//! 提醒按区域组合。来源只声明展示意图，交互状态决定本帧实际可见的区域。
use crate::alarm::AlarmId;

/// 可独立组合的展示区域。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// 组件自己的短时反馈。
    Inline,
    /// 主岛边缘状态。
    Indicator,
    /// 分离式预览或消息卡片。
    Banner,
    /// 主体独占，保留原始页面及聚焦状态。
    Takeover,
}
/// 当前帧的提醒仲裁条件。
#[derive(Default, Clone, Copy)]
pub struct Policy {
    /// 用户主动隐藏时继续后台处理。
    pub visible: bool,
    /// 已有需要明确处理的提醒。
    pub takeover: bool,
    /// 用户正在查看详情或编辑。
    pub occupied: bool,
    /// 全屏时自动减少低优先级打扰。
    pub quiet: bool,
}
impl Policy {
    /// 高优先级提醒保留操作，普通反馈不会在接管结束后重新计时。
    pub fn allows(self, surface: Surface) -> bool {
        self.visible
            && match surface {
                Surface::Inline => !self.takeover,
                Surface::Indicator => true,
                Surface::Banner => !self.takeover && !self.occupied && !self.quiet,
                Surface::Takeover => self.takeover,
            }
    }
}

/// 单次发生的操作凭据。稍后再次到期时旧按钮不能消费新的提醒。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    /// 数据库分配的发生编号。
    pub id: i64,
    /// 当前轮次的 Unix 到期秒。
    pub wake: i64,
}
/// 已经到期并等待用户处理的一次静默提醒。
#[derive(Clone, PartialEq, Eq)]
pub struct Alert {
    /// 操作时必须原样返回的凭据。
    pub token: Token,
    /// 对应的闹钟主键。
    pub alarm: AlarmId,
    /// 本轮到期时间，按用户当前时区格式化。
    pub time: String,
    /// 只在允许展示的地方读取，禁止写入日志。
    pub label: String,
}
/// 主动处理的两种结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    /// 结束本次，保留后续重复计划。
    Stop,
    /// 同一次发生改到稍后提醒。
    Snooze,
}

/// 只补发最近五分钟内的未投递事件。
pub const GRACE: i64 = 300;

#[test]
fn takeover_and_quiet_are_independent() {
    use Surface::*;
    let mut p = Policy {
        visible: true,
        ..Default::default()
    };
    assert!(p.allows(Banner));
    p.occupied = true;
    assert!(!p.allows(Banner));
    p.occupied = false;
    p.quiet = true;
    assert!(!p.allows(Banner) && p.allows(Inline));
    p.takeover = true;
    assert!(p.allows(Takeover) && p.allows(Indicator) && !p.allows(Inline));
    p.visible = false;
    assert!(!p.allows(Takeover));
}

/// 预览操作区分原计划和延后的一轮，避免取消后续重复计划。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// 原计划主键和预定 Unix 秒。
    Scheduled(AlarmId, i64),
    /// 延后中的事件。
    Deferred(Token),
}
/// 常驻与预览共用同一份最近计划。
pub struct Upcoming {
    /// 按钮操作目标。
    pub target: Target,
    /// 本次预定时分。
    pub time: String,
    /// 脱敏后可见的标题。
    pub title: String,
    /// 距到期的秒数。
    pub seconds: i64,
}
/// 优先排序最近到期的计划。提前窗口外不创建额外文案。
pub fn upcoming(
    rows: &[crate::alarm::Entry],
    pending: &[Alert],
    now: i64,
    lead: i64,
    privacy: crate::policy::Privacy,
) -> Vec<Upcoming> {
    use crate::alarm::Timeline;
    let regular = rows.iter().filter_map(|entry| {
        let due = entry.next?;
        let seconds = Timeline::new(due, lead).remaining(now)?;
        let rule = &entry.alarm.rule;
        let label = privacy.label(&rule.label);
        Some(Upcoming {
            target: Target::Scheduled(entry.alarm.id, due),
            time: rule.time(),
            title: if label.is_empty() {
                rule.repeat()
            } else {
                label.to_owned()
            },
            seconds,
        })
    });
    let later = pending.iter().filter_map(|alert| {
        let seconds = Timeline::new(alert.token.wake, lead).remaining(now)?;
        Some(Upcoming {
            target: Target::Deferred(alert.token),
            time: alert.time.clone(),
            title: "稍后提醒".into(),
            seconds,
        })
    });
    let mut result: Vec<_> = regular.chain(later).collect();
    result.sort_by_key(|item| item.seconds);
    result
}

#[test]
fn privacy_is_applied_before_preview_and_deferred_items_are_sorted() {
    use crate::{
        alarm::{Alarm, Entry, Rule},
        policy::Privacy,
    };
    let rows = [Entry {
        alarm: Alarm {
            id: AlarmId(1),
            rule: Rule {
                minute: 450,
                days: 127,
                label: "私人标签".into(),
                enabled: true,
            },
            scheduled: Some(200),
        },
        next: Some(200),
    }];
    let deferred = [Alert {
        token: Token { id: 2, wake: 150 },
        alarm: AlarmId(2),
        label: "隐藏".into(),
        time: "07:29".into(),
    }];
    let items = upcoming(&rows, &deferred, 100, 300, Privacy::Strict);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].title, "稍后提醒");
    assert_eq!(items[1].title, "每天");
    assert_eq!(
        upcoming(&rows, &deferred, 150, 300, Privacy::Standard)[0].title,
        "私人标签"
    );
    assert!(upcoming(&rows, &deferred, 200, 300, Privacy::Full).is_empty());
}

/// 展示优先级仅决定动效抢占，不丢弃已经入库的业务事件。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    /// 预告和纪念日。
    Gentle,
    /// 普通提醒。
    Normal,
    /// 强预警或操作失败。
    Important,
    /// 到点闹钟。
    Urgent,
}
/// 提醒的局部动效，不影响业务截止点。
#[derive(Debug, PartialEq, Eq, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// 静态。
    Off,
    /// 轻摆。
    Wiggle,
    /// 三次摇铃。
    Ring,
    /// 水平轻震。
    Shake,
    /// 向上弹出。
    Pop,
    /// 亮度脉冲。
    Pulse,
}
/// 同一条提醒按首次接收后的单调时间推进。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// 需要立即关注。
    Takeover,
    /// 保留短时操作入口。
    Marker,
    /// 超时归档。
    Missed,
}
impl crate::preferences::AlarmSettings {
    /// 返回当前阶段和距下次转换的总秒数，手动模式无自动截止点。
    pub fn phase(self, elapsed: u64) -> (Phase, Option<u64>) {
        let end = u64::from(self.takeover_seconds);
        let release = end + u64::from(self.marker_seconds);
        if self.require_ack {
            (Phase::Takeover, None)
        } else if elapsed < end {
            (Phase::Takeover, Some(end))
        } else if elapsed < release {
            (Phase::Marker, Some(release))
        } else {
            (Phase::Missed, None)
        }
    }
}
#[test]
fn alarm_phase_boundaries() {
    use Phase::*;
    let mut p = crate::preferences::AlarmSettings::default();
    assert_eq!(p.phase(11), (Takeover, Some(12)));
    assert_eq!(p.phase(12), (Marker, Some(72)));
    assert_eq!(p.phase(72), (Missed, None));
    p.marker_seconds = 0;
    assert_eq!(p.phase(12), (Missed, None));
    p.require_ack = true;
    assert_eq!(p.phase(999), (Takeover, None));
}
