//! 可复用的交互控件。只投递用户意图，显示值由外部有效快照驱动。
use gpui::{canvas, div, prelude::*, px, rgb, rgba};

/// 透明按钮基座。布局、字号和颜色由调用者覆盖。
pub fn button(id: &'static str, click: impl Fn() + 'static) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .cursor_pointer()
        .flex()
        .items_center()
        .on_click(move |_, _, _| click())
}
/// 受控开关。相同窗口内的各个开关应使用独立 ID。
pub struct Switch {
    /// GPUI 元素身份。
    id: &'static str,
    /// 点击标签等价于点击滑块。
    label: &'static str,
    /// 与受控内容共用的过渡位置。
    position: f32,
}
impl Switch {
    /// 根据配置快照构造一帧。
    pub fn new(id: &'static str, label: &'static str, position: f32) -> Self {
        Self {
            id,
            label,
            position: position.clamp(0., 1.),
        }
    }
    /// 点击回调只能提出变更，保存失败时继续显示原值。
    pub fn render(self, toggle: impl Fn() + 'static) -> impl IntoElement {
        feedback(button(self.id, toggle))
            .h(px(28.))
            .px(px(4.))
            .gap(px(8.))
            .child(self.label)
            .child(
                div()
                    .w(px(30.))
                    .h(px(17.))
                    .rounded_full()
                    .relative()
                    .bg(rgb(if self.position > 0.5 {
                        0x32c85a
                    } else {
                        0x404045
                    }))
                    .child(
                        div()
                            .absolute()
                            .top(px(2.))
                            .left(px(2. + 13. * self.position))
                            .size(px(13.))
                            .rounded_full()
                            .bg(rgb(0xffffff)),
                    ),
            )
    }
}

/// 可在自定义元素上复用的按压反馈。调用方仍可自行追加事件和样式。
pub fn feedback(element: gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> {
    element
        .hover(|s| s.opacity(0.86))
        .active(|s| s.opacity(0.64))
}

/// 胶囊按钮的实例选项。默认是带悬停反馈的次级操作。
#[derive(Clone, Copy)]
pub struct Pill {
    /// 主操作使用强调色。
    pub primary: bool,
    /// 禁用同时阻止点击和反馈。
    pub disabled: bool,
    /// 只改变本实例的样式，业务事件独立绑定。
    pub respond: fn(gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div>,
}
impl Default for Pill {
    fn default() -> Self {
        Self {
            primary: false,
            disabled: false,
            respond: feedback,
        }
    }
}

/// 胶囊按钮。禁用时不绑定回调，内容由调用方组合。
/// 反馈可由实例替换，例如摘要只在按下时变暗。
pub fn pill(
    id: &'static str,
    theme: &crate::theme::Theme,
    Pill {
        primary,
        disabled,
        respond,
    }: Pill,
    click: impl Fn() + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .h(px(27.))
        .px(px(10.))
        .text_size(px(12.))
        .whitespace_nowrap()
        .bg(rgb(if primary { theme.accent } else { theme.control }))
        .text_color(rgb(if primary {
            theme.surface
        } else {
            theme.foreground
        }))
        .when(disabled, |s| s.opacity(0.4))
        .when(!disabled, |s| {
            respond(s).cursor_pointer().on_click(move |_, _, _| click())
        })
}

/// 透明图标按钮。图标可以是文字、矢量或自定义组合。
pub fn icon_button(
    id: &'static str,
    icon: impl IntoElement,
    click: impl Fn() + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(27.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .text_size(px(17.))
        .hover(|s| s.bg(rgba(0xffffff16)))
        .active(|s| s.opacity(0.65))
        .child(icon)
        .on_click(move |_, w, _| {
            click();
            w.refresh()
        })
}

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
    let fraction = crate::layout::tab_center(n, position);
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
