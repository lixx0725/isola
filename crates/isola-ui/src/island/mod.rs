//! 岛只负责统一排版、外壳、裁剪和刷新，不读取特定组件的配置。
mod input;
mod render;
mod surface;
use crate::{components::Compact, motion::Tween};
use std::time::Instant;
/// 组件身份与可选附属身份一起形成稳定的点击目标。
type Target = (isola_core::component::ComponentId, Option<&'static str>);
use crate::{
    components::{Appearance, View},
    layout::Row,
    theme::Theme,
};
use gpui::{Task, Window, prelude::*};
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
    region: Option<(f32, f32, u8)>,
    /// 面板以稳定组件身份关联，重排后不能误开相邻组件。
    opened: Option<Target>,
    /// 上一次按下的内容，用于判别双击。
    last: Option<Target>,
    /// 双击后仅保留这一项。
    solo: Option<Target>,
    /// 临时摘要。
    preview: Option<Target>,
    /// 取消时同时取消待执行的回调。
    hover: Option<Task<()>>,
    /// 退出过渡期间保留原内容。
    popup: Option<(Target, bool)>,
    /// 弹出层透明度。
    fade: Tween,
    /// 收窄期间沿用原裁剪宽度，只在动画结束时缩小区域。
    clip_width: f32,
    /// 主岛宽度缓动。
    extent: Tween,
    /// 非零时播放一次整岛偏移。
    shake: Option<(Instant, u8)>,
    /// 仅在设置变更时读取平台动效偏好。
    animate: bool,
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
            last: None,
            solo: None,
            preview: None,
            hover: None,
            popup: None,
            fade: Tween::new(0.),
            extent: Tween::new(0.),
            clip_width: 0.,
            shake: None,
            animate: prefs.animations(),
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
        island.extent = Tween::new(island.row.width);
        island
    }
    /// 尺寸变化时统一测量，不在逐帧绘制中查询字体。
    fn rebuild(&mut self, window: &Window) {
        self.components.reconcile(&ComponentContext {
            preferences: &self.prefs,
            services: &self.services,
        });
        if !self.prefs.focus_enabled() || !self.items().any(|(id, ..)| Some(id) == self.solo) {
            self.solo = None;
        }
        self.row = Row::measure(
            self.items()
                .filter(|(id, ..)| self.in_row(*id))
                .map(|(_, _, compact)| compact.measure(window, &self.theme)),
            WIDTH - 32.,
        );
        let valid = |id| {
            self.items()
                .filter(|(id, ..)| self.in_row(*id))
                .take(self.row.slots.len())
                .any(|(key, v, _)| key == id && v.has_panel(id.1))
        };
        if self.opened.is_some_and(|id| !valid(id)) {
            self.opened = None;
        }
        self.hover = None;
        self.preview = None;
        self.wake = None;
    }
    /// 主内容和临时项按相同顺序参与布局与绘制，无需每帧分配列表。
    fn items(&self) -> impl Iterator<Item = (Target, &dyn View<P>, &dyn Compact)> {
        self.components.active().flat_map(|view| {
            let id = view.descriptor().id;
            view.compact()
                .map(|c| ((id, None), view, c))
                .into_iter()
                .chain((0..).map_while(move |index| {
                    view.accessory(index)
                        .map(|(name, c)| ((id, Some(name)), view, c))
                }))
        })
    }
    /// 聚焦仅筛选布局，不停用其他组件。
    fn in_row(&self, id: Target) -> bool {
        self.solo.is_none_or(|s| s == id)
    }
    /// 只在业务快照变化时重建布局，面板与任务不随读秒重新注册。
    pub fn content_changed(&mut self, strength: u8, window: &Window, cx: &mut Context<Self>) {
        self.rebuild(window);
        if self.presented && self.animate && strength > 0 {
            self.shake = Some((Instant::now(), strength));
        }
        cx.notify();
    }
    /// 同一来源的推进只刷新当前帧，跨来源则先释放旧入口。
    pub fn set_services(&mut self, services: AppServices, window: &Window, cx: &mut Context<Self>) {
        let switched = self.services.time().frozen != services.time().frozen;
        self.services = services;
        if switched {
            self.popup = None;
            self.opened = None;
            self.rebuild(window);
            cx.notify();
            return;
        }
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
            self.hover = None;
            self.preview = None;
            self.popup = None;
            self.shake = None;
            self.fade = Tween::new(0.);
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
        self.animate = next.animations();
        self.prefs = next;
        self.rebuild(window);
        self.clip_surface(window);
        cx.notify();
    }
    /// Windows 区域只在几何信息改变时提交，禁用时使用空区域。
    fn clip_surface(&mut self, window: &Window) {
        let width = if self.row.slots.is_empty() {
            0.
        } else {
            self.clip_width.max(self.row.width)
        };
        let kind = match self.popup {
            None => 0,
            Some((_, true)) => 1,
            Some(_) => 2,
        };
        let key = (width, window.scale_factor(), kind);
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
            if kind == 1 {
                [(WIDTH - 252.) / 2., PAD + BAR + 6., 252., 50., 44.]
            } else {
                [(WIDTH - 320.) / 2., PAD + BAR + 6., 320., 202., 44.]
            },
        ];
        if (self.clip)(
            window,
            &boxes[..if width == 0. {
                0
            } else if kind != 0 {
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
