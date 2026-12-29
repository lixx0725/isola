//! 内置组件与配置组合入口。纯业务可在非 Windows 平台独立测试。
#![forbid(unsafe_code)]

pub mod time;

#[cfg(windows)]
use isola_core::component::ComponentRegistry;
#[cfg(windows)]
use isola_ui::components::View;
#[cfg(windows)]
/// 静态注册，重复身份属于开发阶段错误。
pub fn register_components<P: AsRef<time::Time> + 'static>(
    toggle: impl Fn() + 'static,
    state: std::rc::Rc<std::cell::Cell<time::features::timer::State>>,
    send: impl Fn(time::features::timer::Action, bool) + 'static,
) -> ComponentRegistry<P, dyn View<P>> {
    let mut registry: ComponentRegistry<P, dyn View<P>> = ComponentRegistry::default();
    registry
        .register(Box::new(time::view::TimeComponent::new(
            toggle, state, send,
        )))
        .expect("unique time component");
    registry
}
