//! 统一任务入口。业务按本地计划和单调截止点分别计算，等待时间取较小者。
use crate::{
    alarm::{AlarmId, Entry, Rule},
    countdown::{Timer, TimerId},
    presentation::HOLD,
    reminder::{Alert, Response, Target, Token},
};
use std::time::{Duration, Instant};
/// 客户端提交的操作。
pub enum Action {
    /// 用新年表重新核对按班休安排的计划。
    Calendar(Box<crate::calendar::Holidays>),
    /// 修改完成展示期，不移动计时截止点。
    Hold(Duration),
    /// 显式启动的秒数。
    RememberTimer(u32),
    /// 应用退出前处理完队列并释放数据库。
    Shutdown,
    /// 更新提前驻留及稍后时长，立即重算等待点。
    AlarmSettings(crate::preferences::AlarmSettings),
    /// 新增或更新闹钟。
    Save(Option<AlarmId>, Rule),
    /// 删除指定记录。
    Delete(AlarmId),
    /// 重新加载存储。
    Reload,
    /// 保存或清除活动任务，暂停仍有快照。
    Timer(Option<Timer>),
    /// 只跳过匹配主键及截止秒的一次计划。
    Skip(Target),
    /// 针对单次发生的操作。
    Respond(Token, Response),
}
/// 区分主动提交、定时刷新与故障恢复。只有主动成功才允许清空编辑草稿。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanSource {
    /// 用户操作或首次加载成功。
    Committed,
    /// 跳过预览项，不能清空用户暂存的编辑草稿。
    Skipped,
    /// 时间变化驱动的快照。
    Tick,
    /// 数据库重试成功，不代表之前的写请求成功。
    Recovered,
}
/// 调度与持久化完成后产生的事实。
pub enum Event {
    /// 收起到标记，或重新切回必须确认。
    Compact(Token, bool),
    /// 超时事务已提交，记录本次未处理。
    Missed(crate::alarm::AlarmId),
    /// 最新计划与下次发生时间。携带更新来源。
    Plan(Vec<Entry>, PlanSource),
    /// 事务提交后的完整待处理队列。
    Alerts(Vec<Alert>),
    /// 已选择稍后提醒且尚未再次到期的队列。
    Deferred(Vec<Alert>),
    /// 处理失败，保持当前提醒以便重试。
    ResponseFailed,
    /// 应用启动时恢复一次倒计时。
    Restored(Timer),
    /// UI 按标识与截止点共同验证。
    Completed(TimerId, Instant),
    /// 完成提示的最短展示期结束，仍需检查指针和任务身份。
    Release(TimerId, Instant),
    /// 数据不可读或更新失败。
    Failed,
}
/// 应用与视图之间的类型化通道。
pub struct Client {
    /// 普通操作不阻塞界面线程。
    pub actions: std::sync::mpsc::Sender<Action>,
    /// GPUI 异步接收事件。
    pub events: async_channel::Receiver<Event>,
}
/// 下一个有效节点是提前驻留或正式到期。无闹钟时无墙上时间唤醒。
pub fn boundary(plan: &[Entry], now: i64, lead: i64) -> Option<i64> {
    plan.iter()
        .filter_map(|e| e.next)
        .map(|t| crate::alarm::Timeline::new(t, lead).boundary(now))
        .min()
}
/// 根据两类时钟选择最近一次等待。最长一分钟复核一次系统时间。
pub fn wait(
    wall: Option<i64>,
    millis: i64,
    deadline: Option<Instant>,
    now: Instant,
) -> Option<Duration> {
    let a = wall.map(|t| {
        Duration::from_millis(
            (t.saturating_mul(1000).saturating_sub(millis)).clamp(0, 60000) as u64,
        )
    });
    let b = deadline.map(|d| d.saturating_duration_since(now));
    a.into_iter().chain(b).min()
}
#[test]
fn nearest() {
    let now = Instant::now();
    assert_eq!(wait(None, 0, None, now), None);
    assert_eq!(
        wait(Some(5), 4500, Some(now + Duration::from_secs(1)), now),
        Some(Duration::from_millis(500))
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{alarm::Alarm, policy::Privacy, reminder::upcoming};
    fn row(id: i64, t: i64) -> Entry {
        Entry {
            alarm: Alarm {
                id: AlarmId(id),
                rule: Rule {
                    minute: 420,
                    days: 0,
                    label: String::new(),
                    enabled: true,
                },
                scheduled: Some(t),
            },
            next: Some(t),
        }
    }
    #[test]
    fn overlapping_lead_and_release() {
        let rows = [row(1, 1000), row(2, 1080)];
        assert_eq!(boundary(&rows, 699, 300), Some(700));
        assert_eq!(boundary(&rows, 700, 300), Some(780));
        assert_eq!(upcoming(&rows, &[], 700, 300, Privacy::Standard).len(), 1);
        assert_eq!(upcoming(&rows, &[], 780, 300, Privacy::Standard).len(), 2);
        assert_eq!(upcoming(&rows, &[], 1000, 300, Privacy::Standard).len(), 1);
        assert_eq!(upcoming(&rows, &[], 1080, 300, Privacy::Standard).len(), 0);
    }
}

/// 每次重新安排截止点都替换完整阶段，取消后不再产生旧任务的释放事件。
#[derive(Default)]
pub struct CountdownSchedule {
    /// 用户配置的完成停留时长。
    hold: Option<Duration>,
    /// 原始任务及截止点，两个阶段使用同一个凭据。
    task: Option<(TimerId, Instant)>,
    /// 为真时只等待展示期结束。
    completed: bool,
}
impl CountdownSchedule {
    /// 下一次唤醒按新的展示期计算。
    pub fn set_hold(&mut self, hold: Duration) {
        self.hold = Some(hold);
    }

    /// 开始、继续、加时、暂停和取消共用同一个入口。
    pub fn replace(&mut self, task: Option<(TimerId, Instant)>) {
        self.task = task;
        self.completed = false;
    }
    /// 返回下次单调唤醒点，不依赖窗口帧率。
    pub fn next_at(&self) -> Option<Instant> {
        self.task.map(|(_, end)| {
            if self.completed {
                end + self.hold.unwrap_or(HOLD)
            } else {
                end
            }
        })
    }
    /// 每个阶段只投递一次，迟到时允许连续取出两个事件。
    pub fn poll(&mut self, now: Instant) -> Option<Event> {
        if now < self.next_at()? {
            return None;
        }
        let (id, end) = self.task?;
        if self.completed {
            self.task = None;
            Some(Event::Release(id, end))
        } else {
            self.completed = true;
            Some(Event::Completed(id, end))
        }
    }
}
#[test]
fn completion_cancellation_and_late_resume() {
    let mut s = CountdownSchedule::default();
    let mut id = TimerId::default();
    let first = id.next_id();
    let now = Instant::now();
    s.replace(Some((first, now)));
    assert!(matches!(s.poll(now), Some(Event::Completed(..))));
    assert!(s.poll(now).is_none());
    s.replace(None);
    assert!(s.poll(now + HOLD).is_none());
    let second = id.next_id();
    s.replace(Some((second, now)));
    assert!(matches!(s.poll(now+HOLD),Some(Event::Completed(i,_)) if i==second));
    assert!(matches!(s.poll(now+HOLD),Some(Event::Release(i,_)) if i==second));
    assert!(s.poll(now + HOLD).is_none());
}

#[test]
fn custom_release_does_not_move_deadline() {
    let mut schedule = CountdownSchedule::default();
    let end = Instant::now();
    let id = TimerId::default().next_id();
    schedule.replace(Some((id, end)));
    schedule.set_hold(Duration::from_secs(8));
    assert_eq!(schedule.next_at(), Some(end));
    assert!(matches!(schedule.poll(end), Some(Event::Completed(..))));
    assert!(schedule.poll(end + HOLD).is_none());
    schedule.set_hold(Duration::from_millis(600));
    assert!(matches!(
        schedule.poll(end + HOLD),
        Some(Event::Release(..))
    ));
}
