//! 日期、主读数、毫秒和刻度共用本帧时间。尾数单独按基线排列，避免切换时整行缩放。
use crate::time::Readout;
use gpui::{AnyElement, Bounds, canvas, div, fill, point, prelude::*, px, rgb, size};
use isola_ui::{components::RenderContext, controls::Switch, theme::TextStyleExt};

/// 使用一张画布绘制六十格。每五秒加高，当前秒用浅橙色区分。
fn ruler(second: i8, accent: u32, current: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for i in 0..60 {
                let h = if i == second {
                    14.
                } else if i % 5 == 0 {
                    10.
                } else {
                    5.
                };
                let color = if i == second {
                    current
                } else if i < second {
                    accent
                } else {
                    0x48484d
                };
                let x = bounds.origin.x + (bounds.size.width - px(1.)) * f32::from(i) / 59.;
                let y = bounds.origin.y + (bounds.size.height - px(h)) / 2.;
                window.paint_quad(
                    fill(Bounds::new(point(x, y), size(px(1.), px(h))), rgb(color))
                        .corner_radii(px(0.5)),
                );
            }
        },
    )
    .w(px(242.))
    .h(px(14.))
}

/// 开关、毫秒宽度和透明度读取同一个可反向的进度。
pub(crate) fn render(
    position: f32,
    toggle: std::rc::Rc<dyn Fn()>,
    cx: &RenderContext<'_>,
) -> AnyElement {
    let now = cx.now();
    let switch = Switch::new("milliseconds", "显示毫秒", position).render(move || toggle());
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(28.))
        .caption(cx.theme)
        .child(format!(
            "{} 月 {} 日  {}",
            now.month(),
            now.day(),
            now.strftime("%a")
        ))
        .child(switch);
    let digits = div()
        .flex()
        .items_baseline()
        .justify_center()
        .whitespace_nowrap()
        .child(
            div()
                .flex_none()
                .text_size(px(38.))
                .line_height(px(54.))
                .child(Readout::default().readout(now.time())),
        )
        .when(position > 0., |d| {
            d.child(
                div()
                    .flex_none()
                    .w(px(54. * position))
                    .overflow_hidden()
                    .opacity(position)
                    .text_size(px(22.))
                    .text_color(rgb(cx.theme.secondary))
                    .child(format!(".{:03}", now.millisecond())),
            )
        });
    div()
        .size_full()
        .flex()
        .flex_col()
        .justify_between()
        .px(px(17.))
        .pt(px(10.))
        .pb(px(17.))
        .child(header)
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.))
                .child(digits)
                .child(ruler(now.second(), cx.theme.accent, cx.theme.current_tick)),
        )
        .into_any_element()
}
