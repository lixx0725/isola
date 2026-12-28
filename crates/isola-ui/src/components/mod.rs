//! 面板、轻量按钮、选项标签和开关。组件只绘制状态，事件由调用者绑定。
use gpui::{Div, Stateful, div, prelude::*, rgb, rgba};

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
        .text_size(crate::theme::text(12.))
        .text_color(rgb(0xc5c5ca))
        .hover(|s| s.bg(rgba(0xffffff09)))
        .active(|s| s.opacity(0.72))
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
/// 轻量操作按钮。强调色只用于当前主操作。
pub(super) fn button(
    id: &'static str,
    label: impl Into<gpui::SharedString>,
    accent: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .h(px(27.))
        .px(px(12.))
        .cursor_pointer()
        .bg(rgba(if accent { 0xff9f0aff } else { 0xffffff10 }))
        .text_color(rgb(if accent { 0x151515 } else { 0xe4e4e9 }))
        .text_size(crate::theme::text(12.))
        .hover(move |s| s.bg(rgba(if accent { 0xffb344ff } else { 0xffffff22 })))
        .active(|s| s.opacity(0.72))
        .child(label.into())
}

/// 禁用时固定透明度，取消按压和指针提示。
pub(super) fn disabled(button: Stateful<Div>) -> Stateful<Div> {
    button
        .cursor_default()
        .opacity(0.33)
        .hover(|_| Default::default())
        .active(|_| Default::default())
}

use crate::theme::px;
pub(crate) mod input;
