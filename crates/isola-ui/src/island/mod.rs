//! 岛只负责统一排版、外壳、裁剪和刷新，不读取特定组件的配置。
mod input;
mod render;
mod surface;
use crate::{components::Compact, motion::Tween};
use crate::{
    components::{Appearance, View},
    layout::Row,
    theme::Theme,
};
use gpui::{Task, Window, prelude::*};
use isola_core::presentation::{FocusState, ItemId as Target, PanelSession};
use isola_core::{
    component::{ComponentContext, ComponentRegistry, Refresh},
    services::AppServices,
};
use std::time::Instant;
/// 覆盖层保存内容来源直至淡出完成。面板与预览的有效条件不同。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Popup {
    /// 预览随具体项目退出。
    Preview(Target),
    /// 面板由组件及其当前页决定是否续存。
    Panel(PanelSession),
}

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
    /// 已生效的裁剪键，含宽度、缩放、分离层类型和主体高度。
    region: Option<(f32, f32, u8, f32)>,
    /// 面板以稳定组件身份关联，重排后不能误开相邻组件。
    opened: Option<PanelSession>,
    /// 待确认单击。丢弃任务即可撤销尚未执行的打开操作。
    pending: Option<(Target, Task<()>)>,
    /// 通过宿主查询平台当前双击阈值，避免在 UI 内直接调用 Win32。
    double_click: fn() -> std::time::Duration,
    /// 主体目标高度（逻辑像素），绘制与裁剪一起使用。
    height: f32,
    /// 双击后仅保留这一项。
    solo: FocusState,
    /// 临时摘要。
    preview: Option<Target>,
    /// 取消时同时取消待执行的回调。
    hover: Option<Task<()>>,
    /// 退出过渡期间保留原内容。
    popup: Option<Popup>,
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
        double_click: fn() -> std::time::Duration,
        clip: Clip,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let theme = Theme::new(cx, prefs.family());
        cx.observe_window_activation(window, |view, window, cx| {
            if !window.is_window_active() {
                view.pending = None;
                if view.opened.take().is_some() {
                    cx.notify();
                }
            }
        })
        .detach();
        let mut island = Self {
            opened: None,
            pending: None,
            double_click,
            height: BAR,
            solo: FocusState::default(),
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
    /// 配置、来源或业务快照变化时统一测量，不在逐帧绘制中查询字体。
    fn rebuild(&mut self, window: &Window) {
        self.components.reconcile(&ComponentContext {
            preferences: &self.prefs,
            services: &self.services,
        });
        self.relayout(window);
    }
    /// 聚焦切换只改变空间分配，不触发组件配置更新。
    fn relayout(&mut self, window: &Window) {
        let mut solo = std::mem::take(&mut self.solo);
        solo.validate(|id| {
            self.prefs.focus_enabled()
                && self
                    .items()
                    .any(|(key, v, _)| key == id && v.focus(id.source).is_some())
        });
        self.solo = solo;
        self.height = self
            .solo
            .active()
            .and_then(|id| self.owner(id).and_then(|v| v.focus(id.source)))
            .map_or(BAR, |f| {
                f.focus_height().clamp(BAR, HEIGHT - PAD - 202. - 6. - 12.)
            });
        self.row = Row::measure(
            self.items()
                .filter(|(id, ..)| self.in_row(*id))
                .map(|(id, view, compact)| {
                    self.solo
                        .active()
                        .filter(|v| *v == id)
                        .and_then(|_| view.focus(id.source))
                        .map_or_else(
                            || compact.measure(window, &self.theme),
                            |f| f.focus_width(window, &self.theme),
                        )
                }),
            WIDTH - 32.,
        );
        // 设计约定：倒计时到期可以撤走临时读数，用户主动打开的有效页仍需保留。
        if self
            .opened
            .is_some_and(|session| !self.owner(session.origin).is_some_and(|v| v.keep_panel()))
        {
            self.opened = None;
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|(id, _)| !self.visible(*id))
        {
            self.pending = None;
        }
        self.hover = None;
        self.preview = None;
        self.wake = None;
    }
    /// 面板按组件查找，不能从已裁剪的可见行反查。
    fn owner(&self, id: Target) -> Option<&dyn View<P>> {
        self.components
            .active()
            .find(|v| v.descriptor().id == id.owner)
    }
    /// 延时输入只允许命中当前布局中仍可见的原目标。
    fn visible(&self, target: Target) -> bool {
        self.presented
            && self
                .items()
                .filter(|(id, ..)| self.in_row(*id))
                .take(self.row.slots.len())
                .any(|(id, ..)| id == target)
    }
    /// 主内容和临时项按相同顺序参与布局与绘制，无需每帧分配列表。
    fn items(&self) -> impl Iterator<Item = (Target, &dyn View<P>, &dyn Compact)> {
        self.components.active().flat_map(|view| {
            let id = view.descriptor().id;
            view.compact()
                .map(|c| {
                    (
                        Target {
                            owner: id,
                            source: None,
                        },
                        view,
                        c,
                    )
                })
                .into_iter()
                .chain((0..).map_while(move |index| {
                    view.accessory(index).map(|(name, c)| {
                        (
                            Target {
                                owner: id,
                                source: Some(name),
                            },
                            view,
                            c,
                        )
                    })
                }))
        })
    }
    /// 聚焦仅筛选布局，不停用其他组件。
    fn in_row(&self, id: Target) -> bool {
        self.solo.active().is_none_or(|s| s == id)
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
            self.pending = None;
            self.solo.clear();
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
            self.pending = None;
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
        self.pending = None;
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
            Some(Popup::Preview(_)) => 1,
            Some(_) => 2,
        };
        let key = (width, window.scale_factor(), kind, self.height);
        if self.region == Some(key) {
            return;
        }
        // 设计约定：扩展窗口不扩大收起状态的命中区域。
        let boxes = [
            [
                (WIDTH - width) / 2. - 12.,
                0.,
                width + 24.,
                PAD + self.height + 6.,
                58.,
            ],
            if kind == 1 {
                [(WIDTH - 252.) / 2., PAD + self.height + 6., 252., 50., 44.]
            } else {
                [(WIDTH - 320.) / 2., PAD + self.height + 6., 320., 202., 44.]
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
