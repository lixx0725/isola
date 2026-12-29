//! Time 拥有常驻读数与导航。页面只借用本次展示所需的状态。
use super::{
    Readout, Tab, Time,
    features::timer::{Action, State, view::TimerView},
};
use isola_core::component::{Component, ComponentContext, ComponentDescriptor, ComponentId};
use isola_ui::components::{Compact, Panel, Preview, View};
use std::{cell::Cell, rc::Rc};
mod compact;
mod panel;
/// 注册时即创建子功能，切换页签只改变选择。
pub(crate) struct TimeComponent {
    /// 共同精度。
    readout: Readout,
    /// 由宿主执行配置事务。
    toggle: Rc<dyn Fn()>,
    /// 可见且启用的页签，保持用户顺序。
    pages: Vec<Tab>,
    /// 页签事件仅修改本地导航。
    selected: Rc<Cell<Tab>>,
    /// 只记录切页时刻，业务状态不随过渡重建。
    transition: Rc<Cell<Option<std::time::Instant>>>,
    /// 倒计时的展示与输入。
    timer: TimerView,
}
impl TimeComponent {
    /// 不在视图中创建计时线程。
    pub(crate) fn new(
        toggle: impl Fn() + 'static,
        state: Rc<Cell<State>>,
        send: impl Fn(Action, bool) + 'static,
    ) -> Self {
        Self {
            readout: Readout::default(),
            toggle: Rc::new(toggle),
            pages: vec![],
            selected: Rc::new(Cell::new(Tab::Clock)),
            transition: Rc::new(Cell::new(None)),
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
        self.update(cx)
    }
    fn update(&mut self, cx: &ComponentContext<'_, P>) {
        let prefs = cx.preferences.as_ref();
        self.readout.milliseconds = prefs.milliseconds;
        self.timer
            .configure(&prefs.timer, cx.services.time().frozen);
        self.pages = prefs.pages().collect();
        if !self.pages.contains(&self.selected.get())
            && !(self.selected.get() == Tab::Timer && self.timer.visible())
        {
            self.selected
                .set(self.pages.first().copied().unwrap_or(Tab::Clock));
        }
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
    }
    fn key(&self, event: &gpui::KeyDownEvent, frozen: bool) -> bool {
        self.selected.get() == Tab::Timer && self.timer.key(event, frozen)
    }
}
