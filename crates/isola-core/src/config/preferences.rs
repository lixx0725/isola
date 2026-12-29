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
    /// 时间组件。
    #[setting(group)]
    #[garde(dive)]
    pub time: Time,
    /// 主岛外观。
    #[setting(group)]
    #[garde(dive)]
    pub appearance: Appearance,
}
/// 关闭组件和隐藏窗口是独立操作。
#[derive(
    Clone, Debug, PartialEq, Deserialize, Serialize, garde::Validate, isola_macros::Settings,
)]
#[settings(path = "time")]
#[serde(default, deny_unknown_fields)]
pub struct Time {
    /// 禁用时释放界面刷新任务。
    #[setting(id=TimeEnabled,title="时间组件",editor=Editor::Toggle)]
    #[garde(skip)]
    pub enabled: bool,
    /// 常驻读数始终含秒，开启后额外绘制三位毫秒。
    #[setting(id=Milliseconds,title="显示毫秒",alias="time.ms",editor=Editor::Toggle,quick)]
    #[garde(skip)]
    pub milliseconds: bool,
}
impl Default for Time {
    fn default() -> Self {
        Self {
            enabled: true,
            milliseconds: false,
        }
    }
}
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
    #[setting(id=FontFamily,alias="font.family",title="字体",editor=Editor::Text)]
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
