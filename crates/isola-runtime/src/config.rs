//! 提醒偏好与来源无关，具体策略在宿主合并。
use isola_core::settings::Editor;
use isola_macros::{SettingValue, Settings};
use serde::{Deserialize, Serialize};
/// 整岛抖动强度。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, SettingValue)]
#[serde(rename_all = "lowercase")]
pub enum Shake {
    /// 关闭
    Off,
    /// 开启
    #[setting(min = 1, max = 5, default = 2)]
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
    /// 所有提醒的整岛抖动强度上限。
    #[setting(cli,title="整岛抖动",editor=Editor::Choice(Shake::OPTIONS))]
    pub shake: Shake,
}
impl Default for Notification {
    fn default() -> Self {
        Self {
            enabled: true,
            shake: Shake::On(Shake::strength().default),
        }
    }
}

impl Shake {
    /// 与 CLI 的帮助和交互默认值使用同一份派生元数据，调整枚举顺序不影响范围。
    pub fn strength() -> isola_core::settings::NumberSpec {
        Self::OPTIONS
            .iter()
            .find(|item| item.name == "on")
            .and_then(|item| item.number)
            .expect("On requires a numeric parameter")
    }
}
