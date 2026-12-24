//! 常驻时钟与分离面板。逻辑窗口固定居中，原生命中区域随可见内容变化。
use gpui::{Context, FocusHandle, KeyDownEvent, Task, Window, div, prelude::*, px, rgb, rgba};
use isola_core::{Preferences, clock_text, until_next_minute};
use std::time::Instant;

/// 固定画布宽度，单位为逻辑像素。
pub const WIDTH: f32 = 268.;
/// 画布包含 38 像素时钟、6 像素间隔和 100 像素面板。
pub const HEIGHT: f32 = 144.;

/// 宿主提供的裁剪操作，视图不持有系统句柄。
type ClipWindow = fn(&Window, &[[f32; 5]]) -> bool;

/// 记录当前可见值与起点，允许在动画中途反向。
struct Motion {
    /// 本轮动画开始时的可见值。
    from: f32,
    /// 最终目标值。
    to: f32,
    /// 动画开始的单调时刻。
    start: Instant,
}

impl Motion {
    /// 初始状态无需过渡。
    fn new(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: Instant::now(),
        }
    }

    /// 在当前可见位置改变方向，避免跳回旧端点。
    fn target(&mut self, value: f32) {
        self.from = self.value();
        self.to = value;
        self.start = Instant::now();
    }

    /// 使用三次缓出，220 毫秒后精确返回终值。
    fn value(&self) -> f32 {
        let t = (self.start.elapsed().as_secs_f32() / 0.22).min(1.);
        self.to + (self.from - self.to) * (1. - t).powi(3)
    }
}

/// 常驻时间内容的目标宽度。
fn clock_width(precise: bool) -> f32 {
    if precise { 166. } else { 104. }
}

/// 窗口视图，独立管理短时交互和渲染任务。
pub struct Island {
    /// 当前生效的显示偏好。
    prefs: Preferences,
    /// 保存偏好并返回是否成功。
    save: Box<dyn Fn(Preferences) -> bool>,
    /// 上次切换是否尚未持久化。
    failed: bool,
    /// 键盘焦点用于处理 Esc。
    focus: FocusHandle,
    /// 面板展开程度，范围为 0 到 1。
    panel: Motion,
    /// 主体当前宽度，单位为逻辑像素。
    width: Motion,
    /// 当前分钟的唤醒任务，进入毫秒模式时丢弃以取消。
    wake: Option<Task<()>>,
    /// 宿主提供的原生窗口裁剪函数。
    clip: ClipWindow,
    /// 上次应用的尺寸与缩放，避免毫秒模式反复调用系统 API。
    geometry: Option<(f32, f32, f32)>,
}

impl Island {
    /// 创建时钟，失去窗口激活状态时收起面板。
    pub fn new(
        prefs: Preferences,
        save: impl Fn(Preferences) -> bool + 'static,
        clip: ClipWindow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_window_visibility(window, |this, _, _, cx| {
            this.wake = None;
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.close(cx);
            }
        })
        .detach();
        Self {
            prefs,
            save: Box::new(save),
            failed: false,
            focus: cx.focus_handle(),
            panel: Motion::new(0.),
            width: Motion::new(clock_width(prefs.milliseconds)),
            wake: None,
            clip,
            geometry: None,
        }
    }

    /// 关闭面板，不修改时间精度。
    fn close(&mut self, cx: &mut Context<Self>) {
        if self.panel.to > 0. {
            self.panel.target(0.);
            cx.notify();
        }
    }

    /// 切换精度时立即更新显示，下次渲染将切换刷新策略。
    fn toggle(&mut self, cx: &mut Context<Self>) {
        self.prefs.milliseconds = !self.prefs.milliseconds;
        self.width.target(clock_width(self.prefs.milliseconds));
        self.failed = !(self.save)(self.prefs);
        cx.notify();
    }

    /// 普通模式只安排一次唤醒，回调不保留窗口的强引用。
    fn schedule(&mut self, now: jiff::civil::Time, window: &Window, cx: &mut Context<Self>) {
        if self.prefs.milliseconds {
            self.wake = None;
            window.request_animation_frame();
        } else if self.wake.is_none() {
            let timer = cx.background_executor().timer(until_next_minute(now));
            self.wake = Some(cx.spawn(async move |view, cx| {
                timer.await;
                let _ = view.update(cx, |this, cx| {
                    this.wake = None;
                    cx.notify();
                });
            }));
        }
    }

    /// 面板的布局与裁剪区域使用同一套坐标，间隙可直接点击桌面。
    fn sync_region(&mut self, window: &Window, width: f32, progress: f32) {
        let key = (width, progress, window.scale_factor());
        if self.geometry == Some(key) {
            return;
        }
        let boxes = [
            [(WIDTH - width) / 2., 0., width, 38., 38.],
            [0., 44., WIDTH, 100. * progress, 34.],
        ];
        let count = if progress > 0. { 2 } else { 1 };
        if !(self.clip)(window, &boxes[..count]) {
            tracing::warn!(target:"platform.window","Failed to update window region");
        }
        self.geometry = Some(key);
    }

    /// 独立的毫秒开关与退出入口。
    fn controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let enabled = self.prefs.milliseconds;
        let switch = div()
            .id("precision")
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(9.))
            .text_size(px(13.))
            .text_color(rgb(0xd8d8dc))
            .child("毫秒")
            .child(
                div()
                    .flex()
                    .items_center()
                    .w(px(34.))
                    .h(px(20.))
                    .rounded_full()
                    .bg(rgb(if enabled { 0x36bd69 } else { 0x45454a }))
                    .child(
                        div()
                            .ml(px(if enabled { 16. } else { 2. }))
                            .size(px(16.))
                            .rounded_full()
                            .bg(rgb(0xffffff)),
                    ),
            )
            .on_click(cx.listener(|this, _, _, cx| this.toggle(cx)));
        div()
            .flex()
            .flex_col()
            .w_full()
            .h(px(100.))
            .rounded(px(17.))
            .px(px(17.))
            .bg(rgb(0x17171a))
            .border_1()
            .border_color(rgba(0xffffff18))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(53.))
                    .child(div().text_size(px(15.)).child("时钟"))
                    .child(switch),
            )
            .child(div().h(px(1.)).bg(rgba(0xffffff15)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(44.))
                    .text_size(px(12.))
                    .child(
                        div()
                            .text_color(rgb(if self.failed { 0xffac78 } else { 0x99999f }))
                            .child(if self.failed {
                                "设置未保存"
                            } else {
                                "Isola"
                            }),
                    )
                    .child(
                        div()
                            .id("exit")
                            .cursor_pointer()
                            .text_color(rgb(0xbcbcc3))
                            .hover(|s| s.text_color(rgb(0xffffff)))
                            .py(px(6.))
                            .child("退出")
                            .on_click(|_, _, cx| cx.quit()),
                    ),
            )
    }
}

impl Render for Island {
    /// 每帧只采样一次时钟，动画结束后普通模式恢复按分钟唤醒。
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = jiff::ZonedDateTime::now().time();
        let width = self.width.value();
        let progress = self.panel.value();
        if window.is_visible() {
            self.schedule(now, window, cx);
        }
        if window.is_visible()
            && !self.prefs.milliseconds
            && (width != self.width.to || progress != self.panel.to)
        {
            window.request_animation_frame();
        }
        self.sync_region(window, width, progress);
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .text_color(rgb(0xf8f8fa))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    this.close(cx);
                }
            }))
            .child(
                div()
                    .id("clock")
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .w(px(width))
                    .h(px(38.))
                    .rounded_full()
                    .bg(rgb(0x0b0b0d))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgba(0xffffff26))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x19191c)))
                    .font_family("Consolas")
                    .text_size(px(19.))
                    .child(clock_text(now, self.prefs.milliseconds))
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.panel.to > 0. {
                            this.close(cx);
                        } else {
                            window.activate_window();
                            window.focus(&this.focus, cx);
                            this.panel.target(1.);
                            cx.notify();
                        }
                    })),
            )
            .when(progress > 0., |root| {
                root.child(
                    div()
                        .w_full()
                        .h(px(100. * progress))
                        .overflow_hidden()
                        .opacity(progress)
                        .child(self.controls(cx)),
                )
            })
    }
}
