//! 时间组件独立决定内容、测量与刷新。
use super::TimeComponent;
use gpui::{AnyElement, Window, div, prelude::*, px, rgb};
use isola_core::component::Refresh;
use isola_ui::{
    components::{Compact, RenderContext},
    theme::Theme,
};
impl Compact<crate::Preferences> for TimeComponent {
    fn panel(&self) -> Option<&dyn isola_ui::components::Panel> {
        Some(self)
    }
    /// 测量十种数字，兼容比例字体；仅在字体或格式变化时运行。
    fn measure(&self, window: &Window, theme: &Theme) -> f32 {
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
                .shape_line(label.into(), px(theme.size), &[run], None);
            width = width.max(f32::from(line.width).ceil());
        }
        width
    }

    fn render_compact(&self, cx: &RenderContext<'_>) -> AnyElement {
        let theme = cx.theme;
        div()
            .font_family(theme.font.clone())
            .font_weight(theme.weight)
            .text_size(px(theme.size))
            .line_height(px(20.))
            .text_color(rgb(theme.foreground))
            .child(self.readout.readout(cx.frame.business.now.time()))
            .into_any_element()
    }
    fn refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        let now = &cx.frame.business;
        self.readout.refresh(now.now.time(), !now.frozen)
    }
}
