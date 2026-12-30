//! 外观、预览和动效的持久设置，独立于 Windows 渲染。
use isola_core::settings::Editor;
use serde::{Deserialize, Serialize};
/// 字体分组与未来阴影等外观设置独立。
#[derive(
    Clone, Debug, PartialEq, Deserialize, Serialize, garde::Validate, isola_macros::Settings,
)]
#[settings(path = "appearance")]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    /// 只关闭进度绘制，不影响后台任务。
    #[setting(cli,title="整岛进度",editor=Editor::Toggle)]
    #[garde(skip)]
    pub progress: bool,
    /// 使用本机字体。
    #[setting(group)]
    #[garde(dive)]
    pub font: Font,
}
/// 可编辑的字体信息。
#[derive(
    Clone, Debug, PartialEq, Deserialize, Serialize, garde::Validate, isola_macros::Settings,
)]
#[settings(path = "appearance.font")]
#[serde(default, deny_unknown_fields)]
pub struct Font {
    /// 系统字体族名。拒绝空白和控制字符。
    #[setting(cli,alias="font.family",title="字体",editor=Editor::Text)]
    #[garde(length(chars, min = 1, max = 96))]
    pub family: String,
}
impl Default for Font {
    fn default() -> Self {
        Self {
            family: "Maple Mono NF CN".into(),
        }
    }
}

use isola_macros::{SettingValue, Settings};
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
/// 时长的统一文本格式，TOML 和设置描述访问器共用。
mod interval {
    use super::*;
    /// 写入整毫秒，避免浮点舍入。
    pub fn serialize<S: serde::Serializer>(v: &Duration, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{}ms", v.as_millis()))
    }
    /// 拒绝无法无损转换成毫秒的输入。
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Duration, D::Error> {
        let raw = String::deserialize(d)?;
        parse(&raw).ok_or_else(|| {
            serde::de::Error::custom("Expected 1ms to 60s with millisecond precision")
        })
    }
    /// 限制预览延迟，防止零延迟误触和异常长的悬停等待。
    pub fn parse(raw: &str) -> Option<Duration> {
        let v = Duration::try_from(raw.parse::<jiff::SignedDuration>().ok()?).ok()?;
        (v <= Duration::from_secs(60) && !v.is_zero() && v.subsec_nanos().is_multiple_of(1_000_000))
            .then_some(v)
    }
}

/// 聚焦只影响展示范围，不变更组件生命周期。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Settings)]
#[settings(path = "focus")]
#[serde(default, deny_unknown_fields)]
pub struct Focus {
    /// 双击支持聚焦的岛内读数可进入或退出聚焦。
    #[setting(cli,title="双击聚焦",editor=Editor::Toggle)]
    pub enabled: bool,
}
impl Default for Focus {
    fn default() -> Self {
        Self { enabled: true }
    }
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            progress: true,
            font: Font::default(),
        }
    }
}
