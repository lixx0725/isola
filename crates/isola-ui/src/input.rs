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
        "tab" => Edit::Cycle { reverse: shift },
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
    assert_eq!(edit("tab", true), Some(Edit::Cycle { reverse: true }));
}

/// 仅有冲突的首击短暂等待，后续同目标双击由平台点击次数识别。
#[cfg(any(windows, test))]
#[derive(PartialEq, Eq, Debug)]
pub(crate) enum Gesture {
    /// 当前目标无操作。
    Ignore,
    /// 在同一目标上确认双击。
    Focus,
    /// 没有双击冲突，可以立即打开面板。
    Panel,
    /// 等待同目标第二击。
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
    } else if panel && focus {
        Gesture::Wait
    } else if panel {
        Gesture::Panel
    } else {
        Gesture::Ignore
    }
}

#[test]
fn only_conflicting_click_waits_and_second_focuses_same_target() {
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

/// 仅在单击与双击冲突时使用，不改变平台双击时限。
pub const CLICK_CONFIRM: std::time::Duration = std::time::Duration::from_millis(120);

/// 可独立缩短打开、收起延迟。全局自定义时仍以用户的等待时间为基准。
#[derive(Clone, Copy, Default)]
pub struct PreviewTiming {
    /// 提前打开的毫秒数。
    pub show_earlier: u64,
    /// 提前收起的毫秒数。
    pub hide_earlier: u64,
}
impl PreviewTiming {
    /// 极短的全局设置直接沿用，避免跨过岛与摘要间隙时提前关闭。
    pub fn delay(self, inside: bool, options: &crate::config::Preview) -> std::time::Duration {
        let (base, delta) = if inside {
            (options.delay.get(), self.show_earlier)
        } else {
            (options.dismiss_delay.get(), self.hide_earlier)
        };
        base.saturating_sub(std::time::Duration::from_millis(delta))
            .max(base.min(std::time::Duration::from_millis(100)))
    }
}

#[test]
fn preview_inherits_or_shortens_independently() {
    let p = crate::config::Preview::default();
    let timing = PreviewTiming {
        show_earlier: 40,
        hide_earlier: 80,
    };
    assert_eq!(
        PreviewTiming::default().delay(false, &p),
        p.dismiss_delay.get()
    );
    assert_eq!(timing.delay(true, &p).as_millis(), 220);
    assert_eq!(timing.delay(false, &p).as_millis(), 100);
}

/// 页签导航仅接收编辑器放行的方向键，不截获全局 Tab。
pub fn navigate(event: Edit, current: usize, count: usize) -> Option<usize> {
    if count < 2 || current >= count {
        return None;
    }
    match event {
        Edit::Previous => Some(current.checked_sub(1).unwrap_or(count - 1)),
        Edit::Next => Some((current + 1) % count),
        _ => None,
    }
}
#[test]
fn navigation_leaves_tab_to_editor() {
    assert_eq!(navigate(Edit::Previous, 0, 2), Some(1));
    assert_eq!(navigate(Edit::Next, 1, 2), Some(0));
    assert_eq!(navigate(Edit::Next, 0, 1), None);
    assert_eq!(navigate(Edit::Cycle { reverse: false }, 0, 2), None);
}
