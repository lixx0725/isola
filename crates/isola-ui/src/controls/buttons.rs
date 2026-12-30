//! 公共按钮与受控开关。
use gpui::{div, prelude::*, px, rgb, rgba};

/// 透明按钮基座。布局、字号和颜色由调用者覆盖。
pub fn button(
    id: impl Into<gpui::ElementId>,
    click: impl Fn() + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .cursor_pointer()
        .flex()
        .items_center()
        .on_click(move |_, w, _| {
            click();
            w.refresh();
        })
}
/// 受控开关。相同窗口内的各个开关应使用独立 ID。
pub struct Switch {
    /// GPUI 元素身份。
    id: gpui::ElementId,
    /// 点击标签等价于点击滑块。
    label: &'static str,
    /// 与受控内容共用的过渡位置。
    position: f32,
}
impl Switch {
    /// 根据配置快照构造一帧。
    pub fn new(id: impl Into<gpui::ElementId>, label: &'static str, position: f32) -> Self {
        Self {
            id: id.into(),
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
            .when(!self.label.is_empty(), |s| s.child(self.label))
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
            respond(s).cursor_pointer().on_click(move |_, w, _| {
                click();
                w.refresh();
            })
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
