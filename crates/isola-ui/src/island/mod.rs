//! 岛只负责统一排版、外壳、裁剪和刷新，不读取特定组件的配置。
mod surface;
use crate::{
    components::{Compact, RenderContext, register_components},
    layout::{GAP, Row},
    theme::Theme,
};
use gpui::{Task, Window, div, prelude::*, px};
use isola_core::{
    Preferences,
    component::{ComponentContext, ComponentRegistry, Refresh},
    services::AppServices,
};
/// 原生透明窗口宽度，包含阴影余量。
pub const WIDTH: f32 = 260.;
/// 包含底部投影的原生窗口高度。
pub const HEIGHT: f32 = 78.;
/// 窗口原点与胶囊顶部之间的距离。
pub const PAD: f32 = 14.;
/// 与设计稿一致的逻辑高度。
const BAR: f32 = 38.;

/// 原生窗口只接收几何参数。
type Clip = fn(&Window, &[[f32; 5]]) -> bool;
/// 所有组件共用一个窗口和一个定时唤醒。
pub struct Island {
    /// 应用注入的服务。
    services: AppServices,
    /// 最近的配置快照。
    prefs: Preferences,
    /// 注册表拥有展示实例与生命周期。
    components: ComponentRegistry<dyn Compact>,
    /// 布局缓存。
    row: Row,
    /// 共享主题。
    theme: Theme,
    /// 托盘可见性。
    presented: bool,
    /// 取消旧任务后再调度新帧。
    wake: Option<Task<()>>,
    /// 已生效的原生宽度和 DPI。
    region: Option<(f32, f32)>,
    /// 平台回调。
    clip: Clip,
}
impl Island {
    /// 首次渲染前完成注册、激活和测量。
    pub fn new(
        prefs: Preferences,
        services: AppServices,
        clip: Clip,
        window: &Window,
        cx: &Context<Self>,
    ) -> Self {
        let theme = Theme::new(cx, &prefs.appearance.font.family);
        let mut island = Self {
            services,
            prefs,
            theme,
            components: register_components(),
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
                .map(|c| c.measure(window, &self.theme)),
            WIDTH - 32.,
        );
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
        self.wake = None;
        cx.notify();
    }
    /// 仅消费验证通过的配置。
    pub fn apply(&mut self, next: Preferences, window: &Window, cx: &mut Context<Self>) {
        if next == self.prefs {
            return;
        }
        if next.appearance != self.prefs.appearance {
            self.theme = Theme::new(cx, &next.appearance.font.family);
        }
        self.prefs = next;
        self.rebuild(window);
        self.clip_surface(window);
        cx.notify();
    }
    /// Windows 区域只在几何信息改变时提交，禁用时使用空区域。
    fn clip_surface(&mut self, window: &Window) {
        let width = self.row.width;
        let key = (width, window.scale_factor());
        if self.region == Some(key) {
            return;
        }
        let boxes = [[(WIDTH - width) / 2. - 12., 0., width + 24., HEIGHT, 62.]];
        if (self.clip)(window, &boxes[..usize::from(width > 0.)]) {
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

impl Render for Island {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.clip_surface(window);
        let root = div().relative().size_full();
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
        for (component, slot) in self.components.active().zip(&self.row.slots) {
            next = next.merge(component.refresh(&context));
            shell = shell.child(
                div()
                    .w(px(*slot))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(component.render_compact(&context)),
            );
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
