//! 内置组件与配置组合入口。纯业务可在非 Windows 平台独立测试。
#![forbid(unsafe_code)]

pub mod calendar;
pub mod time;
pub mod weather;

#[cfg(windows)]
use isola_core::component::ComponentRegistry;
#[cfg(windows)]
use isola_ui::view::View;
#[cfg(windows)]
/// 静态注册，重复身份属于开发阶段错误。
#[expect(
    clippy::too_many_arguments,
    reason = "组合根显式绑定已有任务和天气通道，避免各页访问宿主"
)]
pub fn register_components<
    P: AsRef<time::Time> + AsRef<calendar::CalendarConfig> + AsRef<weather::WeatherSettings> + 'static,
>(
    weather: weather::Weather,
    alarms: std::rc::Rc<std::cell::RefCell<time::features::alarm::Snapshot>>,
    alarm_send: impl Fn(time::features::alarm::Action) + 'static,
    watch: std::rc::Rc<std::cell::RefCell<time::features::stopwatch::Watch>>,
    watch_send: impl Fn(time::features::stopwatch::Action) + 'static,
    toggle: impl Fn() + 'static,
    state: std::rc::Rc<std::cell::Cell<time::features::timer::State>>,
    send: impl Fn(time::features::timer::Action, bool) + 'static,
) -> ComponentRegistry<P, dyn View<P>> {
    let mut registry: ComponentRegistry<P, dyn View<P>> = ComponentRegistry::default();
    registry
        .register(Box::new(weather))
        .expect("unique weather");
    registry
        .register(Box::new(time::view::TimeComponent::new(
            time::features::alarm::view::Alarms::new(alarms, alarm_send),
            time::features::stopwatch::view::Stopwatch {
                state: watch,
                buttons: std::cell::RefCell::new(isola_ui::Tween::new(0.)),
                expansion: std::cell::RefCell::new(isola_ui::Tween::new(0.)),
                previous: Default::default(),
                scroll: Default::default(),
                send: std::rc::Rc::new(watch_send),
            },
            toggle,
            state,
            send,
        )))
        .expect("unique time component");
    registry
        .register(Box::new(calendar::view::Calendar::default()))
        .expect("unique calendar");
    registry
}
