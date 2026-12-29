//! 小规模内置任务共用一个到期队列。由宿主在到期或发生事件时调用，无轮询线程。
use isola_core::{component::ComponentId, event::SystemEvent, services::time::TimeSnapshot};
use jiff::Timestamp;
use std::time::Duration;

/// 设计约定：一次分发只采样一次。工作日策略可另持有只读日历快照。
pub struct ScheduleContext<'a> {
    /// 带时区的业务时间及当前时间源的单调经过量。
    pub time: &'a TimeSnapshot,
    /// 上次实际分发的时间。
    pub last_run: Option<Timestamp>,
    /// 上次日历到期时间，手动刷新不改变它。
    pub last_scheduled: Option<Timestamp>,
}
/// 自定义日历规则必须返回未来的时间点，None 表示停止。
pub trait Schedule: Send + Sync {
    /// 只计算，禁止阻塞 I/O。
    fn next(&self, ctx: &ScheduleContext<'_>) -> Option<Timestamp>;
}
impl<F> Schedule for F
where
    F: Fn(&ScheduleContext<'_>) -> Option<Timestamp> + Send + Sync,
{
    fn next(&self, ctx: &ScheduleContext<'_>) -> Option<Timestamp> {
        self(ctx)
    }
}
/// 同一组件的多个闹钟通过不同的实例号隔离。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(pub ComponentId, pub &'static str, pub u64);
/// 休眠恢复时才判断错过策略，正常计时器的唤醒抖动不会误伤任务。
#[derive(Default, Clone, Copy)]
pub enum MissedPolicy {
    /// 只补最近一次。
    #[default]
    RunOnce,
    /// 恢复时跳过错过的定时任务。
    Skip,
    /// 只在宽限期内补发。
    Within(Duration),
}
/// 支持按事件触发以及一种可替换的时间规则。
#[derive(Default)]
pub struct Plan {
    events: Vec<SystemEvent>,
    rule: Rule,
    /// 恢复时的补发边界。默认最多执行一次。
    missed: MissedPolicy,
}
#[derive(Default)]
enum Rule {
    #[default]
    Manual,
    Delay(Duration, bool),
    At(Timestamp),
    Calendar(Box<dyn Schedule>),
}
impl Plan {
    /// 自定义恢复策略，显式订阅 Resumed 事件仍可单独触发。
    pub fn missed(mut self, value: MissedPolicy) -> Self {
        self.missed = value;
        self
    }
    /// 注册启动、恢复或网络变化等事件。
    pub fn on(mut self, event: SystemEvent) -> Self {
        self.events.push(event);
        self
    }
    /// 固定间隔，以实际分发时间为新基准，错过多个周期只执行一次。
    pub fn every(mut self, value: Duration) -> Self {
        self.rule = Rule::Delay(value, true);
        self
    }
    /// 延迟一次。
    pub fn after(mut self, value: Duration) -> Self {
        self.rule = Rule::Delay(value, false);
        self
    }
    /// 指定绝对时刻执行一次。
    pub fn at(mut self, value: Timestamp) -> Self {
        self.rule = Rule::At(value);
        self
    }
    /// 注入日历调度规则或闭包。
    pub fn schedule(mut self, value: impl Schedule + 'static) -> Self {
        self.rule = Rule::Calendar(Box::new(value));
        self
    }
}
#[derive(Clone, Copy)]
enum Deadline {
    Elapsed(Duration),
    Wall(Timestamp),
}
impl Deadline {
    fn lateness(self, t: &TimeSnapshot) -> Duration {
        match self {
            Self::Elapsed(at) => t.elapsed.saturating_sub(at),
            Self::Wall(at) => {
                Duration::try_from(t.now.timestamp().duration_since(at)).unwrap_or_default()
            }
        }
    }
    fn wait(self, t: &TimeSnapshot) -> Duration {
        match self {
            Self::Elapsed(d) => d.saturating_sub(t.elapsed),
            Self::Wall(at) => {
                Duration::try_from(at.duration_since(t.now.timestamp())).unwrap_or_default()
            }
        }
    }
}
/// 任务执行票据。异步结果提交前必须调用 accepts。
#[derive(Clone, Copy, Debug)]
pub struct Ticket {
    /// 用于将结果路由回所属组件。
    pub key: Key,
    generation: u64,
}
struct Entry {
    ticket: Ticket,
    plan: Plan,
    due: Option<Deadline>,
    last_run: Option<Timestamp>,
    last_scheduled: Option<Timestamp>,
}
/// 无线程的调度状态。小规模顺序扫描只在事件和到期时执行。
#[derive(Default)]
pub struct Scheduler {
    entries: Vec<Entry>,
    generation: u64,
}
/// 非法间隔或策略未向未来推进。
#[derive(Debug, PartialEq, Eq)]
pub enum InvalidPlan {
    /// 间隔为零或溢出。
    Interval,
    /// 自定义日历策略发生回退。
    NonFuture,
}
impl Entry {
    fn next(&self, t: &TimeSnapshot, first: bool) -> Result<Option<Deadline>, InvalidPlan> {
        Ok(match &self.plan.rule {
            Rule::Delay(delay, repeat) if first || *repeat => {
                if delay.is_zero() {
                    return Err(InvalidPlan::Interval);
                }
                Some(Deadline::Elapsed(
                    t.elapsed.checked_add(*delay).ok_or(InvalidPlan::Interval)?,
                ))
            }
            Rule::At(at) if first => Some(Deadline::Wall(*at)),
            Rule::Calendar(schedule) => {
                let next = schedule.next(&ScheduleContext {
                    time: t,
                    last_run: self.last_run,
                    last_scheduled: self.last_scheduled,
                });
                if next.is_some_and(|at| at <= t.now.timestamp()) {
                    return Err(InvalidPlan::NonFuture);
                }
                next.map(Deadline::Wall)
            }
            _ => None,
        })
    }
}
impl Scheduler {
    /// 注册或按相同键替换。新规则无效时保留原任务。
    pub fn register(&mut self, key: Key, plan: Plan, t: &TimeSnapshot) -> Result<(), InvalidPlan> {
        let generation = self
            .generation
            .checked_add(1)
            .expect("task generation exhausted");
        let mut entry = Entry {
            ticket: Ticket { key, generation },
            plan,
            due: None,
            last_run: None,
            last_scheduled: None,
        };
        entry.due = entry.next(t, true)?;
        self.generation = generation;
        self.cancel(key);
        self.entries.push(entry);
        Ok(())
    }
    /// 取消一个任务，所有旧票据立即失效。
    pub fn cancel(&mut self, key: Key) {
        self.entries.retain(|e| e.ticket.key != key)
    }
    /// 停用组件时由宿主统一调用。
    pub fn release(&mut self, owner: ComponentId) {
        self.entries.retain(|e| e.ticket.key.0 != owner)
    }
    /// 配置替换或停用后的后台结果不得覆盖新状态。
    pub fn accepts(&self, ticket: Ticket) -> bool {
        self.entries
            .iter()
            .any(|e| e.ticket.generation == ticket.generation && e.ticket.key == ticket.key)
    }
    /// 冻结后仅等待外部推进信号。切换时间源时应按新基准重新注册计划。
    pub fn wait(&self, t: &TimeSnapshot) -> Option<Duration> {
        if t.frozen {
            return None;
        }
        self.entries
            .iter()
            .filter_map(|e| e.due.map(|d| d.wait(t)))
            .min()
    }
    /// 派发一次；事件和到期同时发生时只发一张票。异常策略停用并报告。
    pub fn dispatch(
        &mut self,
        t: &TimeSnapshot,
        event: Option<SystemEvent>,
        mut run: impl FnMut(Ticket),
        mut error: impl FnMut(Key, InvalidPlan),
    ) {
        for e in &mut self.entries {
            let due = e.due.is_some_and(|d| d.wait(t).is_zero());
            if !due && !event.is_some_and(|ev| e.plan.events.contains(&ev)) {
                continue;
            }
            let skip = event == Some(SystemEvent::Resumed)
                && due
                && !e.plan.events.contains(&SystemEvent::Resumed)
                && match e.plan.missed {
                    MissedPolicy::RunOnce => false,
                    MissedPolicy::Skip => true,
                    MissedPolicy::Within(limit) => e.due.is_some_and(|d| d.lateness(t) > limit),
                };
            if !skip {
                e.last_run = Some(t.now.timestamp());
            }
            if due {
                if let Some(Deadline::Wall(at)) = e.due {
                    e.last_scheduled = Some(at)
                }
                e.due = e.next(t, false).unwrap_or_else(|err| {
                    error(e.ticket.key, err);
                    None
                });
            }
            if !skip {
                run(e.ticket);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use isola_core::services::time::{Clock, MockClock};
    #[test]
    fn coalesce_replace_cancel() {
        let mut clock =
            MockClock::freeze("2027-01-01T07:59:50+08:00[Asia/Shanghai]".parse().unwrap());
        let key = Key(ComponentId("alarm"), "due", 1);
        let mut q = Scheduler::default();
        let mut tickets = Vec::new();
        q.register(
            key,
            Plan::default()
                .every(Duration::from_secs(5))
                .on(SystemEvent::Resumed),
            &clock.sample(),
        )
        .unwrap();
        assert_eq!(q.wait(&clock.sample()), None);
        clock.advance(Duration::from_secs(10)).unwrap();
        q.dispatch(
            &clock.sample(),
            Some(SystemEvent::Resumed),
            |x| tickets.push(x),
            |_, _| panic!(),
        );
        assert_eq!(tickets.len(), 1);
        assert!(q.accepts(tickets[0]));
        assert_eq!(
            q.register(key, Plan::default().every(Duration::ZERO), &clock.sample()),
            Err(InvalidPlan::Interval)
        );
        assert!(q.accepts(tickets[0]));
        let custom = |ctx: &ScheduleContext<'_>| {
            assert_eq!(ctx.time.now.hour(), 8);
            ctx.last_run.is_none().then(|| {
                ctx.time
                    .now
                    .timestamp()
                    .checked_add(Duration::from_secs(3))
                    .unwrap()
            })
        };
        q.register(key, Plan::default().schedule(custom), &clock.sample())
            .unwrap();
        assert!(!q.accepts(tickets[0]));
        clock.advance(Duration::from_secs(3)).unwrap();
        for _ in 0..2 {
            q.dispatch(&clock.sample(), None, |x| tickets.push(x), |_, _| panic!())
        }
        assert_eq!(tickets.len(), 2);
        q.release(key.0);
        assert!(!q.accepts(tickets[1]));
    }
}

#[test]
fn skipped_alarm_never_replays() {
    use isola_core::services::time::{Clock, MockClock};
    let mut clock = MockClock::freeze("2027-01-01T07:59:50+00:00[UTC]".parse().unwrap());
    let mut queue = Scheduler::default();
    let key = Key(ComponentId("time.alarm"), "ring", 7);
    let at = clock
        .sample()
        .now
        .timestamp()
        .checked_add(Duration::from_secs(10))
        .unwrap();
    queue
        .register(
            key,
            Plan::default()
                .at(at)
                .missed(MissedPolicy::Within(Duration::from_secs(300))),
            &clock.sample(),
        )
        .unwrap();
    clock.advance(Duration::from_secs(311)).unwrap();
    for event in [Some(SystemEvent::Resumed), None] {
        queue.dispatch(
            &clock.sample(),
            event,
            |_| panic!("stale alarm"),
            |_, _| panic!(),
        );
    }
}
