//! 详情页面与主岛聚焦相互独立。倒计时结束只释放自己取得的聚焦。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// 本地时钟。
    #[default]
    Clock,
    /// 倒计时。
    Timer,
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
    /// 双击与四角按钮共用入口。
    pub fn toggle_focus(&mut self, page: Page) {
        self.expanded = false;
        self.focus = if self.focus == Some(page) {
            None
        } else {
            Some(page)
        };
    }
    /// 只释放倒计时的聚焦。
    pub fn release_timer(&mut self) {
        if self.focus == Some(Page::Timer) {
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
        i.release_timer();
        assert_eq!(i.focus, Some(Clock));
        i.click(Timer);
        i.escape();
        assert_eq!(i.focus, Some(Clock));
        i.toggle_focus(Clock);
        assert_eq!(i.focus, None);
        i.toggle_focus(Timer);
        i.release_timer();
        assert_eq!(i.focus, None);
    }
}
