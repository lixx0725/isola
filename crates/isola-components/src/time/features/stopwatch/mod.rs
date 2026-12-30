//! 秒表以单调时钟记录区间，读数频率不影响计时结果。
use std::time::{Duration, Instant};
#[cfg(windows)]
pub(crate) mod view;
/// 只在操作时更新，隐藏或切页不改变计时。
#[derive(Default, Clone, Debug)]
pub struct Watch {
    /// 当前连续计时的起点。
    start: Option<Instant>,
    /// 计次只在新增记录行短暂确认，不进入消息队列。
    lap_at: Option<Instant>,
    /// 已结算的所有区间。
    accumulated: Duration,
    /// 计次时的累计值，分段由相邻值相减得到。
    pub laps: std::sync::Arc<Vec<Duration>>,
    /// 按显示精度缓存极值，避免每帧遍历历史。
    pub extremes: Option<(u128, u128)>,
    /// 暂停在零秒时也保留重置入口。
    pub active: bool,
}
/// 业务指令与显示文案分离。
#[derive(Clone, Copy, Debug)]
pub enum Action {
    /// 首次开始或继续。
    Start,
    /// 结算当前区间。
    Pause,
    /// 仅运行时记录。
    Lap,
    /// 暂停后清空。
    Reset,
}
impl Watch {
    /// 单调时间不受校时和时区变化影响。
    pub fn elapsed(&self, now: Instant) -> Duration {
        self.accumulated
            + self
                .start
                .map_or(Duration::ZERO, |s| now.saturating_duration_since(s))
    }
    /// 开始或恢复后才申请刷新。
    pub fn running(&self) -> bool {
        self.start.is_some()
    }
    /// 重复命令和迟到的点击不改变其他状态。
    pub fn apply(&mut self, action: Action, now: Instant) {
        match action {
            Action::Start if !self.running() => {
                self.active = true;
                self.start = Some(now);
            }
            Action::Pause if self.running() => {
                self.accumulated = self.elapsed(now);
                self.start = None;
                self.lap_at = None;
            }
            Action::Lap if self.running() => {
                self.lap_at = Some(now);
                let elapsed = self.elapsed(now);
                let split =
                    (elapsed - self.laps.last().copied().unwrap_or_default()).as_millis() / 10;
                let (lo, hi) = self.extremes.unwrap_or((split, split));
                self.extremes = Some((lo.min(split), hi.max(split)));
                std::sync::Arc::make_mut(&mut self.laps).push(elapsed);
            }
            Action::Reset if !self.running() => *self = Self::default(),
            _ => {}
        }
    }
    /// 返回本地提示的剩余寿命，按实际时间过期。
    pub fn confirmation(&self, now: Instant) -> Option<Duration> {
        Duration::from_millis(900)
            .checked_sub(now.saturating_duration_since(self.lap_at?))
            .filter(|d| !d.is_zero())
    }
    /// 第一次计次从零开始。
    pub fn split(&self, i: usize) -> Option<Duration> {
        Some(*self.laps.get(i)? - i.checked_sub(1).map_or(Duration::ZERO, |j| self.laps[j]))
    }
}
#[test]
fn pauses_excluded_from_laps() {
    let mut w = Watch::default();
    let t = Instant::now();
    let at = |s| t + Duration::from_secs(s);
    for (s, action) in [
        (0, Action::Start),
        (3, Action::Lap),
        (5, Action::Pause),
        (8, Action::Lap),
        (10, Action::Start),
        (12, Action::Lap),
    ] {
        w.apply(action, at(s));
    }
    assert!(w.confirmation(at(12)).is_some());
    assert!(w.confirmation(at(13)).is_none());
    assert_eq!(w.extremes, Some((300, 400)));
    assert_eq!(w.split(1), Some(Duration::from_secs(4)));
    assert_eq!(w.elapsed(at(12)), Duration::from_secs(7));
    w.apply(Action::Pause, at(12));
    w.apply(Action::Reset, at(13));
    assert!(!w.active && w.laps.is_empty());
}
