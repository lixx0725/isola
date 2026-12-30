//! 可复用的交互控件。只投递用户意图，显示值由外部有效快照驱动。
use gpui::{canvas, div, prelude::*, px, rgb, rgba};

/// 透明按钮基座。布局、字号和颜色由调用者覆盖。
pub fn button(
    id: &'static str,
    click: impl Fn() + 'static,
) -> impl IntoElement + ParentElement + Styled {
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
        button(self.id, toggle)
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

/// 共用的面板底栏只控制分隔线与留白，切换行为由组件提供。
pub fn tabs(items: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    div()
        .mx(px(16.))
        .h(px(36.))
        .border_t_1()
        .border_color(rgb(0x29292c))
        .flex()
        .items_center()
        .children(items)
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
                .hover(|s| s.bg(rgba(0xffffff12)))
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
