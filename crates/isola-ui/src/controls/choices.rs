//! 选择组只负责排列和选中反馈，行数和选中值由业务提供。
use gpui::{div, prelude::*, px, rgb, rgba};
/// 选择组只负责排列和选中反馈，行数和选中值由业务提供。
pub fn choice_group(
    id: &'static str,
    theme: &crate::theme::Theme,
    items: impl IntoIterator<Item = (usize, bool, impl IntoElement)>,
    select: impl Fn(usize) + Clone + 'static,
) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(2.))
        .children(items.into_iter().map(|(i, selected, content)| {
            let choose = select.clone();
            div()
                .id((id, i))
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .whitespace_nowrap()
                .text_color(rgb(if selected {
                    theme.accent
                } else {
                    theme.secondary
                }))
                .when(selected, |s| s.bg(rgba((theme.accent << 8) | 0x20)))
                .when(!selected, |s| s.hover(|s| s.bg(rgba(0xffffff14))))
                .active(|s| s.opacity(0.7))
                .child(content)
                .on_click(move |_, w, _| {
                    choose(i);
                    w.refresh()
                })
        }))
}
