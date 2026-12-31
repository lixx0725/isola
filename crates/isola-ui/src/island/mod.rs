//! 岛只负责统一排版、外壳、裁剪和刷新，不读取特定组件的配置。
mod input;
mod outline;
mod render;
mod surface;
use crate::{
    layout::Row,
    theme::Theme,
    view::{Appearance, View},
};
use crate::{motion::Tween, view::Compact};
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
pub const WIDTH: f32 = 448.;
/// 包含底部投影的原生窗口高度。
pub const HEIGHT: f32 = 394.;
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
    /// 仅保存可见外圈的过渡状态。
    ring: crate::arbitration::Ring,
    /// 取消旧任务后再调度新帧。
    wake: Option<(Instant, Task<()>)>,
    /// 已生效的裁剪键，含宽度、缩放、分离层类型和主体高度。
    region: Option<(f32, f32, u8, f32, [f32; 5])>,
    /// 面板以稳定组件身份关联，重排后不能误开相邻组件。
    opened: Option<PanelSession>,
    /// 只配对同一入口的点击，时间和距离由 GPUI 判定。
    last_press: Option<Target>,
    /// 释放句柄即取消尚未确认的首击。
    pending: Option<Task<()>>,
    /// 主体目标高度（逻辑像素），绘制与裁剪一起使用。
    height: f32,
    /// 双击后仅保留这一项。
    solo: FocusState,
    /// 强提醒暂时覆盖主体，原聚焦意图仍由 FocusState 校验。
    takeover: Option<Target>,
    /// 临时摘要。
    preview: Option<Target>,
    /// 取消时同时取消待执行的回调。
    hover: Option<(Target, Task<()>)>,
    /// 退出过渡期间保留原内容。
    popup: Option<Popup>,
    /// 弹出层透明度。
    fade: Tween,
    /// 收窄期间沿用原裁剪宽度，只在动画结束时缩小区域。
    clip_width: f32,
    /// 主岛宽度缓动。
    extent: Tween,
    /// 非零时播放一次整岛偏移。
    shake: Option<(Option<Instant>, u8, u64)>,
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
        // 跨 DPI 后按真实字体与缩放重测，窗口变更不启动业务计时。
        cx.observe_window_bounds(window, |view, w, cx| {
            view.relayout(w);
            view.clip_surface(w);
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |view, window, cx| {
            if !window.is_window_active() {
                view.pending = None;
                view.last_press = None;
                view.hover = None;
                view.preview = None;
                view.opened = None;
                cx.notify();
            }
        })
        .detach();
        let mut island = Self {
            opened: None,
            last_press: None,
            pending: None,
            height: BAR,
            solo: FocusState::default(),
            takeover: None,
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
            ring: Default::default(),
            wake: None,
            region: None,
            clip,
        };
        island.rebuild(window);
        island.clip_surface(window);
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
        let takeover = self
            .items()
            .find(|(id, v, _)| v.takeover(id.source))
            .map(|(id, _, _)| id);
        if takeover != self.takeover {
            self.pending = None;
            self.last_press = None;
            self.preview = None;
            self.hover = None;
            self.takeover = takeover;
        }
        solo.resume(|id| {
            self.prefs.focus_enabled()
                && self
                    .items()
                    .any(|(key, v, _)| key == id && v.focus(id.source).is_some())
        });
        if takeover.is_some() {
            solo.suspend();
        }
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
        if self.last_press.is_some_and(|id| !self.visible(id)) {
            self.pending = None;
            self.last_press = None;
        }
        // 暂停与继续只切换按钮。仍在悬停时保留摘要，已开始的离开计时照常运行。
        if !self.prefs.preview_options().enabled
            || self.preview.is_some_and(|id| {
                !self.visible(id) || self.owner(id).and_then(|v| v.preview(id.source)).is_none()
            })
        {
            self.hover = None;
            self.preview = None;
        }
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
        self.takeover.or(self.solo.active()).is_none_or(|s| s == id)
    }
    /// 只在业务快照变化时重建布局，面板与任务不随读秒重新注册。
    pub fn content_changed(
        &mut self,
        strength: u8,
        duration: u64,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.rebuild(window);
        if self.presented && self.animate && strength > 0 {
            // 设计约定：从首个真正绘制的帧开始计时，后台消息排队不能吞掉整段震动。
            self.shake = Some((None, strength, duration));
            // 设计约定：事件回调没有当前绘制实体，首帧由 notify 唤醒，后续帧只在 render 调度。
        }
        cx.notify();
    }
    /// 同一来源的推进只刷新当前帧，跨来源则先释放旧入口。
    pub fn set_services(&mut self, services: AppServices, window: &Window, cx: &mut Context<Self>) {
        let switched = self.services.time().frozen != services.time().frozen;
        self.services = services;
        if switched {
            self.pending = None;
            self.last_press = None;
            self.solo.clear();
            self.popup = None;
            self.hover = None;
            self.preview = None;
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
            self.ring = Default::default();
            self.pending = None;
            self.last_press = None;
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
        self.last_press = None;
        self.hover = None;
        self.preview = None;
        self.animate = next.animations();
        self.prefs = next;
        self.rebuild(window);
        self.clip_surface(window);
        cx.notify();
    }
    /// 首次显示和恢复前强制确认原生裁剪，普通渲染走缓存。
    pub fn prepare_show(&mut self, window: &Window) -> bool {
        self.region = None;
        self.clip_width = self.row.width;
        self.clip_surface(window);
        self.region.is_some()
    }
    /// 区域缓存与真实窗口一致时才跳过系统调用。
    fn clip_surface(&mut self, window: &Window) {
        let width = if self.row.slots.is_empty() {
            0.
        } else {
            self.clip_width.max(self.row.width)
        };
        let kind = self
            .popup
            .map_or(0, |p| if matches!(p, Popup::Preview(_)) { 1 } else { 2 });
        let key = (
            width,
            window.scale_factor(),
            kind,
            self.height,
            self.popup.map_or([0.; 5], |p| self.popup_bounds(p)),
        );
        if self.region == Some(key) {
            return;
        }
        let body = crate::layout::body_region(WIDTH, PAD, width, self.height);
        let below = self.popup.map_or([0.; 5], |p| {
            let [x, y, w, h, d] = self.popup_bounds(p);
            [x - 6., y - 6., w + 12., h + 12., d + 12.]
        });
        let boxes = [body, below];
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
            Refresh::After(delay) => {
                // 外圈停止或页签切换后，旧的晚唤醒不能吞掉新的早唤醒。
                let deadline = Instant::now() + delay;
                if self.wake.as_ref().is_some_and(|(due, _)| *due <= deadline) {
                    return;
                }

                let timer = cx
                    .background_executor()
                    .timer(delay.max(std::time::Duration::from_millis(1)));
                self.wake = Some((
                    deadline,
                    cx.spawn(async move |this, cx| {
                        timer.await;
                        let _ = this.update(cx, |s, cx| {
                            s.wake = None;
                            cx.notify();
                        });
                    }),
                ));
            }
        }
    }
}

impl<P: Appearance> Island<P> {
    /// 绘制、命中和裁剪使用相同的逻辑像素边界，进出只改变透明度。
    fn popup_bounds(&self, popup: Popup) -> [f32; 5] {
        let (width, height, diameter) = match popup {
            Popup::Preview(id) => {
                let (w, h) = self
                    .owner(id)
                    .and_then(|v| v.preview(id.source))
                    .map_or((180., 44.), |p| p.preferred_size());
                let h = h.clamp(38., 96.);
                (w.clamp(124., WIDTH - 32.), h, h.min(48.))
            }
            Popup::Panel(session) => {
                let (w, h) = self
                    .owner(session.origin)
                    .and_then(|v| v.panel())
                    .map_or((320., 202.), |p| p.panel_size());
                (
                    w.clamp(180., WIDTH - 32.),
                    h.clamp(100., HEIGHT - PAD - self.height - 18.),
                    50.,
                )
            }
        };
        [
            (WIDTH - width) / 2.,
            PAD + self.height + 6.,
            width,
            height,
            diameter,
        ]
    }
}
