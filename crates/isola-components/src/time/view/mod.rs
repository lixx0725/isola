//! Time 拥有常驻读数与导航。页面只借用本次展示所需的状态。
//! 设计约定：页签顺序只用于导航，不能用作展示身份。倒计时页和附属项共用同一个业务快照。
use super::features::{alarm::view::Alarms, stopwatch::view::Stopwatch};
use super::{
    Readout, Tab, Time,
    features::timer::{Action, State, view::TimerView},
};
use isola_core::component::{Component, ComponentContext, ComponentDescriptor, ComponentId};
use isola_ui::view::{Compact, Focus, Panel, Preview, View};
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
    /// 页签内容独立计时，跨三页和相邻页的位移保持一致。
    entrance: Rc<Cell<Option<(std::time::Instant, f32)>>>,
    /// 记录可反向的导航位置，业务状态不随过渡重建。
    transition: Rc<std::cell::RefCell<isola_ui::Tween>>,
    /// 倒计时的展示与输入。
    timer: TimerView,
    /// 独立的闹钟编辑器和提醒。
    alarms: Alarms,
    /// 内存秒表。
    watch: Stopwatch,
    /// 模拟时隐藏真实提醒入口。
    show_alarm: bool,
}
impl TimeComponent {
    /// 关闭动画时直接取目标，无需在渲染回调里修改配置。
    fn precision_at(&self, cx: &isola_ui::view::RenderContext<'_>) -> (f32, bool) {
        if cx.animate {
            self.precision.sample(cx.frame.ui_now)
        } else {
            (f32::from(self.readout.milliseconds), false)
        }
    }
    /// 不在视图中创建计时线程。
    pub(crate) fn new(
        alarms: Alarms,
        watch: Stopwatch,
        toggle: impl Fn() + 'static,
        state: Rc<Cell<State>>,
        send: impl Fn(Action, bool) + 'static,
    ) -> Self {
        Self {
            alarms,
            watch,
            show_alarm: false,
            readout: Readout::default(),
            precision: isola_ui::Tween::new(0.),
            toggle: Rc::new(toggle),
            pages: vec![],
            selected: Rc::new(Cell::new(Tab::Clock)),
            entrance: Default::default(),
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
        self.watch.reconcile();
        self.alarms.reconcile();
        self.show_alarm = prefs.alarm.enabled && !cx.services.time().frozen;
        if !self.show_alarm {
            self.alarms.reset();
        }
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
        self.alarms.reset();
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
        // 连续枚举可见附属项，避免前一项隐藏后截断后续来源。
        [
            (
                self.show_alarm && self.alarms.visible(),
                "alarm",
                &self.alarms as &dyn Compact,
            ),
            (self.timer.visible(), "timer", &self.timer as &dyn Compact),
            (
                self.watch.visible(),
                "stopwatch",
                &self.watch as &dyn Compact,
            ),
        ]
        .into_iter()
        .filter(|v| v.0)
        .nth(index)
        .map(|(_, k, v)| (k, v))
    }
    fn release_takeover(&self) {
        self.alarms.collapse();
    }
    fn takeover(&self, source: Option<&str>) -> bool {
        source == Some("alarm") && self.show_alarm && self.alarms.ringing()
    }
    fn focus(&self, source: Option<&str>) -> Option<&dyn Focus> {
        match source {
            None => Some(self),
            Some("stopwatch") if self.watch.visible() => Some(&self.watch),
            Some("timer") if self.timer.visible() => Some(&self.timer),
            _ => None,
        }
    }
    fn outline(
        &self,
        source: Option<&str>,
        cx: &isola_ui::view::RenderContext<'_>,
    ) -> isola_core::presentation::Outline {
        if source == Some("timer") {
            self.timer.outline(cx)
        } else {
            isola_core::presentation::Outline::Inherit
        }
    }
    fn keep_panel(&self) -> bool {
        (self.selected.get() == Tab::Stopwatch && self.watch.visible())
            || (self.selected.get() == Tab::Alarm && self.show_alarm && self.alarms.visible())
            || super::page_available(self.selected.get(), &self.pages, self.timer.visible())
    }
    fn preview(&self, source: Option<&str>) -> Option<&dyn Preview> {
        match source {
            Some("timer") if self.timer.visible() => Some(&self.timer),
            Some("alarm") if self.show_alarm && self.alarms.visible() => Some(&self.alarms),
            Some("stopwatch") if self.watch.visible() => Some(&self.watch),
            _ => None,
        }
    }
    fn has_panel(&self, source: Option<&'static str>) -> bool {
        if source.is_some() {
            <Self as View<P>>::preview(self, source).is_some()
        } else {
            !self.pages.is_empty()
        }
    }
    fn select(&self, source: Option<&'static str>) {
        self.selected.set(match source {
            Some("timer") => Tab::Timer,
            Some("stopwatch") => Tab::Stopwatch,
            Some("alarm") => Tab::Alarm,
            _ if self.pages.contains(&Tab::Clock) => Tab::Clock,
            _ => self.pages.first().copied().unwrap_or(Tab::Clock),
        });
        self.reset_indicator();
    }
    fn text_field(&self) -> Option<isola_ui::controls::TextField> {
        if self.selected.get() == Tab::Alarm && self.alarms.editing() {
            self.alarms.field()
        } else {
            None
        }
    }
    fn key(&self, event: isola_core::input::Edit, frozen: bool) -> bool {
        // 编辑器先消费方向键与 Tab，未编辑时方向键才交给页签。
        if self.selected.get() == Tab::Alarm && !frozen && self.alarms.key(event) {
            return true;
        }
        if self.selected.get() == Tab::Timer && self.timer.key(event, frozen) {
            return true;
        }
        let Some(i) = self.pages.iter().position(|t| *t == self.selected.get()) else {
            return false;
        };
        let Some(target) = isola_ui::input::navigate(event, i, self.pages.len()) else {
            return false;
        };
        if i != target {
            self.entrance.set(Some((
                std::time::Instant::now(),
                if target > i { 1. } else { -1. },
            )));
        }
        self.selected.set(self.pages[target]);
        self.transition.borrow_mut().target(
            target as f32,
            isola_ui::motion::TAB_MS,
            std::time::Instant::now(),
        );
        true
    }
}
