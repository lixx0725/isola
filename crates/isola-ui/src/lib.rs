//! 常驻时钟与分离面板。逻辑窗口固定居中，原生命中区域随可见内容变化。
mod clock;
mod components;
mod diagnostics;
mod motion;
mod surface;
use gpui::{
    Context, FocusHandle, FontWeight, KeyDownEvent, Task, Window, div, prelude::*, px, rgb,
};
use gpui::{MouseButton, MouseDownEvent, MouseUpEvent, rgba};
use isola_core::interaction::{HOLD, Interaction};
use isola_core::{Preferences, clock_text, until_next_second};
use motion::{FEEDBACK, Motion, SHAPE};
use std::time::{Duration, Instant};

/// 固定画布宽度，单位为逻辑像素。
pub const WIDTH: f32 = PANEL_WIDTH + 48.;
/// 标准面板宽度，画布两侧另留投影。
const PANEL_WIDTH: f32 = 320.;
/// 主体高度，单位为逻辑像素。
const BAR: f32 = 38.;
/// 阴影预留空间，不影响可见主体的定位。
const PAD: f32 = 18.;
/// 面板与时钟的垂直间距。
const GAP: f32 = 6.;
/// 时钟面板高度。
const PANEL: f32 = 202.;

/// 画布包含顶部阴影、主体、间距及快捷面板。
pub const HEIGHT: f32 = PAD + BAR + GAP + PANEL + 36.;

/// 以主屏工作区高度取 7%，锚点为可见主体上边缘。
pub fn window_top(work_height: f32) -> f32 {
    (work_height * 0.07).clamp(24., 80.) - PAD
}

/// 仅读取本机安装的字体，兼容 Windows 将 Medium 单列为一个字体族。
fn local_font(cx: &Context<Island>) -> &'static str {
    let installed = cx.text_system().all_font_names();
    for family in ["Maple Mono NF CN Medium", "Maple Mono NF CN"] {
        if installed
            .iter()
            .any(|name| name.eq_ignore_ascii_case(family))
        {
            return family;
        }
    }
    tracing::warn!(target:"time.clock","Maple Mono NF CN unavailable, using system font");
    ".SystemUIFont"
}

/// 宿主提供的裁剪操作，视图不持有系统句柄。
type ClipWindow = fn(&Window, &[[f32; 5]]) -> bool;

/// 平台只报告其他窗口当前是否按下左键，不向视图暴露系统句柄。
type OutsidePress = fn(&Window) -> bool;

/// 时钟交互独立于动画。失焦、托盘隐藏和手动收起均可取消进行中的按压。
pub struct Island {
    /// 本机字体族。
    font: &'static str,
    /// 常驻偏好，与聚焦状态分开保存。
    prefs: Preferences,
    /// 持久化请求。
    save: Box<dyn Fn(Preferences) -> bool>,
    /// 写入失败提示。
    failed: bool,
    /// GPUI 键盘焦点，与时钟业务聚焦相互独立。
    focus: FocusHandle,
    /// 交互状态机。
    interaction: Interaction,
    /// 托盘是否允许显示。
    presented: bool,
    /// 面板显隐进度。
    panel: Motion,
    /// 聚焦形态进度。
    zoom: Motion,
    /// 毫秒开关与小数宽度。
    precision: Motion,
    /// 组件内部高亮透明度。
    highlight: Motion,
    /// 下一整秒唤醒。
    wake: Option<Task<()>>,
    /// 长按计时，松开时取消。
    hold: Option<Task<()>>,
    /// 仅展开时启用的外部点击检查。
    outside: Option<Task<()>>,
    /// 原生裁剪入口。
    clip: ClipWindow,
    /// 点击其他窗口的补充判定。
    outside_press: OutsidePress,
    /// 仅在离散状态、缩放或动画起止变化时重建系统区域。
    geometry: Option<(bool, bool, bool, f32)>,
    /// 一次过渡的帧间隔统计。
    frames: diagnostics::FrameStats,
}

impl Island {
    /// 绑定可见性和失焦处理，后台窗口不申请动画帧。
    pub fn new(
        prefs: Preferences,
        save: impl Fn(Preferences) -> bool + 'static,
        clip: ClipWindow,
        outside_press: OutsidePress,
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
            font: local_font(cx),
            focus: cx.focus_handle(),
            interaction: Interaction::default(),
            presented: true,
            clip,
            outside_press,
            geometry: None,
            panel: Motion::new(0., SHAPE),
            zoom: Motion::new(0., SHAPE),
            precision: Motion::new(if prefs.milliseconds { 1. } else { 0. }, FEEDBACK),
            highlight: Motion::new(0., Duration::from_millis(120)),
            wake: None,
            hold: None,
            outside: None,
            frames: diagnostics::FrameStats::default(),
        }
    }

    /// 隐藏时立即停止高频刷新并关闭详情，恢复时保留聚焦意图。
    pub fn set_presented(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.presented = visible;
        if !visible {
            self.wake = None;
            self.close(cx);
            self.panel = Motion::new(0., SHAPE);
        }
        cx.notify();
    }

    /// 所有状态变化都从当前可见位置过渡，收起比展开更快。
    fn transition(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let state = &self.interaction;
        if !state.expanded {
            self.outside = None;
        }
        self.panel.transition(
            if state.expanded { 1. } else { 0. },
            now,
            if state.expanded { 280 } else { 190 },
        );
        self.zoom
            .transition(if state.focused { 1. } else { 0. }, now, 420);
        self.highlight.target(state.highlight(), now);
        cx.notify();
    }

    /// 预览不再属于时钟。悬停仅改变高亮，离开不会取消点击展开。
    fn hover(&mut self, inside: bool, cx: &mut Context<Self>) {
        if !inside {
            self.hold = None;
        }
        self.interaction.hover(inside);
        self.transition(cx);
    }

    /// 失焦、外部点击和托盘隐藏均不改变用户的聚焦选择。
    fn close(&mut self, cx: &mut Context<Self>) {
        self.hold = None;
        self.interaction.hover(false);
        self.interaction.dismiss();
        self.transition(cx);
    }

    /// 详情右下角或主体左端的四角按钮切换展示权。
    fn toggle_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hold = None;
        self.interaction.toggle_focus();
        window.focus(&self.focus, cx);
        self.transition(cx);
    }

    /// 长按先于抬起生效，按压中移出时取消。
    fn press(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.interaction.press(Instant::now());
        self.transition(cx);
        let wait = cx.background_executor().timer(HOLD);
        self.hold = Some(cx.spawn_in(window, async move |view, cx| {
            wait.await;
            let _ = view.update_in(cx, |this, window, cx| {
                if !window.is_window_hovered() {
                    this.hover(false, cx);
                    return;
                }
                if this.interaction.hold(Instant::now()) {
                    window.focus(&this.focus, cx);
                    this.transition(cx);
                }
            });
        }));
    }

    /// 只在详情打开期间兜底检查点击其他非激活窗口的情况，不持续监听桌面。
    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hold = None;
        self.interaction.release(Instant::now());
        window.focus(&self.focus, cx);
        if self.interaction.expanded {
            window.activate_window();
            let executor = cx.background_executor().clone();
            self.outside = Some(cx.spawn_in(window, async move |view, cx| {
                loop {
                    executor.timer(Duration::from_millis(32)).await;
                    let keep = view.update_in(cx, |this, window, cx| {
                        if !this.interaction.expanded {
                            return false;
                        }
                        if (this.outside_press)(window) {
                            this.close(cx);
                            return false;
                        }
                        true
                    });
                    if !matches!(keep, Ok(true)) {
                        break;
                    }
                }
            }));
        }
        self.transition(cx);
    }

    /// 快捷开关不改变面板或聚焦状态。
    fn toggle(&mut self, cx: &mut Context<Self>) {
        self.prefs.milliseconds = !self.prefs.milliseconds;
        self.precision.target(
            if self.prefs.milliseconds { 1. } else { 0. },
            Instant::now(),
        );
        self.failed = !(self.save)(self.prefs);
        cx.notify();
    }

    /// 动画期间和毫秒模式请求显示帧，普通模式仅在下一整秒重新绘制。
    fn schedule(
        &mut self,
        frame: Instant,
        time: jiff::civil::Time,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let moving = [&self.panel, &self.zoom, &self.precision, &self.highlight]
            .iter()
            .any(|m| m.running(frame));
        let visible = self.presented && window.is_visible();
        if visible {
            self.frames.observe(frame, moving);
        } else {
            self.frames = diagnostics::FrameStats::default();
        }
        if !visible {
            self.wake = None;
            return;
        }
        if moving || self.prefs.milliseconds {
            window.request_animation_frame();
        }
        if self.prefs.milliseconds {
            self.wake = None;
        } else if self.wake.is_none() {
            let timer = cx.background_executor().timer(until_next_second(time));
            self.wake = Some(cx.spawn(async move |view, cx| {
                timer.await;
                let _ = view.update(cx, |this, cx| {
                    this.wake = None;
                    cx.notify();
                });
            }));
        }
    }

    /// 动画起点一次性预留终点空间，避免每帧重建 HRGN。可见边缘与原生裁剪保持距离。
    fn sync_region(&mut self, window: &Window, frame: Instant) {
        let detail = self.interaction.expanded || self.panel.running(frame);
        let focused = self.interaction.focused || self.zoom.running(frame);
        let precise = self.prefs.milliseconds || self.precision.running(frame);
        let key = (detail, focused, precise, window.scale_factor());
        if self.geometry == Some(key) {
            return;
        }
        let width =
            bar_width(if focused { 1. } else { 0. }, if precise { 1. } else { 0. }) + 2. * PAD;
        let boxes = [
            [
                (WIDTH - width) / 2.,
                0.,
                width,
                PAD + 43. + if detail { 4. } else { 24. },
                56.,
            ],
            [0., PAD + BAR + GAP - 12., WIDTH, PANEL + 48., 72.],
        ];
        if (self.clip)(window, &boxes[..if detail { 2 } else { 1 }]) {
            self.geometry = Some(key);
        } else {
            tracing::warn!(target:"platform.window","Failed to update window region");
        }
    }
}

/// 根据 Maple Mono 半角字符宽度计算主体，两侧预留同样的空间。
fn bar_width(zoom: f32, precision: f32) -> f32 {
    40. + (8. + 4. * precision) * (15. + 4. * zoom) * 0.6 + zoom * 32.
}

impl Render for Island {
    /// 主岛、面板和高亮共用一帧的时间快照，避免相邻元素跨秒显示。
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = Instant::now();
        let local = jiff::ZonedDateTime::now();
        self.schedule(frame, local.time(), window, cx);
        self.sync_region(window, frame);
        let panel = self.panel.sample(frame);
        let zoom = self.zoom.sample(frame);
        let precision = self.precision.sample(frame);
        let highlight = self.highlight.sample(frame);
        let size = 15. + 4. * zoom;
        let width = bar_width(zoom, precision);
        let height = BAR + 5. * zoom;
        let top = PAD + height + GAP - 8. * (1. - panel);
        let exit = self.interaction.focused && self.interaction.hovered;
        let digits = div()
            .id("clock")
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .w(px(width - 20. - zoom * 32.))
                    .h(px(27. + 4. * zoom))
                    .bg(rgba(0xffffff00 | (highlight * 255.).round() as u32))
                    .text_size(px(size))
                    .line_height(px(size + 5.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(0xf5f5f7))
                    .whitespace_nowrap()
                    .child(clock_text(local.time(), false))
                    .when(precision > 0., |d| {
                        d.child(
                            div()
                                .flex_none()
                                .w(px(precision * size * 2.4))
                                .overflow_hidden()
                                .opacity(precision)
                                .child(format!(".{:03}", local.millisecond())),
                        )
                    }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| this.press(window, cx)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, window, cx| this.release(window, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.hover(false, cx)),
            );
        let bar = div()
            .id("island")
            .absolute()
            .top(px(PAD))
            .left(px((WIDTH - width) / 2.))
            .w(px(width))
            .h(px(height))
            .rounded_full()
            .on_hover(cx.listener(|this, inside: &bool, _, cx| this.hover(*inside, cx)))
            .child(surface::capsule())
            .when(zoom > 0., |d| d.child(surface::progress(local.second())))
            .child(digits)
            .when(exit, |d| {
                d.child(
                    components::focus_button("leave-focus", true)
                        .occlude()
                        .absolute()
                        .left(px(5.))
                        .top(px((height - 26.) / 2.))
                        .on_click(cx.listener(|this, _, window, cx| this.toggle_focus(window, cx))),
                )
            });
        div()
            .relative()
            .size_full()
            .font_family(self.font)
            .text_color(rgb(0xf8f8fa))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    this.hold = None;
                    this.interaction.escape();
                    this.transition(cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    // 窗口内的阴影和间隙也属于外部点击。
                    let x = (f32::from(e.position.x) - WIDTH / 2.).abs();
                    let y = f32::from(e.position.y);
                    let within_bar = x <= width / 2. && (PAD..=PAD + height).contains(&y);
                    let within_panel = x <= PANEL_WIDTH / 2. && (top..=top + PANEL).contains(&y);
                    if this.interaction.expanded && !within_bar && !within_panel {
                        this.close(cx);
                    }
                }),
            )
            .child(bar)
            .when(panel > 0., |root| {
                root.child(
                    div()
                        .absolute()
                        .left(px((WIDTH - PANEL_WIDTH) / 2.))
                        .top(px(top))
                        .w(px(PANEL_WIDTH))
                        .h(px(PANEL))
                        .opacity(panel)
                        .child(surface::panel(panel))
                        .child(self.face(&local, precision, cx))
                        .when(!self.interaction.expanded, |d| {
                            // 退出动画期间保留视觉内容，并阻止点击已关闭的控件。
                            d.child(div().absolute().top_0().left_0().size_full().occlude())
                        }),
                )
            })
    }
}
