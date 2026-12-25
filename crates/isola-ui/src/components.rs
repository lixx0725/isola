//! 面板、轻量按钮、选项标签和开关。组件只绘制状态，事件由调用者绑定。
use gpui::{Div, Stateful, div, prelude::*, px, rgb, rgba};

/// 主体和面板共用的四角图标。反向时角线朝内。
pub fn focus_icon(active: bool) -> impl IntoElement {
    use gpui::{Bounds, canvas, fill, point, size};
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for x in [0., 1.] {
                for y in [0., 1.] {
                    let sx = if x == 0. { 1. } else { -1. };
                    let sy = if y == 0. { 1. } else { -1. };
                    let d = if active { 4.5 } else { 0. };
                    let left = bounds.origin.x + px(0.5 + 13. * x + d * sx);
                    let top = bounds.origin.y + px(0.5 + 13. * y + d * sy);
                    let color = if active { 0xffffff } else { 0xbdbdc5 };
                    let flip = if active { -1. } else { 1. };
                    for (w, h) in [(4.5 * sx * flip, 0.), (0., 4.5 * sy * flip)] {
                        let rect = Bounds::new(
                            point(left + px(f32::min(w, 0.)), top + px(f32::min(h, 0.))),
                            size(px(w.abs() + 1.), px(h.abs() + 1.)),
                        );
                        window.paint_quad(fill(rect, rgb(color)).corner_radii(px(0.5)));
                    }
                }
            }
        },
    )
    .w(px(15.))
    .h(px(15.))
}

/// 统一聚焦按钮，点击范围大于图标轮廓。
pub fn focus_button(id: &'static str, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(26.))
        .rounded_full()
        .bg(rgba(0xffffff09))
        .cursor_pointer()
        .hover(|s| s.bg(rgba(0xffffff20)))
        .child(focus_icon(active))
}

/// 已实现的子功能使用上沿短线表示当前页，未开放的能力不创建虚假入口。
pub fn tab(title: &'static str, active: bool) -> Div {
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .w(px(64.))
        .h(px(32.))
        .text_size(px(12.))
        .text_color(rgb(if active { 0xf5f5f7 } else { 0x99999e }))
        .child(title)
        .when(active, |d| {
            d.child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(52.))
                    .w(px(20.))
                    .h(px(1.5))
                    .rounded_full()
                    .bg(rgb(0xf5f5f7)),
            )
        })
}

/// 开关文字与轨道共用热区。位置参数从 0 到 1，允许切换中途反向。
pub fn switch(id: &'static str, label: &'static str, position: f32) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(28.))
        .px(px(4.))
        .rounded(px(8.))
        .text_size(px(12.))
        .text_color(rgb(0xc5c5ca))
        .hover(|s| s.bg(rgba(0xffffff09)))
        .child(label)
        .child(
            div()
                .flex()
                .items_center()
                .w(px(30.))
                .h(px(17.))
                .rounded_full()
                .bg(rgb(if position > 0.5 { 0x32c85a } else { 0x404045 }))
                .child(
                    div()
                        .ml(px(2. + 13. * position))
                        .size(px(13.))
                        .rounded_full()
                        .bg(rgb(0xffffff)),
                ),
        )
}
