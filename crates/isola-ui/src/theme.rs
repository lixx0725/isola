//! 字体解析只在初始化与修改字体时运行。
use gpui::{App, FontWeight, SharedString};
/// 所有紧凑读数共享的字体样式。
pub(crate) struct Theme {
    /// 已解析字体族。
    pub font: SharedString,
    /// 逻辑字号。
    pub size: f32,
    /// 测量与实际绘制必须使用相同字重。
    pub weight: FontWeight,
    /// 前景色。
    pub foreground: u32,
}
impl Theme {
    /// 按本地可用字体构造主题。
    pub fn new(cx: &App, requested: &str) -> Self {
        Self {
            font: local_font(cx, requested),
            size: 15.,
            weight: FontWeight(500.),
            foreground: 0xf8f8fa,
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
