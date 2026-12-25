//! 同一帧共用单调时刻。新目标从当前可见值开始，动画不修改业务状态。
use std::time::{Duration, Instant};

/// 岛宽度和面板几何变化时长。
pub const SHAPE: Duration = Duration::from_millis(360);
/// 开关和淡入淡出时长。
pub const FEEDBACK: Duration = Duration::from_millis(180);

/// 可随时改变目标的单值动画。
pub struct Motion {
    /// 本轮起点。
    from: f32,
    /// 最终值。
    to: f32,
    /// 本轮起始单调时刻。
    start: Instant,
    /// 动画时长。
    duration: Duration,
}

impl Motion {
    /// 初始值直接可见。
    pub fn new(value: f32, duration: Duration) -> Self {
        Self {
            from: value,
            to: value,
            start: Instant::now(),
            duration,
        }
    }

    /// 对齐原型的 cubic-bezier(.28,.82,.24,1)。二分求时间参数，避免直接把横轴当参数。
    pub fn sample(&self, now: Instant) -> f32 {
        let t = (now.saturating_duration_since(self.start).as_secs_f32()
            / self.duration.as_secs_f32())
        .min(1.);
        if self.from == self.to || t >= 1. {
            return self.to;
        }
        if t <= 0. {
            return self.from;
        }
        let cubic = |u: f32, a: f32, b: f32| {
            3. * (1. - u) * (1. - u) * u * a + 3. * (1. - u) * u * u * b + u * u * u
        };
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..14 {
            let mid = (lo + hi) * 0.5;
            if cubic(mid, 0.28, 0.24) < t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        self.from + (self.to - self.from) * cubic((lo + hi) * 0.5, 0.82, 1.)
    }

    /// 忽略相同目标，避免频繁输入重新启动计时。
    pub fn target(&mut self, value: f32, now: Instant) {
        self.retarget(value, now, self.duration);
    }

    /// 改变方向时从已显示位置继续，剩余距离越短，所需时间越短。仅用于 0 到 1 的动画。
    pub fn transition(&mut self, value: f32, now: Instant, ms: u64) {
        let distance = (value - self.sample(now)).abs().clamp(0.2, 1.);
        self.retarget(value, now, Duration::from_millis(ms).mul_f32(distance));
    }

    /// 先采样旧曲线，再更新目标和时长。
    fn retarget(&mut self, value: f32, now: Instant, duration: Duration) {
        if value != self.to {
            self.from = self.sample(now);
            self.to = value;
            self.start = now;
            self.duration = duration;
        }
    }

    /// 动画结束无需额外请求帧。
    pub fn running(&self, now: Instant) -> bool {
        self.from != self.to && now.saturating_duration_since(self.start) < self.duration
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reversing_does_not_jump() {
        let mut m = Motion::new(0., SHAPE);
        let t = Instant::now();
        m.target(1., t);
        let middle = t + SHAPE / 2;
        let before = m.sample(middle);
        m.target(0., middle);
        assert_eq!(before, m.sample(middle));
        assert_eq!(m.sample(middle + SHAPE), 0.);
        assert!(!m.running(middle + SHAPE));
    }

    #[test]
    fn open_close_and_reverse_end_exactly() {
        let mut m = Motion::new(0., SHAPE);
        let t = Instant::now();
        m.transition(1., t, 280);
        let mut prev = 0.;
        for i in 0..=280 {
            let next = m.sample(t + Duration::from_millis(i));
            assert!(next >= prev && next <= 1.);
            prev = next;
        }
        let end = t + Duration::from_millis(280);
        assert_eq!(m.sample(end), 1.);
        m.transition(0., end, 190);
        let mid = end + Duration::from_millis(60);
        let current = m.sample(mid);
        m.transition(1., mid, 280);
        assert_eq!(current, m.sample(mid));
        assert_eq!(m.sample(mid + SHAPE), 1.);
    }
}

/// 主岛按聚焦进度改变高度，面板始终以实际下沿为锚点。
pub const fn height(zoom: f32) -> f32 {
    38. + 5. * zoom
}

/// 在同一次计算中确定两个终点，避免经过空岛。秒数为零仍保留完成提示。
pub fn widths(
    precise: bool,
    clock_focus: bool,
    timer_focus: bool,
    seconds: Option<u32>,
) -> [f32; 2] {
    let chars = if precise { 12. } else { 8. };
    let long = seconds.is_some_and(|s| s >= 3600);
    if timer_focus && seconds.is_some() {
        return [0., if long { 136. } else { 116. }];
    }
    if clock_focus {
        return [40. + chars * 11.4, 0.];
    }
    [
        40. + chars * 9.,
        match seconds {
            None => 0.,
            Some(_) if long => 100.,
            Some(_) => 84.,
        },
    ]
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    #[test]
    fn completion_keeps_its_slot() {
        for focused in [false, true] {
            assert_eq!(
                widths(false, false, focused, Some(1)),
                widths(false, false, focused, Some(0))
            );
        }
        assert_eq!(height(0.), 38.);
        assert_eq!(height(1.), 43.);
        assert_eq!(widths(true, false, false, Some(3600)), [148., 100.]);
        assert_eq!(widths(false, false, true, None), [112., 0.]);
    }
    #[test]
    fn exit_has_no_intermediate_shrink() {
        let mut a = Motion::new(0., SHAPE);
        let mut b = Motion::new(116., SHAPE);
        let now = Instant::now();
        a.target(112., now);
        b.target(0., now);
        for i in 0..=360 {
            let t = now + Duration::from_millis(i);
            assert!((111.999..=116.001).contains(&(a.sample(t) + b.sample(t))));
        }
    }
}
