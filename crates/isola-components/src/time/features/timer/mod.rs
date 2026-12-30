//! 进程内倒计时。暂停保存精确余量，显示才向上取整。
#[cfg(any(windows, test))]
mod draft;
use std::time::Duration;
#[cfg(windows)]
pub(crate) mod view;
/// 用户动作只携带意图，执行时统一采样业务时钟。
#[derive(Clone, Copy, Debug)]
pub enum Action {
    /// 从空闲状态启动，单位为整秒。
    Start(u64),
    /// 延长当前任务一分钟，保留原始重开时长。
    Extend,
    /// 暂停当前一轮。
    Pause,
    /// 接续精确余量。
    Resume,
    /// 立即结束或确认完成。
    Cancel,
    /// 沿用本轮总时长。
    Restart,
}
/// 快照可直接传给视图，时间源切换时必须更换快照。
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum State {
    /// 初次打开使用默认时长，后续仅记忆进程内选择。
    #[default]
    Idle,
    /// 本时间源上的单调截止点。
    Running {
        /// 首次开始的时长，临时加时不改变它。
        initial: Duration,
        /// 进度分母。
        total: Duration,
        /// 不可与其他时间源相减。
        deadline: Duration,
    },
    /// 暂停不保留调度项。
    Paused {
        /// 重开使用的时长。
        initial: Duration,
        /// 加时后的进度分母。
        total: Duration,
        /// 保留亚秒精度。
        left: Duration,
    },
    /// 提醒期结束后退回空闲。
    Completed(Duration),
}
impl State {
    /// 结束反馈和再次启动沿用本次输入，不累计临时加时。
    pub fn initial(self) -> Duration {
        match self {
            Self::Running { initial, .. }
            | Self::Paused { initial, .. }
            | Self::Completed(initial) => initial,
            Self::Idle => Duration::ZERO,
        }
    }
    /// 按秒数上限检查。过期操作不能复活任务。
    pub fn can_extend(self, elapsed: Duration) -> bool {
        !self.remaining(elapsed).is_zero() && self.total() <= Duration::from_secs(359999 - 60)
    }
    /// 空闲状态下由编辑器提供初值。
    pub fn total(self) -> Duration {
        match self {
            Self::Running { total, .. } | Self::Paused { total, .. } | Self::Completed(total) => {
                total
            }
            Self::Idle => Duration::ZERO,
        }
    }
    /// 单调耗时晚于截止点时只返回零。
    pub fn remaining(self, elapsed: Duration) -> Duration {
        match self {
            Self::Running { deadline, .. } => deadline.saturating_sub(elapsed),
            Self::Paused { left, .. } => left,
            _ => Duration::ZERO,
        }
    }
    /// 先处理到期再接受动作，迟到的暂停不能复活任务。
    pub fn apply(self, action: Action, elapsed: Duration) -> Self {
        match (self, action) {
            (_, Action::Cancel) => Self::Idle,
            (Self::Idle, Action::Start(n @ 1..=359999)) => {
                let total = Duration::from_secs(n);
                Self::Running {
                    initial: total,
                    total,
                    deadline: elapsed + total,
                }
            }
            (
                Self::Running {
                    total,
                    deadline,
                    initial,
                },
                Action::Pause,
            ) if deadline > elapsed => Self::Paused {
                initial,
                total,
                left: deadline - elapsed,
            },
            (
                Self::Paused {
                    total,
                    left,
                    initial,
                },
                Action::Resume,
            ) => Self::Running {
                initial,
                total,
                deadline: elapsed + left,
            },
            (
                Self::Running {
                    initial,
                    total,
                    deadline,
                },
                Action::Extend,
            ) if self.can_extend(elapsed) => Self::Running {
                initial,
                total: total + Duration::from_secs(60),
                deadline: deadline + Duration::from_secs(60),
            },
            (
                Self::Paused {
                    initial,
                    total,
                    left,
                },
                Action::Extend,
            ) if self.can_extend(elapsed) => Self::Paused {
                initial,
                total: total + Duration::from_secs(60),
                left: left + Duration::from_secs(60),
            },
            (_, Action::Restart) if self != Self::Idle => Self::Running {
                initial: self.initial(),
                total: self.initial(),
                deadline: elapsed + self.initial(),
            },
            _ => self,
        }
    }
}
#[test]
fn pause_preserves_fraction_and_restart_uses_total() {
    let s = State::Idle.apply(Action::Start(10), Duration::ZERO);
    let paused = s.apply(Action::Pause, Duration::from_millis(3200));
    let now = Duration::from_secs(90);
    assert_eq!(paused.remaining(now), Duration::from_millis(6800));
    let next = paused.apply(Action::Resume, now);
    assert_eq!(next.remaining(now), paused.remaining(now));
    assert_eq!(
        next.apply(Action::Restart, now).remaining(now),
        Duration::from_secs(10)
    );
    assert_eq!(next.apply(Action::Cancel, now), State::Idle);
    assert_eq!(State::Idle.apply(Action::Start(0), now), State::Idle);
}

#[test]
fn extend_preserves_subseconds_pause_and_original_duration() {
    let start = State::Idle.apply(Action::Start(30), Duration::ZERO);
    let t = Duration::from_millis(1250);
    let running = start.apply(Action::Extend, t);
    assert_eq!(running.remaining(t), Duration::from_millis(88750));
    let paused = running.apply(Action::Pause, t).apply(Action::Extend, t);
    let later = Duration::from_secs(999);
    assert_eq!(paused.remaining(later), Duration::from_millis(148750));
    assert_eq!(
        paused.apply(Action::Resume, later).remaining(later),
        paused.remaining(later)
    );
    assert_eq!(
        paused.apply(Action::Restart, later).remaining(later),
        Duration::from_secs(30)
    );
    assert_eq!(start.apply(Action::Extend, later), start);
    let max = State::Idle.apply(Action::Start(359999), t);
    assert_eq!(max.apply(Action::Extend, t), max);
}
