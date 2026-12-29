//! 岛和组件共享的展示契约。生命周期由核心管理，所有 GPUI 类型留在视图层。
/// 岛仅读取影响外壳的配置，不依赖任何具体组件。
pub trait Appearance: PartialEq + 'static {
    /// 已配置的字体族名。
    fn family(&self) -> &str;
}
use crate::theme::Theme;
use gpui::{AnyElement, Window};
use isola_core::{
    component::{Component, Refresh},
    services::time::FrameSnapshot,
};

/// 渲染只读输入，不提供事件循环或配置写入入口。
pub struct RenderContext<'a> {
    /// 多个组件共享同一次采样。
    pub frame: &'a FrameSnapshot,
    /// 已解析的显示样式。
    pub theme: &'a Theme,
}
/// 常驻展示能力。有此能力的组件才参与单行布局。
pub trait Compact<P>: Component<P> {
    /// 同一实例按需公开面板能力。未提供时不会拦截点击。
    fn panel(&self) -> Option<&dyn Panel> {
        None
    }
    /// 不含胶囊左右留白的内容宽度。
    fn measure(&self, window: &Window, theme: &Theme) -> f32;
    /// 自行构造紧凑内容，不修改外壳和其他组件。
    fn render_compact(&self, cx: &RenderContext<'_>) -> AnyElement;
    /// 声明下一次需要更新的时刻。
    fn refresh(&self, cx: &RenderContext<'_>) -> Refresh;
}

/// 详情面板复用同一帧与主题，外壳处理打开、失焦和关闭。
pub trait Panel {
    /// 当前标准内容尺寸为 320 × 202 逻辑像素。
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement;
}
/// 只在组件主动提供预览时由宿主接入，时间不使用悬停摘要。
pub trait Preview {
    /// 不得发起网络请求或改变任务状态。
    fn render_preview(&self, cx: &RenderContext<'_>) -> AnyElement;
}
