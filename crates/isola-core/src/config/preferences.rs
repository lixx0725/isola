//! 用户偏好的唯一默认值与校验入口。文件迁移由宿主负责。
use crate::config::Editor;
use crate::policy::{MotionMode, Privacy};
use serde::{Deserialize, Serialize};
/// 根 配置，缺省字段使用内置值。
#[derive(
    isola_macros::Settings,
    garde::Validate,
    Default,
    Clone,
    Debug,
    Deserialize,
    Serialize,
    PartialEq,
)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    /// 跨功能静默通知策略。
    #[setting(group)]
    #[garde(dive)]
    pub notification: NotificationSettings,
    /// 天气与位置偏好。
    #[setting(group)]
    #[garde(dive)]
    pub weather: crate::config::weather::WeatherSettings,
    /// 隐私模式，可选 standard、strict、full。
    #[setting(id=Privacy,title="隐私模式",editor=Editor::Choice(&["standard","strict","full"]))]
    #[garde(skip)]
    pub privacy: Privacy,
    /// 动态效果，可选 system、full、reduced。
    #[setting(id=Motion,title="动态效果",editor=Editor::Choice(&["system","full","reduced"]))]
    #[garde(skip)]
    pub motion: MotionMode,
    /// appearance 分组偏好。
    #[setting(group)]
    #[garde(dive)]
    pub appearance: Appearance,
    /// island 分组偏好。
    #[setting(group)]
    #[garde(dive)]
    pub island: IslandSettings,
    /// interaction 分组偏好。
    #[setting(group)]
    #[garde(dive)]
    pub interaction: InteractionSettings,
    /// animation 分组偏好。
    #[setting(group)]
    #[garde(dive)]
    pub animation: AnimationSettings,
    /// time 分组偏好。
    #[setting(group)]
    #[garde(dive)]
    pub time: TimeSettings,
    /// calendar 分组偏好。
    #[setting(group)]
    #[garde(dive)]
    pub calendar: CalendarSettings,
}
/// appearance 配置，缺省字段使用内置值。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Deserialize, Serialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "appearance")]
pub struct Appearance {
    /// 本机字体，找不到时使用系统字体。
    #[setting(id=AppearanceFontFamily,title="本机字体",editor=Editor::Text,alias="font.family")]
    #[garde(skip)]
    pub font_family: String,
    /// 常规字重（100–900）。
    #[setting(id=AppearanceFontWeight,title="常规字重",editor=Editor::Number(100,900,"weight"),alias="font.weight")]
    #[garde(range(min = 100, max = 900))]
    pub font_weight: u16,
    /// 文字缩放（0.8–1.2）。
    #[setting(id=AppearanceFontScale,title="文字缩放",editor=Editor::Float(0.8,1.2),alias="font.scale")]
    #[garde(range(min = 0.8, max = 1.2))]
    pub font_scale: f32,
    /// 窗口阴影。
    #[setting(id=AppearanceShadow,title="窗口阴影",editor=Editor::Switch)]
    #[garde(skip)]
    pub shadow: bool,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            font_family: "Maple Mono NF CN".into(),
            font_weight: 500,
            font_scale: 1.0,
            shadow: true,
        }
    }
}
/// island 配置，缺省字段使用内置值。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Deserialize, Serialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "island")]
pub struct IslandSettings {
    /// 距工作区顶部百分比（0–50）。
    #[setting(id=IslandTopPercent,title="距工作区顶部百分比",editor=Editor::Number(0,50,"percent"))]
    #[garde(range(max = 50))]
    pub top_percent: u16,
    /// 整体缩放（0.75–1.5）。
    #[setting(id=IslandScale,title="整体缩放",editor=Editor::Float(0.75,1.5))]
    #[garde(range(min = 0.75, max = 1.5))]
    pub scale: f32,
    /// 主岛能力顺序，缺项按默认顺序补在末尾。
    #[setting(id=IslandOrder,title="主岛能力顺序",editor=Editor::Order)]
    #[garde(skip)]
    pub order: Vec<String>,
}
impl Default for IslandSettings {
    fn default() -> Self {
        Self {
            top_percent: 7,
            scale: 1.0,
            order: vec!["weather".into(), "time".into(), "calendar".into()],
        }
    }
}
/// interaction 配置，缺省字段使用内置值。
#[derive(
    isola_macros::Settings,
    garde::Validate,
    Clone,
    Debug,
    Deserialize,
    Serialize,
    PartialEq,
    Copy,
    Eq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "interaction")]
pub struct InteractionSettings {
    /// 悬停预览。
    #[setting(id=InteractionHoverEnabled,title="悬停预览",editor=Editor::Switch,alias="hover.enabled")]
    #[garde(skip)]
    pub hover_enabled: bool,
    /// 悬停展开延迟，毫秒（0–2000）。
    #[setting(id=InteractionHoverDelayMs,title="悬停展开延迟，毫秒",editor=Editor::Number(0,2000,"ms"),alias="hover.delay")]
    #[garde(range(max = 2000))]
    pub hover_delay_ms: u16,
    /// 移出收起延迟，毫秒（0–1000）。
    #[setting(id=InteractionHoverLeaveMs,title="移出收起延迟，毫秒",editor=Editor::Number(0,1000,"ms"),alias="hover.leave")]
    #[garde(range(max = 1000))]
    pub hover_leave_ms: u16,
    /// 跨组件切换延迟，毫秒（0–1000）。
    #[setting(id=InteractionHoverSwitchMs,title="跨组件切换延迟，毫秒",editor=Editor::Number(0,1000,"ms"),alias="hover.switch")]
    #[garde(range(max = 1000))]
    pub hover_switch_ms: u16,
    /// 双击切换聚焦。
    #[setting(id=InteractionDoubleClickFocus,title="双击切换聚焦",editor=Editor::Switch,alias="focus.double")]
    #[garde(skip)]
    pub double_click_focus: bool,
}
impl Default for InteractionSettings {
    fn default() -> Self {
        Self {
            hover_enabled: true,
            hover_delay_ms: 320,
            hover_leave_ms: 140,
            hover_switch_ms: 100,
            double_click_focus: true,
        }
    }
}
/// animation 配置，缺省字段使用内置值。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Deserialize, Serialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "animation")]
pub struct AnimationSettings {
    /// 强调幅度百分比。
    #[setting(id=MotionIntensity,title="强调幅度百分比",editor=Editor::Number(0,150,"percent"))]
    #[garde(range(max = 150))]
    pub intensity: u16,
    /// 动画速度倍率（0.5–2.0）。
    #[setting(id=AnimationSpeed,title="动画速度倍率",editor=Editor::Float(0.5,2.0),alias="anim.speed")]
    #[garde(range(min = 0.5, max = 2.0))]
    pub speed: f32,
}
impl Default for AnimationSettings {
    fn default() -> Self {
        Self {
            intensity: 100,
            speed: 1.0,
        }
    }
}
/// time 配置，缺省字段使用内置值。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Deserialize, Serialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "time")]
pub struct TimeSettings {
    /// 启用时间。
    #[setting(id=TimeEnabled,title="启用时间",editor=Editor::Switch)]
    #[garde(skip)]
    pub enabled: bool,
    /// 时间组件上岛顺序。
    #[setting(id=TimeOrder,title="时间组件上岛顺序",editor=Editor::Order)]
    #[garde(skip)]
    pub order: Vec<String>,
    /// 可选的面板页签顺序。
    #[setting(id=TimeTabs,title="可选的面板页签顺序",editor=Editor::Order)]
    #[garde(skip)]
    pub tabs: Vec<String>,
    /// time.clock 分组偏好。
    #[setting(group)]
    #[garde(dive)]
    pub clock: ClockSettings,
    /// time.timer 分组偏好。
    #[setting(group)]
    #[garde(dive)]
    pub timer: TimerSettings,
    /// time.alarm 分组偏好。
    #[setting(group)]
    #[garde(dive)]
    pub alarm: AlarmSettings,
    /// time.watch 分组偏好。
    #[setting(group)]
    #[garde(dive)]
    pub watch: WatchSettings,
}
impl Default for TimeSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            order: vec![
                "clock".into(),
                "timer".into(),
                "watch".into(),
                "alarm".into(),
            ],
            tabs: vec![
                "clock".into(),
                "alarm".into(),
                "timer".into(),
                "watch".into(),
            ],
            clock: Default::default(),
            timer: Default::default(),
            alarm: Default::default(),
            watch: Default::default(),
        }
    }
}
/// time.clock 配置，缺省字段使用内置值。
#[derive(
    isola_macros::Settings,
    garde::Validate,
    Clone,
    Debug,
    Deserialize,
    Serialize,
    PartialEq,
    Copy,
    Eq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "time.clock")]
pub struct ClockSettings {
    /// 常驻时钟。
    #[setting(id=ClockVisible,title="常驻时钟",editor=Editor::Switch)]
    #[garde(skip)]
    pub visible: bool,
    /// 显示毫秒。
    #[setting(id=ClockMilliseconds,title="显示毫秒",editor=Editor::Switch,alias="clock.ms",quick)]
    #[garde(skip)]
    pub milliseconds: bool,
}
impl Default for ClockSettings {
    fn default() -> Self {
        Self {
            visible: true,
            milliseconds: false,
        }
    }
}
/// time.timer 配置，缺省字段使用内置值。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Deserialize, Serialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "time.timer")]
pub struct TimerSettings {
    /// 倒计时完成动画。
    #[setting(id=TimerEffect,title="倒计时完成动画",editor=Editor::Choice(&["off","wiggle","ring","shake","pop","pulse"]))]
    #[garde(skip)]
    pub motion: crate::reminder::Effect,
    /// 启用倒计时。
    #[setting(id=TimerEnabled,title="启用倒计时",editor=Editor::Switch)]
    #[garde(skip)]
    pub enabled: bool,
    /// 允许悬停预览。
    #[setting(id=TimerPreview,title="允许悬停预览",editor=Editor::Switch)]
    #[garde(skip)]
    pub preview: bool,
    /// 快捷时长，秒，1 至 4 个不同值，范围 1–359999。
    #[setting(id=TimerPresets,title="快捷时长，秒",editor=Editor::Presets,alias="timer.presets")]
    #[garde(skip)]
    pub presets: Vec<u32>,
    /// 完成停留毫秒数（500–30000）。
    #[setting(id=TimerCompletionHoldMs,title="完成停留毫秒数",editor=Editor::Number(500,30000,"ms"))]
    #[garde(range(min = 500, max = 30000))]
    pub completion_hold_ms: u16,
    /// 兼容旧文件的上次倒计时（1–359999）。
    #[setting(id=TimerLastSeconds,title="兼容旧文件的上次倒计时",editor=Editor::Number(1,359999,"seconds"),internal)]
    #[garde(range(min = 1, max = 359999))]
    pub last_seconds: u32,
}
impl Default for TimerSettings {
    fn default() -> Self {
        Self {
            motion: crate::reminder::Effect::Pop,
            enabled: true,
            preview: true,
            presets: vec![60, 300, 600, 1500],
            completion_hold_ms: 3000,
            last_seconds: 300,
        }
    }
}
/// time.alarm 配置，缺省字段使用内置值。
#[derive(
    isola_macros::Settings,
    garde::Validate,
    Clone,
    Debug,
    Deserialize,
    Serialize,
    PartialEq,
    Copy,
    Eq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "time.alarm")]
pub struct AlarmSettings {
    /// 闹钟预告动画。
    #[setting(id=AdvanceEffect,title="闹钟预告动画",editor=Editor::Choice(&["off","wiggle","ring","shake","pop","pulse"]))]
    #[garde(skip)]
    pub preview_motion: crate::reminder::Effect,
    /// 闹钟到点动画。
    #[setting(id=AlarmEffect,title="闹钟到点动画",editor=Editor::Choice(&["off","wiggle","ring","shake","pop","pulse"]))]
    #[garde(skip)]
    pub motion: crate::reminder::Effect,
    /// 标记秒数。
    #[setting(id=AlarmMarkerSeconds,title="标记秒数",editor=Editor::Number(0,600,"s"))]
    #[garde(range(max = 600))]
    pub marker_seconds: u16,
    /// 接管秒数。
    #[setting(id=AlarmTakeoverSeconds,title="接管秒数",editor=Editor::Number(3,120,"s"))]
    #[garde(range(min = 3, max = 120))]
    pub takeover_seconds: u16,
    /// 闹钟必须手动确认。
    #[setting(id=AlarmRequireAck,title="闹钟必须手动确认",editor=Editor::Switch)]
    #[garde(skip)]
    pub require_ack: bool,
    /// 启用闹钟。
    #[setting(id=AlarmEnabled,title="启用闹钟",editor=Editor::Switch)]
    #[garde(skip)]
    pub enabled: bool,
    /// 允许悬停预览。
    #[setting(id=AlarmPreview,title="允许悬停预览",editor=Editor::Switch)]
    #[garde(skip)]
    pub preview: bool,
    /// 提前显示分钟数（0–1440）。
    #[setting(id=AlarmAdvanceMinutes,title="提前显示分钟数",editor=Editor::Number(0,1440,"minutes"),alias="alarm.advance")]
    #[garde(range(max = 1440))]
    pub advance_minutes: u16,
    /// 稍后提醒分钟数（1–1440）。
    #[setting(id=AlarmSnoozeMinutes,title="稍后提醒分钟数",editor=Editor::Number(1,1440,"minutes"),alias="alarm.snooze")]
    #[garde(range(min = 1, max = 1440))]
    pub snooze_minutes: u16,
}
impl Default for AlarmSettings {
    fn default() -> Self {
        Self {
            preview_motion: crate::reminder::Effect::Wiggle,
            motion: crate::reminder::Effect::Ring,
            marker_seconds: 60,
            takeover_seconds: 12,
            require_ack: false,
            enabled: true,
            preview: true,
            advance_minutes: 5,
            snooze_minutes: 10,
        }
    }
}
/// time.watch 配置，缺省字段使用内置值。
#[derive(
    isola_macros::Settings,
    garde::Validate,
    Clone,
    Debug,
    Deserialize,
    Serialize,
    PartialEq,
    Copy,
    Eq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "time.watch")]
pub struct WatchSettings {
    /// 启用秒表。
    #[setting(id=WatchEnabled,title="启用秒表",editor=Editor::Switch)]
    #[garde(skip)]
    pub enabled: bool,
    /// 允许悬停预览。
    #[setting(id=WatchPreview,title="允许悬停预览",editor=Editor::Switch)]
    #[garde(skip)]
    pub preview: bool,
}
impl Default for WatchSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            preview: true,
        }
    }
}
/// calendar 配置，缺省字段使用内置值。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Deserialize, Serialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "calendar")]
pub struct CalendarSettings {
    /// 生日提醒动画。
    #[setting(id=CalendarEffect,title="生日提醒动画",editor=Editor::Choice(&["off","wiggle","ring","shake","pop","pulse"]))]
    #[garde(skip)]
    pub motion: crate::reminder::Effect,
    /// 启用日历。
    #[setting(id=CalendarEnabled,title="启用日历",editor=Editor::Switch)]
    #[garde(skip)]
    pub enabled: bool,
    /// 显示日期。
    #[setting(id=CalendarVisible,title="显示日期",editor=Editor::Switch,alias="cal.visible")]
    #[garde(skip)]
    pub visible: bool,
    /// 允许悬停预览。
    #[setting(id=CalendarPreview,title="允许悬停预览",editor=Editor::Switch)]
    #[garde(skip)]
    pub preview: bool,
    /// 可选公历生日。
    #[serde(skip_serializing_if = "Option::is_none")]
    #[setting(id=CalendarBirthday,title="可选公历生日",editor=Editor::Date,alias="cal.birth",sensitive)]
    #[garde(skip)]
    pub birthday: Option<crate::calendar::Birthday>,
    /// 生日当天提醒。
    #[setting(id=CalendarBirthdayReminder,title="生日当天提醒",editor=Editor::Switch)]
    #[garde(skip)]
    pub birthday_reminder: bool,
    /// 生日倒计时天数，零表示关闭（0–31）。
    #[setting(id=CalendarBirthdayCountdownDays,title="生日倒计时天数",editor=Editor::Number(0,31,"days"))]
    #[garde(range(max = 31))]
    pub birthday_countdown_days: u16,
    /// 假期倒计时天数，零表示关闭（0–31）。
    #[setting(id=CalendarHolidayCountdownDays,title="假期倒计时天数",editor=Editor::Number(0,31,"days"))]
    #[garde(range(max = 31))]
    pub holiday_countdown_days: u16,
    /// 复制公历格式。
    #[setting(id=CalendarCopyFormat,title="复制公历格式",editor=Editor::Text,alias="cal.copy")]
    #[garde(skip)]
    pub copy_format: String,
}
impl Default for CalendarSettings {
    fn default() -> Self {
        Self {
            motion: crate::reminder::Effect::Pulse,
            enabled: true,
            visible: true,
            preview: true,
            birthday: None,
            birthday_reminder: true,
            birthday_countdown_days: 7,
            holiday_countdown_days: 7,
            copy_format: "%Y-%m-%d".into(),
        }
    }
}

impl AlarmSettings {
    /// 调度器使用秒数。
    pub fn lead_seconds(self) -> i64 {
        i64::from(self.advance_minutes) * 60
    }
}
impl TimerSettings {
    /// 展示停留时长独立于动画倍速。
    pub fn hold(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.completion_hold_ms.into())
    }
}

/// 通知策略，用户主动悬停不受此开关影响。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Deserialize, Serialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "notification")]
pub struct NotificationSettings {
    /// 操作失败动画。
    #[setting(id=FailureEffect,title="操作失败动画",editor=Editor::Choice(&["off","wiggle","ring","shake","pop","pulse"]))]
    #[garde(skip)]
    pub failure_motion: crate::reminder::Effect,
    /// 同级动效冷却毫秒。
    #[setting(id=NoticeCooldownMs,title="同级动效冷却毫秒",editor=Editor::Number(0,10000,"ms"))]
    #[garde(range(max = 10000))]
    pub cooldown_ms: u16,
    /// 横幅停留毫秒。
    #[setting(id=NoticeDurationMs,title="横幅停留毫秒",editor=Editor::Number(1000,30000,"ms"))]
    #[garde(range(min = 1000, max = 30000))]
    pub duration_ms: u16,
    /// 手动免打扰。
    #[setting(id=NoticeQuiet,title="手动免打扰",editor=Editor::Switch)]
    #[garde(skip)]
    pub quiet: bool,
    /// 允许强调动效。
    #[setting(id=NoticeMotion,title="允许强调动效",editor=Editor::Switch)]
    #[garde(skip)]
    pub motion: bool,
    /// 允许主动通知。
    #[setting(id=NoticeEnabled,title="允许主动通知",editor=Editor::Switch)]
    #[garde(skip)]
    pub enabled: bool,
}
impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            failure_motion: crate::reminder::Effect::Shake,
            cooldown_ms: 1200,
            duration_ms: 5000,
            quiet: false,
            motion: true,
            enabled: true,
        }
    }
}
