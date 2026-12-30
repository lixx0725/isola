//! 按真实时间采样。反向时从当前值开始，绝不按帧计数。
use std::time::Instant;
/// 分离层展开时长。
pub const ENTER_MS: f32 = 160.;
/// 分离层收起时长。
pub const EXIT_MS: f32 = 140.;
/// 主体宽度与内部读数同步变化。
pub const RESIZE_MS: f32 = 240.;
/// 页签指示器可中断的过渡时长。
pub const TAB_MS: f32 = 200.;
/// 单一逻辑量的缓动，调用者决定何时停止帧请求。
pub struct Tween {
    /// 本段起点。
    from: f32,
    /// 最终值。
    to: f32,
    /// 不受模拟时间影响的开始时刻。
    start: Instant,
    /// 本段时长，零表示立即完成。
    ms: f32,
}
impl Tween {
    /// 初始值不触发动画。
    pub fn new(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: Instant::now(),
            ms: 0.,
        }
    }
    /// 返回当前值和是否仍需下一帧。
    pub fn sample(&self, now: Instant) -> (f32, bool) {
        if self.ms == 0. {
            return (self.to, false);
        }
        let p = (now.saturating_duration_since(self.start).as_secs_f32() * 1000. / self.ms).min(1.);
        (self.to + (self.from - self.to) * (1. - p).powi(3), p < 1.)
    }
    /// 同目标不重启动画。全局关闭时立即贴合终点。
    pub fn target(&mut self, value: f32, ms: f32, now: Instant) {
        if self.to != value || ms == 0. {
            self.from = self.sample(now).0;
            self.start = now;
            self.ms = ms;
            self.to = value;
        }
    }
}
/// 整岛在指定时长内衰减归位，背景和文字共用偏移，面板保持静止。
pub(crate) fn shake(start: Instant, now: Instant, strength: u8, ms: u64) -> (f32, bool) {
    let p = now.saturating_duration_since(start).as_secs_f32() * 1000. / ms.max(1) as f32;
    if p >= 1. {
        return (0., false);
    }
    (
        (p * std::f32::consts::TAU * 4.).sin() * (1. - p * p) * (f32::from(strength) * 2.4).min(6.),
        true,
    )
}
#[test]
fn reversed_without_jump() {
    use std::time::Duration;
    let start = Instant::now();
    let mut a = Tween::new(0.);
    a.target(1., 180., start);
    let now = start + Duration::from_millis(65);
    let before = a.sample(now);
    a.target(0., 150., now);
    assert_eq!(a.sample(now), before);
    assert_eq!(a.sample(now + Duration::from_secs(1)), (0., false));
    assert_eq!(
        shake(start, start + Duration::from_millis(600), 3, 600),
        (0., false)
    );
}

/// 外圈负责连续帧。读数和后台截止点在关闭动画时仍各自生效。
pub(crate) fn progress_refresh(
    running: bool,
    animate: bool,
    remaining: f32,
) -> isola_core::component::Refresh {
    use isola_core::component::Refresh;
    if running && animate && remaining > 0. {
        Refresh::Frame
    } else {
        Refresh::Idle
    }
}
#[test]
fn only_live_visible_motion_requests_frames() {
    use isola_core::component::Refresh;
    assert_eq!(progress_refresh(true, true, 0.8), Refresh::Frame);
    for args in [(false, true, 0.8), (true, false, 0.8), (true, true, 0.)] {
        assert_eq!(progress_refresh(args.0, args.1, args.2), Refresh::Idle);
    }
}
/// 页签内容的短距离入场。方向由导航意图决定，位移不随跨越页数增加。
pub fn page_entry(elapsed: std::time::Duration, direction: f32) -> (f32, f32) {
    let remaining = (1. - elapsed.as_secs_f32() / 0.16).clamp(0., 1.).powi(3);
    (direction.signum() * 7. * remaining, 1. - 0.52 * remaining)
}
#[test]
fn page_entry_finishes_before_indicator() {
    use std::time::Duration;
    assert_eq!(page_entry(Duration::ZERO, -1.).0, -7.);
    assert_eq!(page_entry(Duration::from_millis(160), 1.), (0., 1.));
}
#[test]
fn shake_moves_both_ways_and_returns_to_center() {
    let now = Instant::now();
    let offset = |ms| shake(now, now + std::time::Duration::from_millis(ms), 2, 600);
    assert!(offset(37).0 > 4.);
    assert!(offset(112).0 < -4.);
    assert_eq!(offset(600), (0., false));
}
