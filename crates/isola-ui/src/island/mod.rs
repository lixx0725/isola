//! 岛只负责统一排版、外壳、裁剪和刷新，不读取特定组件的配置。
mod surface;
use crate::{
    components::{Appearance, RenderContext, View},
    layout::{GAP, Row},
    theme::{TextStyleExt, Theme},
};
use gpui::{Task, Window, div, prelude::*, px};
use isola_core::{
    component::{ComponentContext, ComponentRegistry, Refresh},
    services::AppServices,
};
/// 原生透明窗口宽度，包含阴影余量。
pub const WIDTH: f32 = 364.;
/// 包含底部投影的原生窗口高度。
pub const HEIGHT: f32 = 284.;
/// 窗口原点与胶囊顶部之间的距离。
pub const PAD: f32 = 14.;
/// 与设计稿一致的逻辑高度。
const BAR: f32 = 38.;

/// 原生窗口只接收几何参数。
type Clip = fn(&Window, &[[f32; 5]]) -> bool;
/// 所有组件共用一个窗口和一个定时唤醒。
pub struct Island<P: Appearance> {
    /// 应用注入的服务。
    services: AppServices,
    /// 最近的配置快照。
    prefs: P,
    /// 注册表拥有展示实例与生命周期。
    components: ComponentRegistry<P, dyn View<P>>,
    /// 布局缓存。
    row: Row,
    /// 共享主题。
    theme: Theme,
    /// 托盘可见性。
    presented: bool,
    /// 取消旧任务后再调度新帧。
    wake: Option<Task<()>>,
    /// 已生效的原生宽度和 DPI。
    region: Option<(f32, f32, bool)>,
    /// 面板以稳定组件身份关联，重排后不能误开相邻组件。
    opened: Option<isola_core::component::ComponentId>,
    /// 键盘关闭仅在本窗口获得焦点时生效。
    focus: gpui::FocusHandle,
    /// 平台回调。
    clip: Clip,
}
impl<P: Appearance> Island<P> {
    /// 首次渲染前完成注册、激活和测量。
    pub fn new(
        prefs: P,
        components: ComponentRegistry<P, dyn View<P>>,
        services: AppServices,
        clip: Clip,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let theme = Theme::new(cx, prefs.family());
        cx.observe_window_activation(window, |view, window, cx| {
            if !window.is_window_active() && view.opened.take().is_some() {
                cx.notify();
            }
        })
        .detach();
        let mut island = Self {
            opened: None,
            focus: cx.focus_handle(),
            services,
            prefs,
            theme,
            components,
            row: Row::default(),
            presented: true,
            wake: None,
            region: None,
            clip,
        };
        island.rebuild(window);
        island
    }
    /// 尺寸变化时统一测量，不在逐帧绘制中查询字体。
    fn rebuild(&mut self, window: &Window) {
        self.components.reconcile(&ComponentContext {
            preferences: &self.prefs,
            services: &self.services,
        });
        self.row = Row::measure(
            self.components
                .active()
                .filter_map(|c| c.compact())
                .map(|c| c.measure(window, &self.theme)),
            WIDTH - 32.,
        );
        // 组件被停用或收纳时必须一并收起面板，避免透明区域继续拦截鼠标。
        if let Some(id) = self.opened
            && !self
                .components
                .active()
                .filter(|c| c.compact().is_some())
                .take(self.row.slots.len())
                .any(|c| c.descriptor().id == id && c.panel().is_some())
        {
            self.opened = None;
        }
        self.wake = None;
    }
    /// 换源只刷新当前帧，不重新测量字体。
    pub fn set_services(&mut self, services: AppServices, cx: &mut Context<Self>) {
        self.services = services;
        self.components.reconcile(&ComponentContext {
            preferences: &self.prefs,
            services: &self.services,
        });
        self.wake = None;
        cx.notify();
    }
    /// 托盘隐藏不等于禁用组件。
    pub fn set_presented(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.presented = shown;
        if !shown {
            self.opened = None;
        }
        self.wake = None;
        cx.notify();
    }
    /// 仅消费验证通过的配置。
    pub fn apply(&mut self, next: P, window: &Window, cx: &mut Context<Self>) {
        if next == self.prefs {
            return;
        }
        if next.family() != self.prefs.family() {
            self.theme = Theme::new(cx, next.family());
        }
        self.prefs = next;
        self.rebuild(window);
        self.clip_surface(window);
        cx.notify();
    }
    /// Windows 区域只在几何信息改变时提交，禁用时使用空区域。
    fn clip_surface(&mut self, window: &Window) {
        let width = self.row.width;
        let key = (width, window.scale_factor(), self.opened.is_some());
        if self.region == Some(key) {
            return;
        }
        // 设计约定：扩展窗口不扩大收起状态的命中区域。
        let boxes = [
            [
                (WIDTH - width) / 2. - 12.,
                0.,
                width + 24.,
                PAD + BAR + 6.,
                58.,
            ],
            [(WIDTH - 320.) / 2., PAD + BAR + 6., 320., 202., 44.],
        ];
        if (self.clip)(
            window,
            &boxes[..if width == 0. {
                0
            } else if self.opened.is_some() {
                2
            } else {
                1
            }],
        ) {
            self.region = Some(key);
        }
    }
    /// 同一时刻只保留一个秒边界唤醒或一个呈现帧请求。
    fn schedule(&mut self, next: Refresh, window: &Window, cx: &mut Context<Self>) {
        match next {
            Refresh::Idle => self.wake = None,
            Refresh::Frame => {
                self.wake = None;
                window.request_animation_frame();
            }
            Refresh::After(delay) if self.wake.is_none() => {
                let timer = cx
                    .background_executor()
                    .timer(delay.max(std::time::Duration::from_millis(1)));
                self.wake = Some(cx.spawn(async move |this, cx| {
                    timer.await;
                    let _ = this.update(cx, |s, cx| {
                        s.wake = None;
                        cx.notify();
                    });
                }));
            }
            Refresh::After(_) => {}
        }
    }
}

impl<P: Appearance> Render for Island<P> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.clip_surface(window);
        let mut root = div()
            .body_style(&self.theme)
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    this.opened = None;
                    cx.notify();
                }
            }));
        if !self.presented || self.row.slots.is_empty() {
            self.wake = None;
            return root;
        }
        let frame = self.services.frame();
        let context = RenderContext {
            theme: &self.theme,
            frame: &frame,
        };
        let mut next = Refresh::Idle;
        let width = self.row.width;
        let mut shell = div()
            .absolute()
            .top(px(PAD))
            .left(px((WIDTH - width) / 2.))
            .w(px(width))
            .h(px(BAR))
            .flex()
            .gap(px(GAP))
            .items_center()
            .justify_center()
            .child(surface::capsule());
        // 设计约定：绘制和测量必须过滤相同的能力，否则无常驻内容的组件会错占槽位。
        for ((view, component), slot) in self
            .components
            .active()
            .filter_map(|view| view.compact().map(|compact| (view, compact)))
            .zip(&self.row.slots)
        {
            next = next.merge(component.refresh(&context));
            let mut slot_view = div()
                .w(px(*slot))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(component.render_compact(&context));
            if let Some(panel) = view.panel() {
                let id = view.descriptor().id;
                slot_view = slot_view.cursor_pointer().on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |view, _, window, cx| {
                        view.opened = (view.opened != Some(id)).then_some(id);
                        if view.opened.is_some() {
                            window.activate_window();
                            window.focus(&view.focus, cx);
                        }
                        cx.notify();
                    }),
                );
                if self.opened == Some(id) {
                    root = root.child(
                        div()
                            .absolute()
                            .left(px((WIDTH - 320.) / 2.))
                            .top(px(PAD + BAR + 6.))
                            .child(panel.render_panel(&context)),
                    );
                }
            }
            shell = shell.child(slot_view);
        }
        self.schedule(
            if window.is_visible() {
                next
            } else {
                Refresh::Idle
            },
            window,
            cx,
        );
        root.child(shell)
    }
}
