//! 内置能力的静态注册表。稳定键用于组件身份，数组位置只用于当前布局。
use crate::interaction::Page;

/// 可选的悬停内容，未注册时只高亮。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preview {
    /// 最重要的一条天气摘要。
    Weather,
    /// 最近的计划与剩余时间。
    Alarms,
    /// 当前倒计时的操作。
    Timer,
    /// 当前秒表的操作。
    Watch,
    /// 农历和当天摘要。
    Date,
}

/// 聚焦资格与是否提供预览相互独立。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// 不提供聚焦。
    Never,
    /// 常驻读数始终可以聚焦。
    Always,
    /// 只允许正在运行或暂停的任务。
    Active,
}

/// 每个内置子功能只登记一次，视图按注册顺序生成页脚。
pub struct Widget {
    /// 页面和主岛交互使用的类型化标识。
    pub page: Page,
    /// 不依赖标题和页签位置的固定键。
    pub key: &'static str,
    /// 中文页签。
    pub title: &'static str,
    /// 悬停内容类型。
    pub preview: Option<Preview>,
    /// 双击聚焦规则。
    pub focus: Focus,
}

/// 主岛读数注册表。
pub const WIDGETS: [Widget; 6] = [
    Widget {
        page: Page::Clock,
        key: "time.clock",
        title: "时钟",
        preview: None,
        focus: Focus::Always,
    },
    Widget {
        page: Page::Alarm,
        key: "time.alarm",
        title: "闹钟",
        preview: Some(Preview::Alarms),
        focus: Focus::Never,
    },
    Widget {
        page: Page::Timer,
        key: "time.timer",
        title: "倒计时",
        preview: Some(Preview::Timer),
        focus: Focus::Active,
    },
    Widget {
        page: Page::Watch,
        key: "time.watch",
        title: "秒表",
        preview: Some(Preview::Watch),
        focus: Focus::Active,
    },
    Widget {
        page: Page::Calendar,
        key: "calendar.date",
        title: "日历",
        preview: Some(Preview::Date),
        focus: Focus::Never,
    },
    Widget {
        page: Page::Weather,
        key: "weather.current",
        title: "天气",
        preview: Some(Preview::Weather),
        focus: Focus::Never,
    },
];
/// 同一能力内的标签，不包含独立日历。
pub const TIME: &[Widget] = WIDGETS.split_at(4).0;
impl Page {
    /// 按身份寻找位置，枚举声明顺序不参与计算。
    pub fn index(self) -> usize {
        WIDGETS
            .iter()
            .position(|w| w.page == self)
            .expect("registered time page")
    }
    /// 读取静态注册项。
    pub fn widget(self) -> &'static Widget {
        &WIDGETS[self.index()]
    }
    /// 活动状态由业务快照提供。
    pub fn can_focus(self, active: bool) -> bool {
        match self.widget().focus {
            Focus::Always => true,
            Focus::Never => false,
            Focus::Active => active,
        }
    }
}
#[test]
fn unique_registration_and_independent_capabilities() {
    for (index, w) in WIDGETS.iter().enumerate() {
        assert_eq!(w.page.index(), index);
        assert!(WIDGETS[..index].iter().all(|other| other.key != w.key));
    }
    assert!(Page::Clock.can_focus(false));
    assert!(Page::Clock.widget().preview.is_none());
    assert!(!Page::Alarm.can_focus(true));
    assert!(Page::Alarm.widget().preview.is_some());
    assert!(!Page::Watch.can_focus(false));
    assert!(Page::Timer.can_focus(true));
}

/// 仅在快照变化时解析标识，未指定的项按默认顺序补全。
pub struct Layout {
    /// 上岛顺序，任务是否活动另由驻留规则判断。
    pub bar: Vec<Page>,
    /// 页脚顺序，不影响页面身份。
    pub tabs: Vec<Page>,
}
impl Layout {
    /// 两层顺序独立，日历不会进入时间页脚。
    pub fn new(p: &crate::Preferences) -> Self {
        let defaults = crate::Preferences::default();
        let pages = |order: &[String], fallback: &[String]| {
            let mut result = Vec::with_capacity(TIME.len());
            for key in order.iter().chain(fallback) {
                if let Some(w) = TIME
                    .iter()
                    .find(|w| w.key.strip_prefix("time.") == Some(key.as_str()))
                    && !result.contains(&w.page)
                {
                    result.push(w.page);
                }
            }
            result
        };
        let time = pages(&p.time.order, &defaults.time.order);
        let mut bar = Vec::with_capacity(WIDGETS.len());
        for key in p.island.order.iter().chain(&defaults.island.order) {
            match key.as_str() {
                "time" if !bar.contains(&Page::Clock) => bar.extend_from_slice(&time),
                "calendar" if !bar.contains(&Page::Calendar) => bar.push(Page::Calendar),
                "weather" if !bar.contains(&Page::Weather) => bar.push(Page::Weather),
                _ => {}
            }
        }
        Self {
            bar,
            tabs: pages(&p.time.tabs, &defaults.time.tabs),
        }
    }
}
#[test]
fn independent_order_and_defaults() {
    let mut p = crate::Preferences::default();
    p.island.order = vec!["calendar".into()];
    p.time.order = vec!["timer".into()];
    let layout = Layout::new(&p);
    assert_eq!(
        layout.bar,
        [
            Page::Calendar,
            Page::Weather,
            Page::Timer,
            Page::Clock,
            Page::Watch,
            Page::Alarm
        ]
    );
    assert_eq!(
        layout.tabs,
        [Page::Clock, Page::Alarm, Page::Timer, Page::Watch]
    );
}
