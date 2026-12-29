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
) -> ComponentRegistry<P, dyn View<P>> {
    let mut registry: ComponentRegistry<P, dyn View<P>> = ComponentRegistry::default();
    registry
        .register(Box::new(time::view::TimeComponent::new(toggle)))
        .expect("unique time component");
    registry
}
