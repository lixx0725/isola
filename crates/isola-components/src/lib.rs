//! 内置组件与配置组合入口。纯业务可在非 Windows 平台独立测试。
#![forbid(unsafe_code)]
pub mod config;
pub mod time;
pub use config::Preferences;
#[cfg(windows)]
use isola_core::component::ComponentRegistry;
#[cfg(windows)]
use isola_ui::components::{Appearance, Compact};
#[cfg(windows)]
impl Appearance for Preferences {
    fn family(&self) -> &str {
        &self.appearance.font.family
    }
}
#[cfg(windows)]
/// 静态注册，重复身份属于开发阶段错误。
pub fn register_components(
    toggle: impl Fn() + 'static,
) -> ComponentRegistry<Preferences, dyn Compact<Preferences>> {
    let mut registry: ComponentRegistry<Preferences, dyn Compact<Preferences>> =
        ComponentRegistry::default();
    registry
        .register(Box::new(time::view::TimeComponent::new(toggle)))
        .expect("unique time component");
    registry
}
