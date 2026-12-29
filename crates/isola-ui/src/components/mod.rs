//! 只在这里装配内置展示组件。生命周期由核心管理，所有 GPUI 类型留在视图层。
mod time;
use crate::theme::Theme;
use gpui::{AnyElement, Window};
use isola_core::{
    component::{Component, ComponentRegistry, Refresh},
    services::time::FrameSnapshot,
};

/// 渲染只读输入，不提供事件循环或配置写入入口。
pub(crate) struct RenderContext<'a> {
    /// 多个组件共享同一次采样。
    pub frame: &'a FrameSnapshot,
    /// 已解析的显示样式。
    pub theme: &'a Theme,
}
/// 常驻展示能力。有此能力的组件才参与单行布局。
pub(crate) trait Compact: Component {
    /// 不含胶囊左右留白的内容宽度。
    fn measure(&self, window: &Window, theme: &Theme) -> f32;
    /// 自行构造紧凑内容，不修改外壳和其他组件。
    fn render_compact(&self, cx: &RenderContext<'_>) -> AnyElement;
    /// 声明下一次需要更新的时刻。
    fn refresh(&self, cx: &RenderContext<'_>) -> Refresh;
}
/// 静态注册，重复身份属于开发阶段错误。
pub(crate) fn register_components() -> ComponentRegistry<dyn Compact> {
    let mut registry: ComponentRegistry<dyn Compact> = ComponentRegistry::default();
    registry
        .register(Box::new(time::TimeComponent::default()))
        .expect("unique time component");
    registry
}
