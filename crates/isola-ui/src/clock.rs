//! 展开时钟。面板与常驻数字共用本地时间快照。
use crate::{Island, PANEL, PANEL_WIDTH, components};
use gpui::{Bounds, Context, canvas, div, fill, point, prelude::*, px, rgb, size};
use isola_core::clock_text;
use jiff::ZonedDateTime;

/// 60 个刻度共用一个画布，每五秒加高，当前秒单独高亮。
fn ruler(second: i8) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for i in 0..60 {
                let height = if i == second {
                    14.
                } else if i % 5 == 0 {
                    10.
                } else {
                    5.
                };
                let color = if i == second {
                    0xffd28b
                } else if i < second {
                    0xff9f0a
                } else {
                    0x48484d
                };
                let x = bounds.origin.x + (bounds.size.width - px(1.)) * f32::from(i) / 59.;
                let y = bounds.origin.y + (bounds.size.height - px(height)) / 2.;
                let rect = Bounds::new(point(x, y), size(px(1.), px(height)));
                window.paint_quad(fill(rect, rgb(color)).corner_radii(px(0.5)));
            }
        },
    )
    .w(px(242.))
    .h(px(14.))
}

/// 月日和英文星期缩写使用同一时区内的日期。
fn caption(now: &ZonedDateTime) -> String {
    format!(
        "{} 月 {} 日  {}",
        now.month(),
        now.day(),
        now.strftime("%a")
    )
}

impl Island {
    /// 固定内容尺寸，过渡时不重新排版数字与秒刻度。
    pub(super) fn face(
        &self,
        now: &ZonedDateTime,
        position: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(28.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(0xa8a8b0))
                    .child(caption(now)),
            )
            .child(
                components::switch("precision", "显示毫秒", position)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle(cx))),
            );
        let readout = div()
            .flex()
            .items_baseline()
            .justify_center()
            .child(
                div()
                    .flex_none()
                    .text_size(px(38.))
                    .line_height(px(54.))
                    .child(clock_text(now.time(), false)),
            )
            .when(position > 0., |d| {
                d.child(
                    div()
                        .w(px(54. * position))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .opacity(position)
                        .text_size(px(22.))
                        .text_color(rgb(0xa8a8b2))
                        .child(format!(".{:03}", now.millisecond())),
                )
            });
        let footer = div()
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .h(px(32.))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(px(254.))
                    .h(px(1.))
                    .bg(rgb(0x212124)),
            )
            .child(components::selected_tab("时钟"))
            .when(self.failed, |d| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(0xffac78))
                        .child("设置未保存"),
                )
            })
            .child(
                components::focus_button("focus", self.interaction.focused)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_focus(window, cx))),
            );
        div()
            .flex()
            .flex_col()
            .flex_none()
            .justify_between()
            .w(px(PANEL_WIDTH))
            .h(px(PANEL))
            .px(px(17.))
            .pt(px(13.))
            .pb(px(7.))
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.))
                    .child(readout)
                    .child(ruler(now.second())),
            )
            .child(footer)
    }
}
