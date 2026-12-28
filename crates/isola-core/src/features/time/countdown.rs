//! 倒计时按单调截止点计算，界面刷新频率和面板显隐不参与计时。
use std::time::{Duration, Instant};

/// 两位小时允许的最长时长。
pub const MAX: u32 = 359999;
/// 每个分段对应的秒数。
const UNITS: [u32; 3] = [3600, 60, 1];
/// 时长输入草稿。选中一段后首次键入会替换该段。
pub struct Draft {
    /// 小时、分钟、秒。
    pub parts: [u32; 3],
    /// 当前选中的段。
    pub selected: Option<usize>,
    /// 等待第二位数字。
    pending: bool,
    /// 开始编辑之前的值，供取消时还原。
    original: [u32; 3],
}
impl Draft {
    /// 初始化草稿，不自动开始。
    pub fn new(seconds: u32) -> Self {
        let s = seconds.min(MAX);
        let parts = [s / 3600, s / 60 % 60, s % 60];
        Self {
            parts,
            original: parts,
            selected: None,
            pending: false,
        }
    }
    /// 当前输入的总秒数。
    pub fn seconds(&self) -> u32 {
        self.parts.iter().zip(UNITS).map(|(p, u)| p * u).sum()
    }
    /// 切换输入位置，首次选中时保存整个草稿。
    pub fn select(&mut self, index: usize) {
        if self.selected.is_none() {
            self.original = self.parts;
        }
        self.selected = Some(index.min(2));
        self.pending = false;
    }
    /// 撤销本次连续编辑。
    pub fn cancel(&mut self) -> bool {
        if self.selected.take().is_none() {
            return false;
        }
        self.parts = self.original;
        self.pending = false;
        true
    }
    /// 分段调整，边界处停止，避免意外进位。
    pub fn step(&mut self, index: usize, delta: i32) {
        self.select(index);
        let i = index.min(2);
        self.parts[i] =
            self.parts[i]
                .saturating_add_signed(delta)
                .min(if i == 0 { 99 } else { 59 });
    }
    /// 输入两位后自动移到下一段，超出分秒范围的第二位不生效。
    pub fn digit(&mut self, n: u32) {
        let Some(i) = self.selected else { return };
        if n > 9 {
            return;
        }
        if !self.pending {
            self.parts[i] = n;
            self.pending = true;
            return;
        }
        let value = self.parts[i] * 10 + n;
        if i > 0 && value > 59 {
            return;
        }
        self.parts[i] = value;
        self.select(i + 1);
    }
}
/// 同一进程内的倒计时标识，防止旧按钮操作新任务。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TimerId(u64);
impl TimerId {
    /// 只在新任务开始时分配。
    pub fn next_id(&mut self) -> Self {
        self.0 += 1;
        *self
    }
}
/// 暂停不做持续更新，仅保存精确剩余量。
#[derive(Clone, Copy)]
enum Phase {
    /// 运行中的截止点。
    Running(Instant),
    /// 暂停时未用完的时长。
    Paused(Duration),
}
/// 一个活动任务，到期后保留截止点用于完成动效。
#[derive(Clone, Copy)]
pub struct Timer {
    /// 当前任务标识。
    pub id: TimerId,
    /// 环形进度的分母，包括追加时长。
    total: Duration,
    /// 单调时间状态。
    phase: Phase,
}
impl Timer {
    /// 调度器仅在运行时持有截止点，暂停即撤销。
    pub fn deadline(self) -> Option<(TimerId, Instant)> {
        match self.phase {
            Phase::Running(t) => Some((self.id, t)),
            Phase::Paused(_) => None,
        }
    }
    /// 空时长和越界输入不产生任务。
    pub fn start(id: TimerId, seconds: u32, now: Instant) -> Option<Self> {
        if !(1..=MAX).contains(&seconds) {
            return None;
        }
        let total = Duration::from_secs(seconds.into());
        Some(Self {
            id,
            total,
            phase: Phase::Running(now + total),
        })
    }
    /// 剩余时长永不为负。
    pub fn remaining(self, now: Instant) -> Duration {
        match self.phase {
            Phase::Running(end) => end.saturating_duration_since(now),
            Phase::Paused(left) => left,
        }
    }
    /// 未满一秒向上取整，避免提前显示零。
    pub fn seconds(self, now: Instant) -> u32 {
        self.remaining(now).as_nanos().div_ceil(1_000_000_000) as u32
    }
    /// 短任务随帧绘制。长任务按进度移动约四分之一像素或剩余秒变化唤醒。
    /// 完成动画结束后仅等待退场，暂停时不再请求计时刷新。
    pub fn refresh_after(self, now: Instant) -> Option<Duration> {
        self.refresh_with_hold(now, crate::presentation::HOLD)
    }
    /// 按配置的展示期计算下一帧。
    pub fn refresh_with_hold(self, now: Instant, hold: Duration) -> Option<Duration> {
        if self.paused() {
            return None;
        }
        if let Some(age) = self.elapsed_since_end(now) {
            if age < Duration::from_millis(420) {
                return Some(Duration::ZERO);
            }
            return hold.checked_sub(age).filter(|d| !d.is_zero());
        }
        let left = self.remaining(now);
        if left <= Duration::from_secs(10) || self.total <= Duration::from_secs(60) {
            return Some(Duration::ZERO);
        }
        let edge = left - Duration::from_secs(u64::from(self.seconds(now) - 1));
        Some(edge.min(self.total / 2048))
    }
    /// 剩余比例。
    pub fn fraction(self, now: Instant) -> f32 {
        self.remaining(now).as_secs_f32() / self.total.as_secs_f32()
    }
    /// 完成后经过的时长，迟到的刷新不会重播动画。
    pub fn elapsed_since_end(self, now: Instant) -> Option<Duration> {
        match self.phase {
            Phase::Running(end) => now.checked_duration_since(end),
            _ => None,
        }
    }
    /// 是否暂停。
    pub fn paused(self) -> bool {
        matches!(self.phase, Phase::Paused(_))
    }
    /// 只对尚未完成的任务切换暂停。
    pub fn toggle(&mut self, now: Instant) {
        let left = self.remaining(now);
        if left.is_zero() {
            return;
        }
        self.phase = if self.paused() {
            Phase::Running(now + left)
        } else {
            Phase::Paused(left)
        };
    }
    /// 增加一分钟，不改变暂停状态和下次开始的偏好。
    pub fn extend(&mut self, now: Instant) {
        if self.seconds(now) > MAX - 60 || self.remaining(now).is_zero() {
            return;
        }
        let minute = Duration::from_secs(60);
        self.total += minute;
        match &mut self.phase {
            Phase::Running(end) => *end += minute,
            Phase::Paused(left) => *left += minute,
        }
    }
}
/// 小于一小时的常驻读数省略小时。
pub fn display(s: u32) -> String {
    let short = format!("{:02}:{:02}", s / 60 % 60, s % 60);
    if s >= 3600 {
        format!("{:02}:{short}", s / 3600)
    } else {
        short
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keyboard_and_revert() {
        let mut d = Draft::new(300);
        d.select(0);
        for n in [1, 2, 3, 4, 5, 6] {
            d.digit(n)
        }
        assert_eq!(d.parts, [12, 34, 56]);
        assert_eq!(display(d.seconds()), "12:34:56");
        assert!(d.cancel());
        assert_eq!(display(d.seconds()), "05:00");
        d.step(1, 60);
        d.step(0, 105);
        d.step(2, -5);
        assert_eq!(d.parts, [99, 59, 0]);
    }
    #[test]
    fn exact_pause_and_deadline() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut id = TimerId::default();
        assert!(Timer::start(id, 0, t).is_none());
        let mut timer = Timer::start(id.next_id(), 2, t).unwrap();
        timer.toggle(t + ms(1200));
        timer.extend(t + ms(2000));
        assert!(timer.paused());
        assert_eq!(timer.seconds(t + ms(9999)), 61);
        timer.toggle(t + ms(10000));
        assert_eq!(timer.seconds(t + ms(70799)), 1);
        timer.extend(t + ms(70800));
        timer.toggle(t + ms(70800));
        assert_eq!(timer.elapsed_since_end(t + ms(73800)), Some(ms(3000)));
        assert_ne!(timer.id, id.next_id());
    }
    #[test]
    fn wake_at_boundary_and_stop_after_completion() {
        let now = Instant::now();
        let mut t = Timer::start(TimerId::default(), 3600, now).unwrap();
        assert_eq!(
            t.refresh_after(now + Duration::from_millis(910)),
            Some(Duration::from_millis(90))
        );
        t.toggle(now);
        assert_eq!(t.refresh_after(now), None);
        t.toggle(now);
        let end = now + Duration::from_secs(3600);
        assert_eq!(t.refresh_after(end), Some(Duration::ZERO));
        assert_eq!(
            t.refresh_after(end + Duration::from_secs(1)),
            Some(Duration::from_secs(2))
        );
        assert_eq!(t.refresh_after(end + Duration::from_secs(3)), None);
    }
    #[test]
    fn one_hour_boundary() {
        let now = Instant::now();
        let mut t = Timer::start(TimerId::default(), MAX, now).unwrap();
        t.extend(now);
        assert_eq!(t.seconds(now), MAX);
        assert_eq!(t.fraction(now), 1.);
        assert_eq!(display(3600), "01:00:00");
        assert_eq!(display(3599), "59:59");
    }
}

/// 仅跨进程使用的快照。运行态存 Unix 毫秒，暂停态存剩余毫秒。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    /// 进度条分母，含临时加时。
    pub total_ms: i64,
    /// 暂停时不扣除应用退出的时间。
    pub paused: bool,
    /// 绝对截止时间或暂停剩余时间。
    pub value_ms: i64,
}
impl Timer {
    /// 将单调时间映射为可跨进程保存的数值，向上取整避免恢复时提前结束。
    pub fn checkpoint(self, now: Instant, wall_ms: i64) -> Option<Checkpoint> {
        let left = self.remaining(now).as_nanos().div_ceil(1_000_000) as i64;
        if left == 0 {
            return None;
        }
        Some(Checkpoint {
            total_ms: self.total.as_millis() as i64,
            paused: self.paused(),
            value_ms: if self.paused() {
                left
            } else {
                wall_ms.checked_add(left)?
            },
        })
    }
}
impl Checkpoint {
    /// 恢复任务使用保留编号零，后续用户新建的任务从一开始。过期不重播。
    pub fn restore(self, now: Instant, wall_ms: i64) -> Option<Timer> {
        let left = if self.paused {
            self.value_ms
        } else {
            self.value_ms.checked_sub(wall_ms)?
        };
        if self.total_ms <= 0 || left <= 0 {
            return None;
        }
        let left = Duration::from_millis(left.min(self.total_ms).min(i64::from(MAX) * 1000) as u64);
        Some(Timer {
            id: TimerId::default(),
            total: Duration::from_millis(self.total_ms as u64),
            phase: if self.paused {
                Phase::Paused(left)
            } else {
                Phase::Running(now.checked_add(left)?)
            },
        })
    }
}
#[test]
fn restart_uses_wall_only_for_running_tasks() {
    let t = Instant::now();
    let mut timer = Timer::start(TimerId::default(), 120, t).unwrap();
    let running = timer.checkpoint(t, 5000).unwrap();
    assert_eq!(running.restore(t, 65000).unwrap().seconds(t), 60);
    assert!(running.restore(t, 125000).is_none());
    timer.toggle(t + Duration::from_secs(5));
    timer.extend(t);
    let restored = timer
        .checkpoint(t, 5000)
        .unwrap()
        .restore(t, 999999)
        .unwrap();
    assert!(restored.paused());
    assert_eq!(restored.seconds(t), 175);
}
