//! Time 拥有常驻读数与导航。页面只借用本次展示所需的状态。
//! 设计约定：页签顺序只用于导航，不能用作展示身份。倒计时页和附属项共用同一个业务快照。
use super::{
    Readout, Tab, Time,
    features::timer::{Action, State, view::TimerView},
};
use isola_core::component::{Component, ComponentContext, ComponentDescriptor, ComponentId};
use isola_ui::components::{Compact, Focus, Panel, Preview, View};
use std::{cell::Cell, rc::Rc};
mod compact;
mod panel;
/// 注册时即创建子功能，切换页签只改变选择。
pub(crate) struct TimeComponent {
    /// 共同精度。
    readout: Readout,
    /// 毫秒尾数和开关共用进度，业务时钟冻结时也可以完成过渡。
    precision: isola_ui::Tween,
    /// 由宿主执行配置事务。
    toggle: Rc<dyn Fn()>,
    /// 可见且启用的页签，保持用户顺序。
    pages: Vec<Tab>,
    /// 页签事件仅修改本地导航。
    selected: Rc<Cell<Tab>>,
    /// 记录可反向的导航位置，业务状态不随过渡重建。
    transition: Rc<std::cell::RefCell<isola_ui::Tween>>,
    /// 倒计时的展示与输入。
    timer: TimerView,
}
impl TimeComponent {
    /// 关闭动画时直接取目标，无需在渲染回调里修改配置。
    fn precision_at(&self, cx: &isola_ui::components::RenderContext<'_>) -> (f32, bool) {
        if cx.animate {
            self.precision.sample(cx.frame.ui_now)
        } else {
            (f32::from(self.readout.milliseconds), false)
        }
    }
    /// 不在视图中创建计时线程。
    pub(crate) fn new(
        toggle: impl Fn() + 'static,
        state: Rc<Cell<State>>,
        send: impl Fn(Action, bool) + 'static,
    ) -> Self {
        Self {
            readout: Readout::default(),
            precision: isola_ui::Tween::new(0.),
            toggle: Rc::new(toggle),
            pages: vec![],
            selected: Rc::new(Cell::new(Tab::Clock)),
            transition: Rc::new(std::cell::RefCell::new(isola_ui::Tween::new(0.))),
            timer: TimerView::new(state, send),
        }
    }
}
impl<P: AsRef<Time>> Component<P> for TimeComponent {
    fn descriptor(&self) -> ComponentDescriptor<P> {
        ComponentDescriptor {
            id: ComponentId("time"),
            name: "时间",
            enabled: |p| p.as_ref().enabled,
        }
    }
    fn activate(&mut self, cx: &ComponentContext<'_, P>) {
        self.precision = isola_ui::Tween::new(f32::from(cx.preferences.as_ref().milliseconds));
        self.update(cx)
    }
    fn update(&mut self, cx: &ComponentContext<'_, P>) {
        let prefs = cx.preferences.as_ref();
        self.precision.target(
            f32::from(prefs.milliseconds),
            isola_ui::motion::RESIZE_MS,
            std::time::Instant::now(),
        );
        self.readout.milliseconds = prefs.milliseconds;
        self.timer
            .configure(&prefs.timer, cx.services.time().frozen);
        let pages: Vec<_> = prefs.pages().collect();
        if pages != self.pages {
            self.pages = pages;
            self.reset_indicator();
        }
        // 保留当前页身份供外壳检查。下一次打开时 select 会根据入口重新定位。
    }
    fn deactivate(&mut self) {
        self.pages.clear();
        self.timer.reset();
        self.readout = Readout::default();
    }
}
impl<P: AsRef<Time>> View<P> for TimeComponent {
    fn compact(&self) -> Option<&dyn Compact> {
        Some(self)
    }
    fn panel(&self) -> Option<&dyn Panel> {
        Some(self)
    }
    fn accessory(&self, index: usize) -> Option<(&'static str, &dyn Compact)> {
        (index == 0 && self.timer.visible()).then_some(("timer", &self.timer))
    }
    fn focus(&self, source: Option<&str>) -> Option<&dyn Focus> {
        match source {
            None => Some(self),
            Some("timer") if self.timer.visible() => Some(&self.timer),
            _ => None,
        }
    }
    fn outline(
        &self,
        source: Option<&str>,
        cx: &isola_ui::components::RenderContext<'_>,
    ) -> isola_core::presentation::Outline {
        if source == Some("timer") {
            self.timer.outline(cx)
        } else {
            isola_core::presentation::Outline::Inherit
        }
    }
    fn keep_panel(&self) -> bool {
        super::page_available(self.selected.get(), &self.pages, self.timer.visible())
    }
    fn preview(&self, source: Option<&str>) -> Option<&dyn Preview> {
        (source == Some("timer") && self.timer.visible()).then_some(&self.timer as &dyn Preview)
    }
    fn has_panel(&self, source: Option<&'static str>) -> bool {
        if source == Some("timer") {
            self.timer.visible()
        } else {
            !self.pages.is_empty()
        }
    }
    fn select(&self, source: Option<&'static str>) {
        self.selected.set(
            if source == Some("timer") || !self.pages.contains(&Tab::Clock) {
                Tab::Timer
            } else {
                Tab::Clock
            },
        );
        self.reset_indicator();
    }
    fn key(&self, event: isola_core::input::Edit, frozen: bool) -> bool {
        // 编辑器先消费方向键与 Tab，未编辑时方向键才交给页签。
        if self.selected.get() == Tab::Timer && self.timer.key(event, frozen) {
            return true;
        }
        let Some(i) = self.pages.iter().position(|t| *t == self.selected.get()) else {
            return false;
        };
        let Some(target) = isola_ui::input::navigate(event, i, self.pages.len()) else {
            return false;
        };
        self.selected.set(self.pages[target]);
        self.transition.borrow_mut().target(
            target as f32,
            isola_ui::motion::TAB_MS,
            std::time::Instant::now(),
        );
        true
    }
}
