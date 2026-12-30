//! 时间组件独立决定内容、测量与刷新。
use super::TimeComponent;
use gpui::{AnyElement, Window, div, prelude::*, px, rgb};
use isola_core::component::Refresh;
use isola_ui::{
    components::{Compact, Focus, RenderContext},
    theme::Theme,
};
impl TimeComponent {
    /// 用实际字体测量所有数字，毫秒模式预留三位，避免聚焦切换后数字被截断。
    fn measured_width(&self, window: &Window, theme: &Theme, size: f32) -> f32 {
        let precise = self.readout.milliseconds;
        let mut font = gpui::font(theme.font.clone());
        font.weight = theme.weight;
        let mut width = if precise { 112f32 } else { 76f32 };
        for digit in '0'..='9' {
            let pair = format!("{digit}{digit}");
            let mut label = format!("{pair}:{pair}:{pair}");
            if precise {
                label.push_str(&format!(".{pair}{digit}"));
            }
            let run = gpui::TextRun {
                font: font.clone(),
                len: label.len(),
                color: rgb(theme.foreground).into(),
                ..Default::default()
            };
            let line = window
                .text_system()
                .shape_line(label.into(), px(size), &[run], None);
            width = width.max(f32::from(line.width).ceil());
        }
        width
    }
}
impl Compact for TimeComponent {
    fn measure(&self, window: &Window, theme: &Theme) -> f32 {
        self.measured_width(window, theme, theme.size)
    }
    fn render_compact(&self, cx: &RenderContext<'_>) -> AnyElement {
        div()
            .child(self.readout.readout(cx.time()))
            .into_any_element()
    }
    fn refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        self.readout.refresh(cx.time(), cx.ticking())
    }
}

/// 时钟独占展示时保留用户选择的精度，不添加额外边框。
impl Focus for TimeComponent {
    fn focus_width(&self, window: &Window, theme: &Theme) -> f32 {
        self.measured_width(window, theme, 22.)
    }
    fn render_focus(&self, cx: &RenderContext<'_>) -> AnyElement {
        div()
            .text_size(px(22.))
            .line_height(px(30.))
            .child(self.readout.readout(cx.time()))
            .into_any_element()
    }
    fn focus_refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        self.refresh(cx)
    }
}
