//! 可选的内容布局。外壳负责窗口、背景与命中；组件可只传一个原生元素。
use gpui::{AnyElement, Div, IntoElement, div, prelude::*, px};

/// 摘要和专注型页面共用的居中内容区，可直接追加间距、方向和局部事件。
pub fn centered(content: impl IntoElement) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(content)
}

/// 三个位置都可容纳组合元素。无中栏时让左右按内容分配空间。
#[derive(Default)]
pub struct Header {
    /// 左侧内容。
    left: Option<AnyElement>,
    /// 居中内容，存在时两侧平分剩余宽度。
    center: Option<AnyElement>,
    /// 右侧内容，可以是一整组快捷操作。
    right: Option<AnyElement>,
}
impl Header {
    /// 靠左放置。
    pub fn left(mut self, item: impl IntoElement) -> Self {
        self.left = Some(item.into_any_element());
        self
    }
    /// 相对面板居中。
    pub fn center(mut self, item: impl IntoElement) -> Self {
        self.center = Some(item.into_any_element());
        self
    }
    /// 靠右放置。
    pub fn right(mut self, item: impl IntoElement) -> Self {
        self.right = Some(item.into_any_element());
        self
    }
    /// 裁剪超长内容，避免覆盖相邻操作的命中区域。
    pub fn render(self) -> Div {
        let side = || {
            div()
                .flex()
                .items_center()
                .min_w_0()
                .overflow_hidden()
                .when(self.center.is_some(), |s| s.flex_1())
        };
        let left = side().children(self.left);
        let right = side().justify_end().children(self.right);
        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(28.))
            .flex_none()
            .child(left)
            .children(
                self.center
                    .map(|c| div().max_w_full().overflow_hidden().child(c)),
            )
            .child(right)
    }
}

/// 插槽不限制子树类型。嵌套时外层可固定导航，内层自行切换标题与主体。
pub struct PanelTemplate {
    /// 可省略，缺省不占位。
    header: Option<AnyElement>,
    /// 唯一必填区域，操作组也由页面自行放置。
    body: AnyElement,
    /// 既可放导航，也可放说明等任意内容。
    footer: Option<AnyElement>,
}
impl PanelTemplate {
    /// 以一个元素作为全部可用区域。
    pub fn new(body: impl IntoElement) -> Self {
        Self {
            header: None,
            body: body.into_any_element(),
            footer: None,
        }
    }
    /// 顶部固定内容。
    pub fn header(mut self, item: impl IntoElement) -> Self {
        self.header = Some(item.into_any_element());
        self
    }
    /// 底部固定内容。
    pub fn footer(mut self, item: impl IntoElement) -> Self {
        self.footer = Some(item.into_any_element());
        self
    }
    /// 保留原生 Div，允许调用处继续调整边距、反馈和事件。
    pub fn render(self) -> Div {
        div()
            .size_full()
            .flex()
            .flex_col()
            .children(self.header)
            .child(div().flex_1().min_h_0().overflow_hidden().child(self.body))
            .children(self.footer)
    }
}
