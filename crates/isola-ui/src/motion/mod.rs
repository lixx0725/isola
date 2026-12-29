//! 同一帧共用单调时刻。新目标从当前可见值开始，动画不修改业务状态。
use std::time::{Duration, Instant};

thread_local! {static SPEED:std::cell::Cell<f32>=const{std::cell::Cell::new(1.)};}
/// 倍速只用于新过渡，不改变正在播放的曲线。
pub fn speed(value: f32) {
    SPEED.set(value);
}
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
    /// 实际过渡时间。
    elapsed_limit: Duration,
}

impl Motion {
    /// 初始值直接可见。
    pub fn new(value: f32, duration: Duration) -> Self {
        Self {
            from: value,
            to: value,
            start: Instant::now(),
            duration,
            elapsed_limit: duration,
        }
    }

    /// 对齐原型的 cubic-bezier(.28,.82,.24,1)。二分求时间参数，避免直接把横轴当参数。
    pub fn sample(&self, now: Instant) -> f32 {
        let t = (now.saturating_duration_since(self.start).as_secs_f32()
            / self.elapsed_limit.as_secs_f32())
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
            self.elapsed_limit = duration.div_f32(SPEED.get());
        }
    }

    /// 减少动态效果时直接采用目标尺寸。
    pub fn finish(&mut self) {
        self.from = self.to;
    }
    /// 动画结束无需额外请求帧。
    pub fn running(&self, now: Instant) -> bool {
        self.from != self.to && now.saturating_duration_since(self.start) < self.elapsed_limit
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
        m.transition(1., t, 240);
        let mut prev = 0.;
        for i in 0..=240 {
            let next = m.sample(t + Duration::from_millis(i));
            assert!(next >= prev && next <= 1.);
            prev = next;
        }
        let end = t + Duration::from_millis(240);
        assert_eq!(m.sample(end), 1.);
        m.transition(0., end, 180);
        let mid = end + Duration::from_millis(60);
        let current = m.sample(mid);
        m.transition(1., mid, 240);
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

/// 注册页面共享一条指示线。退场页的位移和透明度独立保留，可随时反向。
pub struct Tabs<const N: usize> {
    /// 当前目标页序号。
    selected: usize,
    /// 各页内容透明度。
    pub opacity: [Motion; N],
    /// 各页相对中心的水平偏移。
    pub offset: [Motion; N],
    /// 标签亮度。
    pub tint: [Motion; N],
    /// 指示器中心，以页宽为单位。
    pub indicator: Motion,
}
impl<const N: usize> Tabs<N> {
    /// 重新打开面板时直接显示目标页。
    pub fn new(index: usize) -> Self {
        let values =
            || std::array::from_fn(|i| Motion::new(if index == i { 1. } else { 0. }, FEEDBACK));
        Self {
            selected: index,
            opacity: values(),
            offset: std::array::from_fn(|_| Motion::new(0., FEEDBACK)),
            tint: values(),
            indicator: Motion::new(index as f32, Duration::from_millis(280)),
        }
    }
    /// 切页不重建面板，在同一帧更新所有目标。
    pub fn update(&mut self, index: usize, position: usize, now: Instant) {
        let sign = if position as f32 > self.indicator.to {
            1.
        } else {
            -1.
        };
        self.indicator.target(position as f32, now);
        if self.selected == index {
            return;
        }

        let old = self.selected;
        self.opacity[old].retarget(0., now, Duration::from_millis(130));
        self.offset[old].retarget(-6. * sign, now, Duration::from_millis(130));
        if self.opacity[index].sample(now) == 0. {
            self.offset[index] = Motion::new(10. * sign, FEEDBACK);
        }
        self.opacity[index].retarget(1., now, Duration::from_millis(220));
        self.offset[index].retarget(0., now, Duration::from_millis(220));
        self.tint[old].target(0., now);
        self.tint[index].target(1., now);

        self.selected = index;
    }
    /// 所有曲线结束即停止动画请求。
    pub fn running(&self, now: Instant) -> bool {
        self.indicator.running(now)
            || self
                .opacity
                .iter()
                .chain(&self.offset)
                .chain(&self.tint)
                .any(|m| m.running(now))
    }
}

/// 三项同时显示时先收紧留白，保持毫秒和小时完整。
pub fn combined(mut pair: [f32; 2], watch: Option<usize>, focused: bool) -> [f32; 3] {
    let Some(len) = watch else {
        return [pair[0], pair[1], 0.];
    };
    if focused {
        return [0., 0., (len as f32 * 11.4 + 36.).clamp(128., 220.)];
    }
    let w = (len as f32 * 7.8 + 26.).clamp(90., 150.);
    let extra = (pair[0] + pair[1] + w - 320.).max(0.);
    pair[0] -= extra.min(18.);
    pair[1] -= (extra - 18.).clamp(0., 16.);
    [pair[0], pair[1], w - (extra - 34.).max(0.)]
}
#[cfg(test)]
mod transition_tests {
    use super::*;
    #[test]
    fn reversal_keeps_position() {
        let mut tabs = Tabs::<4>::new(0);
        let t = Instant::now();
        tabs.update(2, 2, t);
        let mid = t + Duration::from_millis(70);
        let x = tabs.indicator.sample(mid);
        let alpha = tabs.opacity[0].sample(mid);
        tabs.update(0, 0, mid);
        assert_eq!(tabs.indicator.sample(mid), x);
        assert_eq!(tabs.opacity[0].sample(mid), alpha);
        let end = mid + SHAPE;
        assert!(!tabs.running(end));
        assert_eq!(tabs.opacity[0].sample(end), 1.);
        assert_eq!(tabs.opacity[2].sample(end), 0.);
    }
    #[test]
    fn full_width() {
        for n in [8, 11, 12, 14] {
            let w = combined([148., 100.], Some(n), false);
            assert!(w.iter().sum::<f32>() <= 320.001);
            assert!(w[0] >= 130. && w[1] >= 84. && w[2] >= 90.);
        }
    }
}

#[cfg(test)]
mod alarm_tests {
    use super::*;
    #[test]
    fn four_pages_and_reduced_motion() {
        let t = Instant::now();
        let mut tabs = Tabs::<4>::new(0);
        for i in [1, 3, 2, 0, 1] {
            tabs.update(i, i, t);
        }
        let end = t + SHAPE;
        assert_eq!(tabs.indicator.sample(end), 1.);
        assert_eq!(
            tabs.opacity.each_ref().map(|m| m.sample(end)),
            [0., 1., 0., 0.]
        );
        let mut m = Motion::new(0., SHAPE);
        m.target(76., t);
        m.finish();
        assert_eq!(m.sample(t), 76.);
        assert!(!m.running(t));
    }
}

/// 接管后以固定周期完成三圈。低动态模式立即使用静态轮廓。
pub const SWEEP: Duration = Duration::from_millis(3150);
/// 返回流光的周长位置和基础轮廓透明度，结束后平滑接入呼吸。
pub fn reminder_phase(age: Duration, still: bool) -> (Option<f32>, f32) {
    if still {
        return (None, 0.62);
    }
    if age < SWEEP {
        return (Some(3. * age.as_secs_f32() / SWEEP.as_secs_f32()), 0.62);
    }
    let pulse = 0.4 + 0.22 * ((age - SWEEP).as_secs_f32() * 2.4).cos();
    (None, pulse)
}
#[test]
fn sweep_is_finite_and_reduced_mode_is_static() {
    for lap in 0..3 {
        let age = Duration::from_millis(1050 * lap);
        assert!((reminder_phase(age, false).0.unwrap() - lap as f32).abs() < 0.0001);
    }
    assert_eq!(reminder_phase(SWEEP, false).0, None);
    assert!((reminder_phase(SWEEP, false).1 - 0.62).abs() < 0.0001);
    assert_eq!(
        reminder_phase(Duration::ZERO, true),
        reminder_phase(SWEEP, true)
    );
}

/// 超过常用宽度时只收起星期，保留其他任务的完整读数。
pub fn date_width(occupied: f32) -> f32 {
    if occupied > 298. { 60. } else { 84. }
}
#[test]
fn all_readouts_fit_with_date() {
    for precise in [true, false] {
        for seconds in [None, Some(60), Some(3600)] {
            for watch in [None, Some(8), Some(14)] {
                for alarm in [0., 76.] {
                    let used = combined(widths(precise, false, false, seconds), watch, false)
                        .iter()
                        .sum::<f32>()
                        + alarm;
                    assert!(used + date_width(used) <= 456.01);
                }
            }
        }
    }
}

#[test]
fn configurable_speed_and_tab_position() {
    speed(2.);
    let mut m = Motion::new(0., SHAPE);
    let start = Instant::now();
    m.target(1., start);
    assert!(!m.running(start + SHAPE / 2));
    speed(1.);
    let mut tabs = Tabs::<4>::new(0);
    tabs.update(2, 1, start);
    assert_eq!(tabs.indicator.sample(start + SHAPE), 1.);
    assert_eq!(tabs.opacity[2].sample(start + SHAPE), 1.);
}

/// 固定周期数的衰减波，过期采样严格回到初始位置。
pub fn wave(t: f32, cycles: f32) -> f32 {
    let t = t.clamp(0., 1.);
    (std::f32::consts::TAU * cycles * t).sin() * (1. - t)
}
#[test]
fn attention_returns_to_rest() {
    for n in [1., 2., 3.] {
        assert_eq!(wave(0., n), 0.);
        assert_eq!(wave(1.5, n), 0.);
        assert!(wave(0.25 / n, n) > wave(0.75 / n, n));
        for i in 0..100 {
            let t = i as f32 / 100.;
            assert!(wave(t, n).abs() <= 1. - t);
        }
    }
}
