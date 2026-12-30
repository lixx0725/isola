//! 只在分段编辑器收到输入时解释方向键。Launcher 与消息列表可保留自己的导航语义。
//! 预留设计：P2.1 的 keymap 在编辑器未消费后再查询局部、全局快捷键。
use isola_core::input::Edit;

/// 键盘与滚轮的 Shift 加速倍率必须一致。
pub fn step(direction: i32, shift: bool) -> Edit {
    Edit::Step(direction.signum() * if shift { 5 } else { 1 })
}

/// 平台键名集中转换，未知按键留给后续路由。
pub fn edit(key: &str, shift: bool) -> Option<Edit> {
    Some(match key {
        "escape" => Edit::Cancel,
        "enter" => Edit::Confirm,
        "left" => Edit::Previous,
        "right" => Edit::Next,
        "up" => step(1, shift),
        "down" => step(-1, shift),
        "backspace" | "delete" => Edit::Clear,
        _ => match key.as_bytes() {
            [n @ b'0'..=b'9'] => Edit::Digit(n - b'0'),
            _ => return None,
        },
    })
}

#[test]
fn consistent_editor_bindings() {
    assert_eq!(edit("down", true), Some(step(-1, true)));
    assert_eq!(edit("8", false), Some(Edit::Digit(8)));
    assert_eq!(edit("delete", false), edit("backspace", false));
    assert_eq!(edit("tab", false), None);
}

/// 首击只在目标可聚焦时等待第二击。
#[cfg(any(windows, test))]
#[derive(PartialEq, Eq, Debug)]
pub(crate) enum Gesture {
    /// 当前目标无操作。
    Ignore,
    /// 在同一目标上确认双击。
    Focus,
    /// 没有双击冲突，可以立即打开面板。
    Panel,
    /// 保留一次可撤销的单击。
    Wait,
}

/// 系统点击次数按坐标统计，只有相同展示项才能合并为双击。
#[cfg(any(windows, test))]
pub(crate) fn gesture(
    previous: Option<isola_core::presentation::ItemId>,
    id: isola_core::presentation::ItemId,
    double: bool,
    focus: bool,
    panel: bool,
) -> Gesture {
    if focus && double && previous == Some(id) {
        Gesture::Focus
    } else if focus {
        Gesture::Wait
    } else if panel {
        Gesture::Panel
    } else {
        Gesture::Ignore
    }
}

#[test]
fn two_presses_do_not_open_details() {
    use isola_core::{component::ComponentId, presentation::ItemId};
    let a = ItemId {
        owner: ComponentId("time"),
        source: None,
    };
    let b = ItemId {
        owner: a.owner,
        source: Some("timer"),
    };
    assert_eq!(gesture(None, a, false, true, true), Gesture::Wait);
    assert_eq!(gesture(Some(a), a, true, true, true), Gesture::Focus);
    assert_eq!(gesture(Some(a), b, true, true, true), Gesture::Wait);
    assert_eq!(gesture(None, a, false, false, true), Gesture::Panel);
    assert_eq!(gesture(None, a, false, false, false), Gesture::Ignore);
}
