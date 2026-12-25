//! 常驻时钟与分离面板。逻辑窗口固定居中，原生命中区域随可见内容变化。
mod bar;
mod clock;
mod components;
mod diagnostics;
mod motion;
mod surface;
mod timer;
use Page::{Clock, Timer as Countdown};
use gpui::{ClickEvent, MouseButton, MouseDownEvent, rgba};
use gpui::{
    Context, FocusHandle, FontWeight, KeyDownEvent, Task, Window, div, prelude::*, px, rgb,
};
use isola_core::countdown::{Draft, Timer, TimerId};
use isola_core::interaction::{Interaction, Page};
use isola_core::{Preferences, clock_text, until_next_second};
use motion::{FEEDBACK, Motion, SHAPE};
use std::time::{Duration, Instant};

/// 固定画布宽度，单位为逻辑像素。
pub const WIDTH: f32 = PANEL_WIDTH + 48.;
/// 标准面板宽度，画布两侧另留投影。
const PANEL_WIDTH: f32 = 320.;
/// 主体高度，单位为逻辑像素。
const BAR: f32 = motion::height(0.);
/// 阴影预留空间，不影响可见主体的定位。
const PAD: f32 = 18.;
/// 面板与时钟的垂直间距。
const GAP: f32 = 6.;
/// 时钟面板高度。
const PANEL: f32 = 202.;

/// 画布包含顶部阴影、主体、间距及快捷面板。
pub const HEIGHT: f32 = PAD + motion::height(1.) + GAP + PANEL + 36.;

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
    /// 延迟提交单击，双击取消此任务。
    single: Option<Task<()>>,
    /// 最近一次点击对象。
    last: Option<Page>,
    /// 时长草稿。
    draft: Draft,
    /// 当前任务，包括短暂的完成状态。
    timer: Option<Timer>,
    /// 为新任务分配进程内标识。
    serial: TimerId,
    /// 倒计时热区是否有指针。
    over_timer: bool,
    /// 快捷条独立热区，不延长完成提示。
    over_quick: bool,
    /// 快捷条延迟开合。
    preview_wait: Option<Task<()>>,
    /// 快捷条是否展开。
    preview: bool,
    /// 快捷条透明度与位移进度。
    quick: Motion,
    /// 倒计时高亮。
    timer_light: Motion,
    /// 两个组件的实际占用宽度。
    widths: [Motion; 2],
    /// 退场时保留最后的文字及完成进度。
    snapshot: bar::Snapshot,
    /// 仅展开时启用的外部点击检查。
    outside: Option<Task<()>>,
    /// 原生裁剪入口。
    clip: ClipWindow,
    /// 点击其他窗口的补充判定。
    outside_press: OutsidePress,
    /// 仅在离散状态、缩放或动画起止变化时重建系统区域。
    geometry: Option<(u8, f32, f32)>,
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
            single: None,
            last: None,
            draft: Draft::new(prefs.timer_seconds),
            timer: None,
            serial: TimerId::default(),
            over_timer: false,
            over_quick: false,
            preview_wait: None,
            preview: false,
            quick: Motion::new(0., FEEDBACK),
            timer_light: Motion::new(0., Duration::from_millis(120)),
            widths: [
                Motion::new(if prefs.milliseconds { 148. } else { 112. }, SHAPE),
                Motion::new(0., SHAPE),
            ],
            snapshot: bar::Snapshot::default(),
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

    /// 只在详情打开期间兜底检查点击其他非激活窗口的情况，不持续监听桌面。
    fn watch_outside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        cx.notify();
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

    /// 关闭详情不会取消业务聚焦或运行中的计时。
    fn close(&mut self, cx: &mut Context<Self>) {
        self.single = None;
        self.last = None;
        self.outside = None;
        self.interaction.expanded = false;
        self.hide_preview();
        self.over_timer = false;
        self.highlight.target(0., Instant::now());
        self.timer_light.target(0., Instant::now());
        self.draft.selected = None;
        cx.notify();
    }
    /// 取消临时预览和正在等待的悬停任务。
    fn hide_preview(&mut self) {
        self.preview_wait = None;
        self.preview = false;
        self.over_quick = false;
    }
    /// 两个聚焦入口使用同一切换规则。
    fn toggle_focus(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.close(cx);
        self.interaction.toggle_focus(page);
        window.focus(&self.focus, cx);
    }
    /// 组件单击延迟到快速双击窗口之后，第二次点击按系统计数识别。
    fn click(&mut self, page: Page, e: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.hide_preview();
        self.single = None;
        if page == Countdown && self.timer.is_none() {
            return;
        }
        let double = e.click_count().is_multiple_of(2) && self.last == Some(page);
        self.last = Some(page);
        if page == Countdown
            && self
                .timer
                .is_some_and(|t| t.remaining(Instant::now()).is_zero())
        {
            self.finish();
            self.interaction.page = Countdown;
            self.interaction.expanded = true;
            self.watch_outside(window, cx);
            cx.notify();
            return;
        }
        if double {
            self.toggle_focus(page, window, cx);
            return;
        }
        window.focus(&self.focus, cx);
        let wait = cx.background_executor().timer(Duration::from_millis(220));
        self.single = Some(cx.spawn_in(window, async move |view, cx| {
            wait.await;
            let _ = view.update_in(cx, |this, window, cx| {
                this.single = None;
                this.interaction.click(page);
                this.draft.selected = None;
                this.watch_outside(window, cx);
                cx.notify();
            });
        }));
        cx.notify();
    }
    /// 倒计时和快捷条之间允许短暂穿越空隙。时钟只改变高亮。
    fn hover(&mut self, page: Page, inside: bool, cx: &mut Context<Self>) {
        let now = Instant::now();
        let light = if inside { 0.065 } else { 0. };
        if page == Clock {
            self.highlight.target(light, now);
            cx.notify();
            return;
        }
        self.over_timer = inside;
        self.timer_light.target(light, now);
        cx.notify();
        self.preview_hover(cx);
    }

    /// 两个热区的并集控制快捷条，仅主岛计时热区控制完成保留。
    fn preview_hover(&mut self, cx: &mut Context<Self>) {
        let inside = self.over_timer || self.over_quick;
        self.preview_wait = None;
        if self.interaction.expanded || self.single.is_some() || self.preview == inside {
            return;
        }
        let wait = cx
            .background_executor()
            .timer(Duration::from_millis(if inside { 280 } else { 180 }));
        self.preview_wait = Some(cx.spawn(async move |view, cx| {
            wait.await;
            let _ = view.update(cx, |this, cx| {
                this.preview = inside
                    && this
                        .timer
                        .is_some_and(|t| !t.remaining(Instant::now()).is_zero());
                cx.notify();
            });
        }));
    }
    /// 退场前释放控制权并清理快捷条，保留最后一帧以便淡出。
    fn finish(&mut self) {
        self.timer = None;
        self.wake = None;
        self.interaction.release_timer();
        self.hide_preview();
        self.over_timer = false;
        self.timer_light.target(0., Instant::now());
    }
    /// 仅过渡、可见毫秒和运行中的进度环需要连续帧。
    fn schedule(
        &mut self,
        frame: Instant,
        time: jiff::civil::Time,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let moving = [
            &self.panel,
            &self.zoom,
            &self.precision,
            &self.highlight,
            &self.quick,
            &self.timer_light,
            &self.widths[0],
            &self.widths[1],
        ]
        .iter()
        .any(|m| m.running(frame));
        if !self.presented || !window.is_visible() {
            self.wake = None;
            self.frames = Default::default();
            return;
        }
        self.frames.observe(frame, moving);
        let ms = self.prefs.milliseconds
            && (self.interaction.focus != Some(Countdown)
                || (self.interaction.expanded && self.interaction.page == Clock));
        let wait = self.timer.and_then(|t| t.refresh_after(frame));
        if moving || ms || wait == Some(Duration::ZERO) {
            self.wake = None;
            window.request_animation_frame();
        } else if self.wake.is_none() {
            let wall = until_next_second(time);
            let timer = cx
                .background_executor()
                .timer(wait.map_or(wall, |delay| delay.min(wall)));
            self.wake = Some(cx.spawn(async move |view, cx| {
                timer.await;
                let _ = view.update(cx, |this, cx| {
                    this.wake = None;
                    cx.notify();
                });
            }));
        }
    }
    /// 形态切换期间一次性预留最大宽度，避免按帧修改原生区域。
    fn sync_region(&mut self, window: &Window, frame: Instant, width: f32) {
        let mode = if self.interaction.expanded || self.panel.running(frame) {
            2
        } else if self.preview || self.quick.running(frame) {
            1
        } else {
            0
        };
        let width = if self.widths.iter().any(|m| m.running(frame)) {
            300.
        } else {
            width
        } + 2. * PAD;
        let key = (mode, width, window.scale_factor());
        if self.geometry == Some(key) {
            return;
        }
        let (w, h) = if mode == 2 {
            (WIDTH, PANEL + 54.)
        } else {
            (QUICK_W + 40., QUICK_H + 50.)
        };
        let boxes = [
            [
                (WIDTH - width) / 2.,
                0.,
                width,
                PAD + motion::height(1.) + if mode == 0 { 24. } else { 4. },
                56.,
            ],
            [(WIDTH - w) / 2., PAD + BAR + GAP - 12., w, h, 56.],
        ];
        if (self.clip)(window, &boxes[..if mode == 0 { 1 } else { 2 }]) {
            self.geometry = Some(key)
        }
    }
}
/// 快捷控制条宽度。
const QUICK_W: f32 = 180.;
/// 快捷控制条高度。
const QUICK_H: f32 = 44.;

impl Render for Island {
    /// 主岛、面板和倒计时都使用同一帧时间，避免跨秒绘制。
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = Instant::now();
        let local = jiff::ZonedDateTime::now();
        self.update_bar(frame);
        let open = self.interaction.expanded;
        if !open {
            self.outside = None;
        }
        self.panel.transition(
            if open { 1. } else { 0. },
            frame,
            if open { 280 } else { 190 },
        );
        self.quick
            .transition(if self.preview { 1. } else { 0. }, frame, 180);
        let panel = self.panel.sample(frame);
        let quick = self.quick.sample(frame);
        let width = self.widths.iter().map(|m| m.sample(frame)).sum::<f32>();
        let height = motion::height(self.zoom.sample(frame));
        self.schedule(frame, local.time(), window, cx);
        self.sync_region(window, frame, width);
        let top = PAD + height + GAP - 8. * (1. - panel);
        let precision = self.precision.sample(frame);
        let bar = self
            .bar(frame, &local, width, height, cx)
            .into_any_element();
        div()
            .relative()
            .size_full()
            .font_family(self.font)
            .text_color(rgb(0xf8f8fa))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| this.key(e, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    let x = (f32::from(e.position.x) - WIDTH / 2.).abs();
                    let y = f32::from(e.position.y);
                    let within = x <= width / 2. && (PAD..=PAD + height).contains(&y);
                    let detail = x <= PANEL_WIDTH / 2. && (top..=top + PANEL).contains(&y);
                    if !within && !detail && this.interaction.expanded {
                        this.close(cx)
                    }
                }),
            )
            .child(bar)
            .when(quick > 0. && !open, |root| {
                root.child(self.quick_bar(PAD + height + GAP - 5. * (1. - quick), quick, cx))
            })
            .when(panel > 0., |root| {
                let face = match self.interaction.page {
                    Clock => self.face(&local, precision, cx).into_any_element(),
                    Countdown => self.timer_face(frame, cx).into_any_element(),
                };
                root.child(
                    div()
                        .absolute()
                        .left(px((WIDTH - PANEL_WIDTH) / 2.))
                        .top(px(top))
                        .w(px(PANEL_WIDTH))
                        .h(px(PANEL))
                        .opacity(panel)
                        .child(surface::panel(panel))
                        .child(face)
                        .when(!open, |d| {
                            d.child(div().absolute().top_0().left_0().size_full().occlude())
                        }),
                )
            })
    }
}
