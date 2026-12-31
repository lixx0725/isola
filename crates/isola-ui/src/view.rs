//! 岛和组件共享的展示契约。生命周期由核心管理，所有 GPUI 类型留在视图层。
//! 设计约定：Compact 和 Focus 独立提供内容；Panel 由组件所有，Preview 跟随入口。接入顺序见 docs/COMPONENTS.md。
/// 岛仅读取影响外壳的配置，不依赖任何具体组件。
pub trait Appearance: PartialEq + 'static {
    /// 已配置的字体族名。
    fn family(&self) -> &str;
    /// 延迟只用于主动声明了预览的内容。
    fn preview_options(&self) -> &crate::config::Preview;
    /// 用户是否允许双击聚焦。
    fn focus_enabled(&self) -> bool;
    /// 允许展示任务外圈。
    fn progress_enabled(&self) -> bool;
    /// 已合并平台偏好的动效开关。
    fn animations(&self) -> bool;
}
use crate::theme::Theme;
use gpui::{AnyElement, Window};
use isola_core::{
    component::{Component, Refresh},
    services::time::FrameSnapshot,
};

/// 渲染只读输入，不提供事件循环或配置写入入口。
pub struct RenderContext<'a> {
    /// 动画统一服从外壳策略。
    pub animate: bool,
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
    /// 面板结束会话时丢弃临时输入，淡出帧仍可读取展示数据。
    fn panel_closed(&self) {}
    /// 行内分段编辑可接管 Tab、步进及取消，普通文字仍交平台输入法。
    fn editor_key(&self, _: isola_core::input::Edit) -> bool {
        false
    }
    /// 放弃独占展示不确认业务事件。
    fn release_takeover(&self) {}
    /// 没有常驻视图时不占据主岛宽度。
    fn compact(&self) -> Option<&dyn Compact> {
        None
    }
    /// 按连续索引提供活动附属内容，稳定名称与页签位置无关。
    fn accessory(&self, _index: usize) -> Option<(&'static str, &dyn Compact)> {
        None
    }
    /// 强提醒只接管主体，必须提供仍可枚举的附属项。消息和局部反馈不使用此入口。
    fn takeover(&self, _source: Option<&str>) -> bool {
        false
    }
    /// 设计约定：按来源单独查询聚焦资格。无视图时拒绝进入，不回退到常驻视图。
    fn focus(&self, _source: Option<&str>) -> Option<&dyn Focus> {
        None
    }
    /// 面板已经打开时检查当前页，原触发项消失不一定导致页面失效。
    fn keep_panel(&self) -> bool {
        self.panel().is_some()
    }
    /// 每个展示项独立申请，不可见项不参与仲裁。
    fn outline(
        &self,
        _source: Option<&str>,
        _cx: &RenderContext<'_>,
    ) -> isola_core::presentation::Outline {
        isola_core::presentation::Outline::Inherit
    }
    /// 路由由父组件解释，外壳不识别具体功能。
    fn select(&self, _source: Option<&'static str>) {}
    /// 当前入口能否打开详情。
    fn has_panel(&self, _source: Option<&'static str>) -> bool {
        self.panel().is_some()
    }
    /// 有文字输入时优先路由到该字段，未激活时继续交给分段编辑。
    fn text_field(&self) -> Option<crate::controls::TextField> {
        None
    }
    /// 处理分段输入及导航。
    fn key(&self, _event: isola_core::input::Edit, _frozen: bool) -> bool {
        false
    }
    /// 没有摘要时无需启动预览定时器。
    fn preview(&self, _source: Option<&str>) -> Option<&dyn Preview> {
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
    /// 理想逻辑尺寸，最终边界由岛裁剪。
    fn panel_size(&self) -> (f32, f32) {
        (320., 202.)
    }
    /// 仅可见页面可以申请过渡帧。
    fn panel_refresh(&self, _: &RenderContext<'_>) -> Refresh {
        Refresh::Idle
    }
    /// 当前标准内容尺寸为 320 × 202 逻辑像素。
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement;
}
/// 只在组件主动提供预览时由宿主接入，时间不使用悬停摘要。
pub trait Preview {
    /// 由外壳统一完成焦点与面板切换，组件可在点击时预选子页面。
    fn opens_panel(&self) -> bool {
        false
    }
    /// 允许以全局等待为下限，避免浏览摘要抢在单击之前出现。
    fn minimum_delay(&self) -> std::time::Duration {
        std::time::Duration::ZERO
    }
    /// 可选理想尺寸。外壳负责裁剪、居中与安全限制。
    fn preferred_size(&self) -> (f32, f32) {
        (180., 44.)
    }
    /// 仅提供策略，等待与取消仍由外壳负责。
    fn timing(&self) -> crate::input::PreviewTiming {
        Default::default()
    }
    /// 不得发起网络请求或改变任务状态。
    fn render_preview(&self, cx: &RenderContext<'_>) -> AnyElement;
}

/// 独占主体的内容契约。显示项提供排版和刷新，系统负责准入与退出。
pub trait Focus {
    /// 内容宽度，逻辑像素，不含外壳左右留白。
    fn focus_width(&self, window: &Window, theme: &Theme) -> f32;
    /// 期望主体总高度，受原生窗口与分离面板空间约束。
    fn focus_height(&self) -> f32 {
        44.
    }
    /// 使用同一帧业务读数，可呈现与 Compact 不同的内容。
    fn render_focus(&self, cx: &RenderContext<'_>) -> AnyElement;
    /// 只合并当前显示形态的刷新需求。
    fn focus_refresh(&self, _: &RenderContext<'_>) -> Refresh {
        Refresh::Idle
    }
}
