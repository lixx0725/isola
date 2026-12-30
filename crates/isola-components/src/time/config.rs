//! 时间组件配置与快捷入口。
use isola_core::settings::Editor;
use serde::{Deserialize, Serialize};
/// 关闭组件和隐藏窗口是独立操作。
#[derive(
    Clone, Debug, PartialEq, Deserialize, Serialize, garde::Validate, isola_macros::Settings,
)]
#[settings(path = "time")]
#[serde(default, deny_unknown_fields)]
pub struct Time {
    /// 禁用时释放界面刷新任务。
    #[setting(cli,title="时间组件",editor=Editor::Toggle)]
    #[garde(skip)]
    pub enabled: bool,
    /// 常驻读数始终含秒，开启后额外绘制三位毫秒。
    #[setting(cli,title="显示毫秒",alias="time.ms",editor=Editor::Toggle,quick)]
    #[garde(skip)]
    pub milliseconds: bool,
    /// 页签顺序。移除入口不会终止后台任务。
    #[setting(cli,title="显示页签",editor=Editor::List)]
    #[garde(skip)]
    pub tabs: Vec<Tab>,
    /// 时钟详情。
    #[setting(group)]
    #[garde(skip)]
    pub clock: Clock,
    /// 秒表开关。
    #[setting(group)]
    #[garde(skip)]
    pub stopwatch: Stopwatch,
    /// 闹钟开关。
    #[setting(group)]
    #[garde(skip)]
    pub alarm: Alarm,
    /// 内存倒计时。
    #[setting(group)]
    #[garde(skip)]
    pub timer: Timer,
}
impl Default for Time {
    fn default() -> Self {
        Self {
            enabled: true,
            milliseconds: false,
            tabs: vec![Tab::Clock, Tab::Alarm, Tab::Timer, Tab::Stopwatch],
            clock: Clock::default(),
            stopwatch: Default::default(),
            alarm: Default::default(),
            timer: Timer::default(),
        }
    }
}

use isola_core::settings::{Code, Issue};
use isola_runtime::{config::Shake, notice::Level};
use std::time::Duration;

/// 仅表示可导航的页面，永久读数不依赖这里的任何成员。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    /// 时钟详情。
    Clock,
    /// 秒表。
    Stopwatch,
    /// 闹钟。
    Alarm,
    /// 倒计时操作。
    Timer,
}
/// 时钟详情的独立开关。
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, isola_macros::Settings)]
#[settings(path = "time.clock")]
#[serde(default, deny_unknown_fields)]
pub struct Clock {
    /// 关闭详情不影响常驻读数和毫秒偏好。
    #[setting(cli,title="时钟详情",editor=Editor::Toggle)]
    pub enabled: bool,
}
impl Default for Clock {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// 只保存偏好，运行状态随进程释放。
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, isola_macros::Settings)]
#[settings(path = "time.timer")]
#[serde(default, deny_unknown_fields)]
pub struct Timer {
    /// 禁用时立即取消任务并释放临时读数。
    #[setting(cli,title="启用倒计时",editor=Editor::Toggle)]
    pub enabled: bool,
    /// 新会话初始时长，支持 1s 到 99h59m59s 的整秒值。
    #[setting(cli,title="初始时长",editor=Editor::Text)]
    pub default: String,
    /// 最多六个不同的整秒时长，用空格分隔。
    #[setting(cli,title="快捷时长",editor=Editor::List)]
    pub presets: Vec<String>,
    /// 倒计时结束后的静默提示。
    #[setting(group)]
    pub notification: Completion,
}
impl Default for Timer {
    fn default() -> Self {
        Self {
            enabled: true,
            default: "5m".into(),
            presets: ["1m", "5m", "10m", "25m"].map(String::from).to_vec(),
            notification: Completion::default(),
        }
    }
}
/// 来源策略。最终可见性与强度受全局偏好约束。
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, isola_macros::Settings)]
#[settings(path = "time.timer.notification")]
#[serde(default, deny_unknown_fields)]
pub struct Completion {
    /// 允许短暂展示已完成。
    #[setting(cli,title="完成提示",editor=Editor::Toggle)]
    pub enabled: bool,
    /// 提醒优先级，静默级别不展示。
    #[setting(cli,title="提醒等级",editor=Editor::Choice(Level::OPTIONS))]
    pub level: Level,
    /// 完成提示停留的真实时长，1 到 60 秒。
    #[setting(cli,title="停留时长",editor=Editor::Text)]
    pub duration: String,
    /// 整岛抖动强度，受全局上限约束。
    #[setting(cli,title="完成抖动",editor=Editor::Choice(Shake::OPTIONS))]
    pub shake: Shake,
}
impl Default for Completion {
    fn default() -> Self {
        Self {
            enabled: true,
            level: Level::Normal,
            duration: "5s".into(),
            shake: Shake::On(2),
        }
    }
}
/// 两位小时输入无法无损表达更大的时长。
pub fn seconds(raw: &str) -> Option<u64> {
    let d = Duration::try_from(raw.parse::<jiff::SignedDuration>().ok()?).ok()?;
    (d.subsec_nanos() == 0 && (1..360000).contains(&d.as_secs())).then_some(d.as_secs())
}
impl Completion {
    /// 已通过配置校验后使用，防止无效偏好引起超长驻留。
    pub fn lifetime(&self) -> Duration {
        Duration::from_secs(seconds(&self.duration).unwrap_or(5).min(60))
    }
}
impl Time {
    /// 按配置顺序返回有效页签。没有页面时仍可读时间。
    pub fn pages(&self) -> impl Iterator<Item = Tab> + '_ {
        self.tabs.iter().copied().filter(|t| match t {
            Tab::Clock => self.clock.enabled,
            Tab::Stopwatch => self.stopwatch.enabled,
            Tab::Alarm => self.alarm.enabled,
            Tab::Timer => self.timer.enabled,
        })
    }
    /// 配置文件、命令行和未来设置窗口共用相同约束。
    pub fn issues(&self) -> Vec<Issue> {
        let mut errors = vec![];
        let mut reject = |id| {
            errors.push(Issue {
                id,
                code: Code::InvalidValue,
            })
        };
        if self
            .tabs
            .iter()
            .enumerate()
            .any(|(i, t)| self.tabs[..i].contains(t))
        {
            reject(Self::TABS);
        }
        if self.alarm.shake_ms().is_none() {
            reject(Alarm::SHAKE_DURATION);
        }
        if !matches!(seconds(&self.alarm.focus_duration), Some(1..=120)) {
            reject(Alarm::FOCUS_DURATION);
        }
        if !matches!(seconds(&self.alarm.compact_duration), Some(1..=3600)) {
            reject(Alarm::COMPACT_DURATION);
        }
        if !matches!(seconds(&self.alarm.snooze), Some(1..=3600)) {
            reject(Alarm::SNOOZE);
        }
        if !matches!(seconds(&self.alarm.shake_interval), Some(1..=60)) {
            reject(Alarm::SHAKE_INTERVAL);
        }
        if self.alarm.advance != "0s" && !matches!(seconds(&self.alarm.advance), Some(1..=3600)) {
            reject(Alarm::ADVANCE);
        }
        if seconds(&self.timer.default).is_none() {
            reject(Timer::DEFAULT);
        }
        let mut seen = Vec::new();
        if self.timer.presets.len() > 6
            || self.timer.presets.iter().any(|s| {
                let Some(n) = seconds(s) else { return true };
                if seen.contains(&n) {
                    return true;
                }
                seen.push(n);
                false
            })
        {
            reject(Timer::PRESETS);
        }
        let n = &self.timer.notification;
        if !matches!(seconds(&n.duration), Some(1..=60)) {
            reject(Completion::DURATION);
        }
        if let Shake::On(v) = n.shake
            && !Shake::strength().accepts(v)
        {
            reject(Completion::SHAKE);
        }
        errors
    }
}

/// 闹钟的启停独立于页签排序。
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, isola_macros::Settings)]
#[settings(path = "time.alarm")]
#[serde(default, deny_unknown_fields)]
pub struct Alarm {
    /// 整岛震动持续时间。支持 200ms 到 1200ms。
    #[setting(cli,title="闹钟震动时长",editor=Editor::Text)]
    pub shake_duration: String,
    /// 每批提醒是否在独占期间追加一次震动。
    #[setting(cli,title="闹钟补震一次",editor=Editor::Toggle)]
    pub repeat_shake: bool,
    /// 独占提醒时长，使用真实时间。
    #[setting(cli,title="独占提醒时长",editor=Editor::Text)]
    pub focus_duration: String,
    /// 收起前停留，使用真实时间。
    #[setting(cli,title="收起前停留",editor=Editor::Text)]
    pub compact_duration: String,
    /// 稍后提醒间隔，使用真实时间。
    #[setting(cli,title="稍后提醒间隔",editor=Editor::Text)]
    pub snooze: String,
    /// 再次震动间隔，使用真实时间。
    #[setting(cli,title="再次震动间隔",editor=Editor::Text)]
    pub shake_interval: String,

    /// 到点前显示附属预告，0s 关闭。
    #[setting(cli,title="提前预告",editor=Editor::Text)]
    pub advance: String,
    /// 启用闹钟。
    #[setting(cli,title="启用闹钟",editor=Editor::Toggle)]
    pub enabled: bool,
}
impl Alarm {
    /// 限制持续时间，避免矫正无效配置时遗漏定时器。
    pub fn shake_ms(&self) -> Option<u64> {
        let d =
            Duration::try_from(self.shake_duration.parse::<jiff::SignedDuration>().ok()?).ok()?;
        (d.subsec_nanos().is_multiple_of(1_000_000) && (200..=1200).contains(&d.as_millis()))
            .then_some(d.as_millis() as u64)
    }
}
impl Default for Alarm {
    fn default() -> Self {
        Self {
            enabled: true,
            advance: "5m".into(),
            shake_duration: "600ms".into(),
            repeat_shake: true,
            focus_duration: "15s".into(),
            compact_duration: "60s".into(),
            snooze: "5m".into(),
            shake_interval: "5s".into(),
        }
    }
}

/// 秒表的启停独立于页签排序。
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, isola_macros::Settings)]
#[settings(path = "time.stopwatch")]
#[serde(default, deny_unknown_fields)]
pub struct Stopwatch {
    /// 启用秒表。
    #[setting(cli,title="启用秒表",editor=Editor::Toggle)]
    pub enabled: bool,
}
impl Default for Stopwatch {
    fn default() -> Self {
        Self { enabled: true }
    }
}
#[test]
fn advance_is_bounded_and_optional() {
    let mut t = Time::default();
    for (s, valid) in [
        ("0s", true),
        ("5m", true),
        ("1h", true),
        ("61m", false),
        ("0.5s", false),
        ("-1m", false),
    ] {
        t.alarm.advance = s.into();
        assert_eq!(t.issues().is_empty(), valid, "{s}");
    }
}
