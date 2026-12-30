//! 分段时间控件。调用者提供独立的元素前缀与草稿，键盘焦点由所在面板路由。
use gpui::{div, prelude::*, px, rgb, rgba};
/// 分段时间控件。调用者提供独立的元素前缀与草稿，键盘焦点由所在面板路由。
/// 设计约定：滚轮直接调整指针所在段，与键盘共用步进和撤销规则。
pub fn time_segments<const N: usize>(
    id: &'static str,
    draft: &std::rc::Rc<std::cell::RefCell<isola_core::input::Segments<N>>>,
    theme: &crate::theme::Theme,
) -> gpui::Div {
    let d = draft.borrow();
    let mut row = div()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(34.))
        .line_height(px(44.));
    for (i, n) in d.parts().iter().enumerate() {
        if i > 0 {
            row = row.child(div().text_color(rgb(theme.secondary)).child(":"))
        }
        let edit = draft.clone();
        let wheel = edit.clone();
        row = row.child(
            div()
                .id((id, i))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .w(px(52.))
                .h(px(44.))
                .rounded(px(11.))
                .when(d.selected() == Some(i), |d| {
                    d.bg(rgba((theme.accent << 8) | 0x25))
                        .text_color(rgb(theme.accent))
                })
                .when(d.selected() != Some(i), |s| {
                    s.hover(|s| s.bg(rgba(0xffffff12)))
                })
                .child(format!("{n:02}"))
                .on_click(move |_, w, _| {
                    edit.borrow_mut().select(i);
                    w.refresh()
                })
                .on_scroll(move |e: &gpui::ScrollEvent, w, _| {
                    let y = f32::from(e.delta.pixel_delta(px(20.)).y);
                    if y != 0. {
                        let mut d = wheel.borrow_mut();
                        d.select(i);
                        d.handle(crate::input::step(y.signum() as i32, e.modifiers.shift));
                        w.refresh()
                    }
                }),
        );
    }
    row
}
