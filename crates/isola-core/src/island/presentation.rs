//! 按有效驻留理由聚合组件，再按聚焦决策可见性。
use crate::interaction::Page;
use std::time::Duration;

/// 倒计时的完成反馈保留三秒。
pub const HOLD: Duration = Duration::from_secs(3);
/// 计时与预约互不影响。预约已按时间排序，多个请求只占一个位置。
#[derive(Debug, Default)]
pub struct Presence {
    /// 进入提醒窗口的闹钟数量。
    pub upcoming: usize,
    /// 运行、暂停或完成反馈中的倒计时。
    pub timer: bool,
    /// 运行或暂停的秒表。
    pub watch: bool,
}
impl Presence {
    /// 点击、聚焦和组件状态分别保存，退出聚焦不恢复历史快照。
    pub fn visible(&self, page: Page, focus: Option<Page>) -> bool {
        let present = match page {
            Page::Weather | Page::Clock | Page::Calendar => true,
            Page::Alarm => self.upcoming > 0,
            Page::Watch => self.watch,
            Page::Timer => self.timer,
        };
        present && focus.is_none_or(|p| p == page)
    }
    /// 请求到期后指针仍悬停时保留，离开即可释放。
    pub fn retain(age: Option<Duration>, hovered: bool) -> bool {
        age.is_none_or(|a| a < HOLD || hovered)
    }
}
#[test]
fn release_is_independent() {
    let p = Presence {
        upcoming: 2,
        timer: true,
        watch: true,
    };
    assert!(!p.visible(Page::Alarm, Some(Page::Watch)));
    assert!(p.visible(Page::Alarm, None));
    assert!(!Presence::retain(Some(HOLD), false));
    assert!(Presence::retain(Some(HOLD), true));
}
