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
}
impl Default for Time {
    fn default() -> Self {
        Self {
            enabled: true,
            milliseconds: false,
        }
    }
}
