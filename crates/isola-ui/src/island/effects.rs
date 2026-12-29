//! 单通道强调，固定外部命中范围。业务操作不等待动画完成。
use crate::*;
use isola_core::reminder::Effect;
/// 一个可被更高优先级打断的短动画。
pub(crate) struct Emphasis {
    /// 目标组件。
    page: Page,
    /// 配置选中的曲线。
    kind: Effect,
    /// 开始时刻。
    start: Instant,
    /// 允许打断的优先级。
    priority: Priority,
    /// 本次持续时间。
    duration: Duration,
}
impl Emphasis {
    /// 完成后始终返回零位移，避免最后一帧残留。
    pub fn running(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.start) < self.duration
    }
}
impl Island {
    /// 隐藏、系统轻扰、用户免打扰和减少动态效果均抑制强调。
    pub(crate) fn effects_allowed(&self) -> bool {
        let p = &self.prefs.notification;
        self.presented
            && !self.quiet
            && !self.reduced
            && p.enabled
            && p.motion
            && !p.quiet
            && self.prefs.animation.intensity > 0
    }
    /// 更高等级可打断当前动画，同级短时间重复通知只更新内容。
    pub(crate) fn emphasize(&mut self, page: Page, kind: Effect, priority: Priority) {
        if !self.effects_allowed() || kind == Effect::Off || (self.read_quiet)() {
            return;
        }
        let start = Instant::now();
        if self.emphasis.as_ref().is_some_and(|a| {
            a.priority >= priority
                && (a.running(start)
                    || (a.page == page
                        && a.priority == priority
                        && start.duration_since(a.start)
                            < Duration::from_millis(self.prefs.notification.cooldown_ms.into())))
        }) {
            return;
        }
        let ms = match kind {
            Effect::Ring => 900,
            Effect::Shake => {
                if priority >= Priority::Important {
                    800
                } else {
                    420
                }
            }
            Effect::Wiggle => 480,
            Effect::Pop => 380,
            Effect::Pulse => 600,
            Effect::Off => return,
        };
        let duration = Duration::from_millis(ms).div_f32(self.prefs.animation.speed);
        self.emphasis = Some(Emphasis {
            page,
            kind,
            start,
            priority,
            duration,
        });
        self.wake = None;
    }
    /// 铃铛以挂点为轴，其余图标只移动内部内容。
    pub(crate) fn feedback(&self, page: Page, now: Instant) -> (f32, f32, f32, f32) {
        let Some(a) = self
            .emphasis
            .as_ref()
            .filter(|a| a.page == page && a.running(now))
        else {
            return (0., 0., 0., 1.);
        };
        let t = now.saturating_duration_since(a.start).as_secs_f32() / a.duration.as_secs_f32();
        let k = self.prefs.animation.intensity as f32 * 0.01;
        let wave = |cycles: f32| motion::wave(t, cycles) * k;
        match a.kind {
            Effect::Wiggle | Effect::Ring if matches!(page, Alarm | Clock) => (
                0.,
                0.,
                wave(if a.kind == Effect::Ring { 3. } else { 2. }) * 0.29,
                1.,
            ),
            Effect::Shake | Effect::Ring => (wave(3.) * 3., 0., 0., 1.),
            Effect::Wiggle => (wave(2.) * 2., -wave(1.).abs(), 0., 1.),
            Effect::Pop => (0., -wave(1.) * 3., 0., 1.),
            Effect::Pulse => (0., 0., 0., 1. - wave(1.).abs() * 0.36),
            _ => (0., 0., 0., 1.),
        }
    }
    /// 装饰层不参与命中和宽度计算。
    pub(crate) fn accent(&self, page: Page, now: Instant) -> gpui::Div {
        let (x, y, _, alpha) = self.feedback(page, now);
        div()
            .relative()
            .left(px(x))
            .top(px(y))
            .opacity(alpha)
            .flex()
            .items_center()
    }
}
