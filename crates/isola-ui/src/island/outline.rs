//! 仅主岛绘制整岛外圈。
use gpui::{canvas, prelude::*, px, rgba};
/// 进度贴合本帧实际外壳尺寸，路径点直接交给 GPUI。
pub fn outline(fraction: f32, color: u32, weight: f32) -> impl IntoElement {
    use gpui::{PathBuilder, point};
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let mut line = PathBuilder::stroke(px(weight));
            let mut first = true;
            crate::layout::trace_outline(
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
                fraction,
                |x, y| {
                    let pos = point(center.x + px(x), center.y + px(y));
                    if first {
                        line.move_to(pos);
                        first = false;
                    } else {
                        line.line_to(pos);
                    }
                },
            );
            if first {
                return;
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, rgba(color));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
