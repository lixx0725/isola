//! 读数、线性图标和辅助状态共用排版，具体语义交给组件。
use crate::theme::Theme;
use gpui::{PathBuilder, Window, canvas, div, point, prelude::*, px, rgb};
/// 按字体测量最宽数字。仅在布局变化时调用，读秒不改变胶囊宽度。
pub fn readout_width(window: &Window, theme: &Theme, pattern: &str, size: f32) -> f32 {
    let mut font = gpui::font(theme.font.clone());
    font.weight = theme.weight;
    ('0'..='9')
        .map(|digit| {
            let label = pattern.replace('0', &digit.to_string());
            let run = gpui::TextRun {
                font: font.clone(),
                len: label.len(),
                color: rgb(theme.foreground).into(),
                ..Default::default()
            };
            f32::from(
                window
                    .text_system()
                    .shape_line(label.into(), px(size), &[run], None)
                    .width,
            )
            .ceil()
        })
        .fold(0., f32::max)
}
/// 单个文本运行保证小数点与整数共用基线。
pub fn readout(text: String, size: f32) -> gpui::Div {
    div()
        .whitespace_nowrap()
        .text_size(px(size))
        .line_height(px(size + 5.))
        .child(text)
}
/// 小图标与读数的可选组合。
pub fn compact_pair(icon: impl IntoElement, value: impl IntoElement) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(icon)
        .child(value)
}
/// 使用逻辑像素绘制铃铛，绕顶部悬点转动，避免字体回退。
pub fn bell(color: u32, size: f32, angle: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let (sin, cos) = angle.sin_cos();
            let pos = |x: f32, y: f32| {
                let x = x - 8.;
                let y = y - 2.;
                point(
                    bounds.left() + px((8. + cos * x - sin * y) * size / 16.),
                    bounds.top() + px((2. + sin * x + cos * y) * size / 16.),
                )
            };
            let mut line = PathBuilder::stroke(px(size / 10.));
            line.move_to(pos(8., 0.7));
            line.line_to(pos(8., 2.));
            line.move_to(pos(1.8, 12.));
            line.line_to(pos(3., 10.));
            line.line_to(pos(3.4, 6.5));
            for i in 0..=18 {
                let t = std::f32::consts::PI * i as f32 / 18.;
                line.line_to(pos(8. - 4.6 * t.cos(), 6.5 - 4.6 * t.sin()));
            }
            line.line_to(pos(13., 10.));
            line.line_to(pos(14.2, 12.));
            line.line_to(pos(1.8, 12.));
            line.move_to(pos(6.6, 13.8));
            line.line_to(pos(8., 14.7));
            line.line_to(pos(9.4, 13.8));
            if let Ok(path) = line.build() {
                w.paint_path(path, rgb(color));
            }
        },
    )
    .size(px(size))
}
