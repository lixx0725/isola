//! 导航项可自由组合。位置以页签索引为单位，宽度随父容器变化。
use gpui::{div, prelude::*, px, rgb};
/// 导航项可自由组合。位置以页签索引为单位，宽度随父容器变化。
pub fn tab_bar(
    id: &'static str,
    theme: &crate::theme::Theme,
    items: Vec<gpui::AnyElement>,
    selected: usize,
    position: f32,
    change: impl Fn(usize) + Clone + 'static,
) -> gpui::Div {
    let n = items.len();
    if n < 2 || selected >= n {
        return div().hidden();
    }
    let fraction = crate::tab_layout::tab_center(n, position);
    let mut row = div()
        .relative()
        .flex()
        .h_full()
        .w_full()
        .max_w(px(n as f32 * 106.));
    for (index, content) in items.into_iter().enumerate() {
        let choose = change.clone();
        row = row.child(
            div()
                .id((id, index))
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_size(px(12.))
                .text_color(rgb(if index == selected {
                    theme.foreground
                } else {
                    theme.secondary
                }))
                .hover(|s| s.text_color(rgb(0xffffff)))
                .child(content)
                .on_click(move |_, w, _| {
                    choose(index);
                    w.refresh()
                }),
        );
    }
    div()
        .mx(px(16.))
        .h(px(40.))
        .flex_none()
        .border_t_1()
        .border_color(rgb(0x29292c))
        .flex()
        .justify_center()
        .child(
            row.child(
                div()
                    .absolute()
                    .top_0()
                    .left(gpui::relative(fraction))
                    .ml(px(-10.))
                    .w(px(20.))
                    .h(px(2.))
                    .rounded_full()
                    .bg(rgb(theme.foreground)),
            ),
        )
}
