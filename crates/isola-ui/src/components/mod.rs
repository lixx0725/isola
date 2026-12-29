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
impl RenderContext<'_> {
    /// 只借用本帧已有时刻，避免多个组件在跨秒时读到不同结果。
    pub fn now(&self) -> &jiff::ZonedDateTime {
        &self.frame.business.now
    }
    /// 使用业务时区。
    pub fn time(&self) -> jiff::civil::Time {
        self.now().time()
    }
    /// 与 time 使用相同的日期边界。
    pub fn date(&self) -> jiff::civil::Date {
        self.now().date()
    }
    /// 手动推进的业务时钟无需定时重绘。
    pub fn ticking(&self) -> bool {
        !self.frame.business.frozen
    }
}
/// 一个实例仅注册一次，借用能力本身就是可用性声明。
pub trait View<P>: Component<P> {
    /// 没有常驻视图时不占据主岛宽度。
    fn compact(&self) -> Option<&dyn Compact> {
        None
    }
    /// 没有摘要时无需启动预览定时器。
    fn preview(&self) -> Option<&dyn Preview> {
        None
    }
    /// 同一实例按需公开面板能力。未提供时不会拦截点击。
    fn panel(&self) -> Option<&dyn Panel> {
        None
    }
}
/// 仅常驻展示参与测量，详情和预览不要求实现它。
pub trait Compact {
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
