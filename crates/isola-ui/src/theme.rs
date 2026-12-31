//! 字体解析只在初始化与修改字体时运行。
use gpui::{App, FontWeight, SharedString};
/// 所有紧凑读数共享的字体样式。
pub struct Theme {
    /// 已解析字体族。
    pub font: SharedString,
    /// 逻辑字号。
    pub size: f32,
    /// 测量与实际绘制必须使用相同字重。
    pub weight: FontWeight,
    /// 前景色。
    pub foreground: u32,
    /// 辅助文字。
    pub secondary: u32,
    /// 强调刻度。
    pub accent: u32,
    /// 计时结束的肯定反馈。
    pub success: u32,
    /// 次要按钮与预设的表面。
    pub control: u32,
    /// 面板底色。
    pub surface: u32,
}
impl Theme {
    /// 级别只影响小图标，标题和正文始终遵循统一文字层次。
    pub fn severity(&self, level: u8) -> u32 {
        match level {
            1 => 0x80aede,
            2 => 0xe5c36b,
            3 => 0xeda16b,
            4.. => 0xef8585,
            _ => self.secondary,
        }
    }
    /// 按本地可用字体构造主题。
    pub fn new(cx: &App, requested: &str) -> Self {
        Self {
            font: local_font(cx, requested),
            size: 15.,
            weight: FontWeight(500.),
            foreground: 0xf8f8fa,
            secondary: 0xaaaab0,
            accent: 0xff9f0a,
            success: 0x70dabb,
            control: 0x212123,

            surface: 0x101012,
        }
    }
}
/// 只查询本地已安装字体。
fn local_font(cx: &App, requested: &str) -> gpui::SharedString {
    let names = cx.text_system().all_font_names();
    if let Some(name) = names.iter().find(|s| s.eq_ignore_ascii_case(requested)) {
        return name.to_string().into();
    }
    if requested == "Maple Mono NF CN" && names.iter().any(|s| s == "Maple Mono NF CN Medium") {
        return "Maple Mono NF CN Medium".into();
    }
    tracing::warn!(target:"app","Requested font unavailable, using system font");
    ".SystemUIFont".into()
}

use gpui::{Styled, px, rgb};
/// 设计约定：根节点设置可继承文本属性，子节点只覆盖语义差异。布局与背景仍属控件。
pub trait TextStyleExt: Styled {
    /// 基础字重与字号同样用于常驻组件的字形测量。
    fn body_style(self, theme: &Theme) -> Self {
        self.font_family(theme.font.clone())
            .font_weight(theme.weight)
            .text_size(px(theme.size))
            .line_height(px(20.))
            .text_color(rgb(theme.foreground))
    }
    /// 次级标题、日期等小字。
    fn caption(self, theme: &Theme) -> Self {
        self.text_size(px(12.))
            .line_height(px(17.))
            .text_color(rgb(theme.secondary))
    }
    /// 紧凑面板中的大数字。
    fn headline(self, size: f32) -> Self {
        self.text_size(px(size)).line_height(px(56.))
    }
}
impl<T: Styled> TextStyleExt for T {}
