//! 可复用的交互控件。只投递用户意图，显示值由外部有效快照驱动。
use gpui::{div, prelude::*, px, rgb};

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
