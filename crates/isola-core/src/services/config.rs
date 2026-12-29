//! 时区属于时钟服务，独立于岛上时间组件。
use isola_core::settings::Editor;
use serde::{Deserialize, Serialize};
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
