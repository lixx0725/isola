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
    /// 当前已提交值，控件本身不保存副本。
    checked: bool,
}
impl Switch {
    /// 根据配置快照构造一帧。
    pub fn new(id: &'static str, label: &'static str, checked: bool) -> Self {
        Self { id, label, checked }
    }
    /// 点击回调只能提出变更，保存失败时继续显示原值。
    pub fn render(self, toggle: impl Fn() + 'static) -> impl IntoElement {
        button(self.id, toggle).gap(px(9.)).child(self.label).child(
            div()
                .w(px(30.))
                .h(px(17.))
                .rounded_full()
                .relative()
                .bg(rgb(if self.checked { 0x36bf66 } else { 0x414145 }))
                .child(
                    div()
                        .absolute()
                        .top(px(2.))
                        .left(px(if self.checked { 15. } else { 2. }))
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
/// 沿胶囊周长移动一段弧线，跨越顶部接缝时保持连续。
pub fn arc(start: f32, fraction: f32, color: u32, weight: f32) -> impl IntoElement {
    use gpui::{PathBuilder, point};
    use std::f32::consts::{FRAC_PI_2, PI};
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            if fraction <= 0. {
                return;
            }
            let r = f32::from(bounds.size.height) / 2. - 1.;
            let straight = f32::from(bounds.size.width - bounds.size.height);
            let half = straight + PI * r;
            let end = half * 2. * fraction;
            let center = bounds.center();
            let mut line = PathBuilder::stroke(px(weight));

            let steps = (end / 2.).ceil() as usize;
            for i in 0..=steps {
                let d = (start * 2. * half + end * i as f32 / steps as f32).rem_euclid(2. * half);
                let (s, sign) = if d <= half { (d, 1.) } else { (d - half, -1.) };
                let (x, y) = if s < straight / 2. {
                    (s, -r)
                } else if s > half - straight / 2. {
                    (half - s, r)
                } else {
                    let a = (s - straight / 2.) / r - FRAC_PI_2;
                    (straight / 2. + r * a.cos(), r * a.sin())
                };
                let pos = point(center.x + gpui::px(x * sign), center.y + gpui::px(y * sign));
                if i == 0 {
                    line.move_to(pos)
                } else {
                    line.line_to(pos)
                }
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
        .text_size(px(32.))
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
