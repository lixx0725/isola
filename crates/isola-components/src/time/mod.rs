//! 时间组件只消费共享时间服务，不拥有系统时钟。
mod config;
pub mod features;
pub use config::Time;
pub use config::{Alarm as AlarmPreferences, Tab, seconds};
mod readout;
pub use readout::Readout;
#[cfg(windows)]
pub(crate) mod view;

/// 设计约定：页签本身可见时，倒计时完成后继续显示编辑器。
/// 仅由运行任务临时提供的页在任务结束后关闭，不跳转到无关的时钟页。
#[cfg(any(test, windows))]
fn page_available(page: Tab, tabs: &[Tab], timer_active: bool) -> bool {
    tabs.contains(&page) || (page == Tab::Timer && timer_active)
}

#[test]
fn panel_does_not_depend_on_the_clicked_slot() {
    let tabs = [Tab::Clock, Tab::Timer];
    assert!(page_available(Tab::Timer, &tabs, false));
    assert!(page_available(Tab::Timer, &[], true));
    assert!(!page_available(Tab::Timer, &[Tab::Clock], false));
    assert!(!page_available(Tab::Clock, &[], true));
}

#[test]
fn custom_tab_order_filters_disabled_tools() {
    let mut p = Time::default();
    assert_eq!(
        p.pages().collect::<Vec<_>>(),
        [Tab::Clock, Tab::Alarm, Tab::Timer, Tab::Stopwatch]
    );
    p.tabs.reverse();
    p.alarm.enabled = false;
    assert_eq!(
        p.pages().collect::<Vec<_>>(),
        [Tab::Stopwatch, Tab::Timer, Tab::Clock]
    );
}
