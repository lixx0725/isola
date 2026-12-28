//! 详情页面与主岛聚焦相互独立。倒计时结束只释放自己取得的聚焦。
/// 内置能力的详情页，同时标识对应的常驻读数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// 天气实况、预报和官方预警。
    Weather,
    /// 本地时钟。
    #[default]
    Clock,
    /// 闹钟列表与编辑器。
    Alarm,
    /// 倒计时。
    Timer,
    /// 秒表。
    Watch,
    /// 独立日历月视图。
    Calendar,
}
/// 面板在退出动画期间仍使用上一次的页面。
#[derive(Default)]
pub struct Interaction {
    /// 当前页面。
    pub page: Page,
    /// 详情是否固定展开。
    pub expanded: bool,
    /// 主岛聚焦的组件。
    pub focus: Option<Page>,
}
impl Interaction {
    /// 同项收起，异项直接切页。
    pub fn click(&mut self, page: Page) {
        self.expanded = !self.expanded || self.page != page;
        self.page = page;
    }
    /// 双击切换聚焦，拒绝未注册聚焦的页面。
    pub fn toggle_focus(&mut self, page: Page) {
        if !page.can_focus(true) {
            return;
        }
        self.expanded = false;
        self.focus = if self.focus == Some(page) {
            None
        } else {
            Some(page)
        };
    }
    /// 只释放结束任务自己的聚焦。
    pub fn release(&mut self, page: Page) {
        if self.focus == Some(page) {
            self.focus = None
        }
    }
    /// 先关闭面板，再取消聚焦。
    pub fn escape(&mut self) {
        if self.expanded {
            self.expanded = false
        } else {
            self.focus = None
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{Interaction, Page::*};
    #[test]
    fn switch_without_closing() {
        let mut i = Interaction::default();
        i.click(Clock);
        i.click(Timer);
        assert!(i.expanded);
        i.click(Timer);
        assert!(!i.expanded);
    }
    #[test]
    fn focus_release_is_local() {
        let mut i = Interaction::default();
        i.toggle_focus(Clock);
        i.release(Timer);
        assert_eq!(i.focus, Some(Clock));
        i.click(Timer);
        i.escape();
        assert_eq!(i.focus, Some(Clock));
        i.toggle_focus(Clock);
        assert_eq!(i.focus, None);
        i.toggle_focus(Timer);
        i.release(Timer);
        assert_eq!(i.focus, None);
    }
}

/// 只有聚焦项或一个有效任务能绘制边缘。普通模式优先显示倒计时。
pub fn edge(focus: Option<Page>, timer: bool, watch: bool) -> Option<Page> {
    focus
        .or_else(|| timer.then_some(Page::Timer))
        .or_else(|| watch.then_some(Page::Watch))
}
#[cfg(test)]
mod simultaneous {
    use super::{Interaction, Page::*, edge};
    use crate::{
        countdown::{Timer, TimerId},
        stopwatch::Stopwatch,
    };
    use std::time::{Duration, Instant};
    #[test]
    fn independent_tasks() {
        let t = Instant::now();
        let sec = Duration::from_secs;
        let mut a = Timer::start(TimerId::default(), 10, t).unwrap();
        let mut b = Stopwatch::default();
        b.toggle(t);
        a.toggle(t + sec(2));
        b.lap(t + sec(6));
        assert_eq!(a.seconds(t + sec(6)), 8);
        a.toggle(t + sec(7));
        b.toggle(t + sec(9));
        assert_eq!(a.seconds(t + sec(15)), 0);
        assert_eq!(b.elapsed(t + sec(15)), sec(9));
    }
    #[test]
    fn focused_task_keeps_edge() {
        assert_eq!(edge(None, true, true), Some(Timer));
        assert_eq!(edge(None, false, true), Some(Watch));
        for p in [Watch, Clock, Timer] {
            assert_eq!(edge(Some(p), true, true), Some(p));
        }
        let mut i = Interaction::default();
        i.toggle_focus(Watch);
        i.release(Timer);
        assert_eq!(i.focus, Some(Watch));
        i.release(Watch);
        assert_eq!(i.focus, None);
    }
}

/// 主岛只允许一个悬停项。上一个热区迟到的离开事件不能取消新热区。
#[derive(Default)]
pub struct Hover {
    /// 不包含下方预览卡片，卡片有独立的离开宽限期。
    current: Option<Page>,
}
impl Hover {
    /// 返回是否发生有效切换。
    pub fn update(&mut self, page: Page, inside: bool) -> bool {
        if inside == self.contains(page) {
            return false;
        }
        self.current = inside.then_some(page);
        true
    }
    /// 判断当前命中项。
    pub fn contains(&self, page: Page) -> bool {
        self.current == Some(page)
    }
}
#[test]
fn late_leave_does_not_clear_new_target() {
    let mut hover = Hover::default();
    assert!(hover.update(Page::Timer, true));
    assert!(hover.update(Page::Watch, true));
    assert!(!hover.update(Page::Timer, false));
    assert!(hover.contains(Page::Watch));
    assert!(hover.update(Page::Watch, false));
}
