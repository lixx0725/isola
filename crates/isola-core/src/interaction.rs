//! 时钟只在悬停时高亮。面板是否展开和主岛是否聚焦分别记录。
use std::time::{Duration, Instant};

/// 长按阈值。触发长按后，本次抬起不再执行单击。
pub const HOLD: Duration = Duration::from_millis(450);

/// 点击、长按和键盘共用的时钟交互状态。
#[derive(Default)]
pub struct Interaction {
    /// 用户手动展开的详情。
    pub expanded: bool,
    /// 时钟是否占用主岛。
    pub focused: bool,
    /// 当前指针是否位于时间组件。
    pub hovered: bool,
    /// 尚未消费的按压起点，移出组件或失焦即清除。
    pressed: Option<Instant>,
}

impl Interaction {
    /// 悬停没有打开面板的权限。
    pub fn hover(&mut self, inside: bool) {
        self.hovered = inside;
        if !inside {
            self.pressed = None;
        }
    }

    /// 按下时开始计时，暂不切换面板。
    pub fn press(&mut self, now: Instant) {
        self.hovered = true;
        self.pressed = Some(now);
    }

    /// 超过阈值立即切换聚焦，重复回调不会重复切换。
    pub fn hold(&mut self, now: Instant) -> bool {
        if self
            .pressed
            .is_some_and(|start| now.saturating_duration_since(start) >= HOLD)
        {
            self.toggle_focus();
            return true;
        }
        false
    }

    /// 到期回调和抬起同帧时，以真实经过时间判定长按。
    pub fn release(&mut self, now: Instant) {
        if !self.hold(now) && self.pressed.take().is_some() {
            self.expanded = !self.expanded;
        }
    }

    /// 只改变展示权，毫秒偏好由时钟单独管理。
    pub fn toggle_focus(&mut self) {
        self.dismiss();
        self.focused = !self.focused;
    }

    /// 外部点击只关闭面板，不结束已取得的聚焦。
    pub fn dismiss(&mut self) {
        self.pressed = None;
        self.expanded = false;
    }

    /// 键盘逐级返回。
    pub fn escape(&mut self) {
        if !self.expanded {
            self.focused = false;
        }
        self.dismiss();
    }

    /// 背景的白色覆盖比例。按压优先于选中和悬停。
    pub fn highlight(&self) -> f32 {
        if self.pressed.is_some() {
            0.10
        } else if self.expanded {
            0.07
        } else if self.hovered {
            0.05
        } else {
            0.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_never_opens_a_panel() {
        let mut state = Interaction::default();
        state.hover(true);
        assert_eq!(state.highlight(), 0.05);
        assert!(!state.expanded);
        state.hover(false);
        assert_eq!(state.highlight(), 0.);
    }
    #[test]
    fn selected_until_second_click_or_outside() {
        let mut state = Interaction::default();
        let now = Instant::now();
        state.press(now);
        state.release(now);
        state.hover(false);
        assert_eq!(state.highlight(), 0.07);
        state.press(now);
        state.release(now);
        assert!(!state.expanded);
        state.press(now);
        state.release(now);
        state.dismiss();
        assert!(!state.expanded);
    }
    #[test]
    fn holding_consumes_release() {
        let mut s = Interaction::default();
        let now = Instant::now();
        s.press(now);
        assert!(!s.hold(now + HOLD - Duration::from_millis(1)));
        assert!(s.hold(now + HOLD));
        s.release(now + HOLD);
        assert!(s.focused && !s.expanded);
        s.press(now);
        s.release(now + HOLD);
        assert!(!s.focused && !s.expanded);
    }
    #[test]
    fn drag_or_blur_cancels_hold() {
        let mut s = Interaction::default();
        let t = Instant::now();
        s.press(t);
        s.hover(false);
        s.hover(true);
        s.release(t + HOLD);
        s.press(t);
        s.dismiss();
        s.release(t);
        assert!(!s.focused && !s.expanded);
    }
    #[test]
    fn escape_returns_one_level() {
        let mut s = Interaction::default();
        let t = Instant::now();
        s.toggle_focus();
        s.press(t);
        s.release(t);
        s.escape();
        assert!(s.focused && !s.expanded);
        s.escape();
        assert!(!s.focused);
    }
}
