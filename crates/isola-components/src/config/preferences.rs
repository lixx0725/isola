//! 用户设置的默认值与字段注解。缺失字段按当前版本补齐。
use super::Editor;
use serde::{Deserialize, Serialize};

/// 持久设置快照，不包含运行中的任务或凭据。
#[derive(
    Clone,
    Default,
    Debug,
    PartialEq,
    Deserialize,
    Serialize,
    garde::Validate,
    isola_macros::Settings,
)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    /// 系统服务。
    #[setting(group)]
    #[garde(skip)]
    pub system: System,
    /// 公共动效。
    #[setting(group)]
    #[garde(skip)]
    pub motion: super::Motion,
    /// 静默通知。
    #[setting(group)]
    #[garde(skip)]
    pub notification: super::Notification,
    /// 公共预览。
    #[setting(group)]
    #[garde(skip)]
    pub preview: super::Preview,
    /// 时间组件。
    #[setting(group)]
    #[garde(dive)]
    pub time: Time,
    /// 主岛外观。
    #[setting(group)]
    #[garde(dive)]
    pub appearance: Appearance,
}
use crate::time::Time;
/// 字体分组与未来阴影等外观设置独立。
#[derive(
    Clone,
    Default,
    Debug,
    PartialEq,
    Deserialize,
    Serialize,
    garde::Validate,
    isola_macros::Settings,
)]
#[settings(path = "appearance")]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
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

/// 系统级设置不依赖任何展示组件。
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize, isola_macros::Settings)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "system")]
pub struct System {
    /// 公共时间服务。
    #[setting(group)]
    pub time: ClockConfig,
}
/// 时间服务输入。业务组件按需转换到外部数据所在地时区。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, isola_macros::Settings)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "system.time")]
pub struct ClockConfig {
    /// system 跟随系统，或输入 IANA 名称，例如 Asia/Shanghai。
    #[setting(cli,title="时区",alias="tz",editor=Editor::Text)]
    pub timezone: String,
}
impl Default for ClockConfig {
    fn default() -> Self {
        Self {
            timezone: "system".into(),
        }
    }
}
impl ClockConfig {
    /// None 表示跟随系统。只在设置提交与模拟入口解析时区名。
    pub fn zone(&self) -> Result<Option<jiff::tz::TimeZone>, jiff::Error> {
        if self.timezone == "system" {
            Ok(None)
        } else {
            jiff::tz::TimeZone::get(&self.timezone).map(Some)
        }
    }
}
