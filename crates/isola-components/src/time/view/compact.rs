//! 时间组件独立决定内容、测量与刷新。
use super::TimeComponent;
use gpui::{AnyElement, Window, div, prelude::*, px, rgb};
use isola_core::component::Refresh;
use isola_ui::{
    components::{Compact, Focus, RenderContext},
    theme::Theme,
};
impl TimeComponent {
    /// 主体读数保持字号，尾数单独裁剪和淡入，防止小时部分突然缩小。
    fn digits(&self, cx: &RenderContext<'_>, size: f32) -> AnyElement {
        let (position, _) = self.precision_at(cx);
        let time = cx.time();
        div()
            .flex()
            .items_center()
            .whitespace_nowrap()
            .text_size(px(size))
            .line_height(px(size + 6.))
            .child(
                div()
                    .flex_none()
                    .child(super::Readout::default().readout(time)),
            )
            .when(position > 0., |d| {
                d.child(
                    div()
                        .flex_none()
                        .w(px(size * 2.4 * position))
                        .overflow_hidden()
                        .opacity(position)
                        .child(format!(".{:03}", time.millisecond())),
                )
            })
            .into_any_element()
    }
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
        self.digits(cx, cx.theme.size)
    }
    fn refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        if self.precision_at(cx).1 {
            Refresh::Frame
        } else {
            self.readout.refresh(cx.time(), cx.ticking())
        }
    }
}

/// 时钟独占展示时保留用户选择的精度，不添加额外边框。
impl Focus for TimeComponent {
    fn focus_width(&self, window: &Window, theme: &Theme) -> f32 {
        self.measured_width(window, theme, 22.)
    }
    fn render_focus(&self, cx: &RenderContext<'_>) -> AnyElement {
        self.digits(cx, 22.)
    }
    fn focus_refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        self.refresh(cx)
    }
}
