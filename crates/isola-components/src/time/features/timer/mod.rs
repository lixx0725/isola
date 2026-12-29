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
        /// 进度分母。
        total: Duration,
        /// 不可与其他时间源相减。
        deadline: Duration,
    },
    /// 暂停不保留调度项。
    Paused {
        /// 原始时长。
        total: Duration,
        /// 保留亚秒精度。
        left: Duration,
    },
    /// 提醒期结束后退回空闲。
    Completed(Duration),
}
impl State {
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
                    total,
                    deadline: elapsed + total,
                }
            }
            (Self::Running { total, deadline }, Action::Pause) if deadline > elapsed => {
                Self::Paused {
                    total,
                    left: deadline - elapsed,
                }
            }
            (Self::Paused { total, left }, Action::Resume) => Self::Running {
                total,
                deadline: elapsed + left,
            },
            (_, Action::Restart) if self != Self::Idle => Self::Running {
                total: self.total(),
                deadline: elapsed + self.total(),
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
