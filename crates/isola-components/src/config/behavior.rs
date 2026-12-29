//! 岛级设置。预留能力可以先持久化，消费时再按全局策略裁决。
use super::Editor;
use isola_macros::{SettingValue, Settings};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// 全局动效上限。
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize, SettingValue)]
#[serde(rename_all = "lowercase")]
pub enum MotionMode {
    /// 跟随系统
    #[default]
    System,
    /// 完整动效
    Full,
    /// 减少动效
    Reduced,
    /// 关闭动效
    Off,
}
/// 动效分组。
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize, Settings)]
#[settings(path = "motion")]
#[serde(default, deny_unknown_fields)]
pub struct Motion {
    /// 控制所有组件允许使用的动效。
    #[setting(cli,title="动效模式",editor=Editor::Choice(MotionMode::OPTIONS))]
    pub mode: MotionMode,
}
/// 整岛抖动强度。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, SettingValue)]
#[serde(rename_all = "lowercase")]
pub enum Shake {
    /// 关闭
    Off,
    /// 开启，强度 1 到 5
    On(usize),
}
/// 通知默认策略。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Settings)]
#[settings(path = "notification")]
#[serde(default, deny_unknown_fields)]
pub struct Notification {
    /// 是否接收静默提醒。
    #[setting(cli,title="启用通知",editor=Editor::Toggle)]
    pub enabled: bool,
    /// 重要提醒的抖动强度，允许 1 到 5。
    #[setting(cli,title="整岛抖动",editor=Editor::Choice(Shake::OPTIONS))]
    pub shake: Shake,
}
impl Default for Notification {
    fn default() -> Self {
        Self {
            enabled: true,
            shake: Shake::On(2),
        }
    }
}
/// 预览设置。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Settings)]
#[settings(path = "preview")]
#[serde(default, deny_unknown_fields)]
pub struct Preview {
    /// 允许组件提供悬停预览。
    #[setting(cli,title="悬停预览",editor=Editor::Toggle)]
    pub enabled: bool,
    /// 从悬停到打开预览的等待时长。
    #[setting(cli,title="预览延迟",editor=Editor::Duration)]
    pub delay: Delay,
    /// 鼠标离开到关闭预览的等待时长。
    #[setting(cli,title="收起延迟",editor=Editor::Duration)]
    pub dismiss_delay: Delay,
}
impl Default for Preview {
    fn default() -> Self {
        Self {
            enabled: true,
            delay: Delay(Duration::from_millis(260)),
            dismiss_delay: Delay(Duration::from_millis(180)),
        }
    }
}
/// 设计约定：持久化和注册表必须走相同的文本编解码，避免 JSON 绕开时长约束。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Delay(#[serde(with = "interval")] Duration);
impl Delay {
    /// 已校验的非零时长。
    pub fn get(self) -> Duration {
        self.0
    }
}
mod interval {
    use super::*;
    pub fn serialize<S: serde::Serializer>(v: &Duration, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{}ms", v.as_millis()))
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Duration, D::Error> {
        let raw = String::deserialize(d)?;
        parse(&raw).ok_or_else(|| {
            serde::de::Error::custom("Expected 1ms to 60s with millisecond precision")
        })
    }
    pub fn parse(raw: &str) -> Option<Duration> {
        let v = Duration::try_from(raw.parse::<jiff::SignedDuration>().ok()?).ok()?;
        (v <= Duration::from_secs(60) && !v.is_zero() && v.subsec_nanos().is_multiple_of(1_000_000))
            .then_some(v)
    }
}

impl super::Preferences {
    /// 来源先选择等级，全局开关和减少动态效果始终具有最终约束权。
    pub fn notice_policy(
        &self,
        level: isola_runtime::notice::Level,
    ) -> isola_runtime::notice::Policy {
        let strength = match (self.motion.mode, self.notification.shake) {
            (MotionMode::Off | MotionMode::Reduced, _) | (_, Shake::Off) => 0,
            (_, Shake::On(v)) => v.min(5) as u8,
        };
        isola_runtime::notice::Policy {
            enabled: self.notification.enabled,
            level,
            strength,
        }
    }
}
