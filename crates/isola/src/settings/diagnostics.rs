//! 运行诊断。
use isola_core::settings::Editor;
use serde::{Deserialize, Serialize};
/// 运行诊断可选项。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, isola_macros::SettingValue)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// 错误
    Error,
    /// 警告
    Warn,
    /// 信息
    Info,
    /// 调试
    Debug,
    /// 跟踪
    Trace,
}
/// 设置页与 CLI 使用同一份声明。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, isola_macros::Settings)]
#[settings(path = "log")]
#[serde(default, deny_unknown_fields)]
pub struct Log {
    /// 仅记录项目模块。
    #[setting(cli,title="普通日志",editor=Editor::Toggle)]
    pub enabled: bool,
    /// 保存后立即切换。
    #[setting(cli,title="最低级别",editor=Editor::Choice(Level::OPTIONS))]
    pub level: Level,
    /// 每日轮转保留 1 至 90 份，重启生效。
    #[setting(cli,title="日志份数",editor=Editor::Text)]
    pub retention: String,
    /// 同步写入最近一次 panic 位置。
    #[setting(cli,title="崩溃记录",editor=Editor::Toggle)]
    pub crash: bool,
    /// 崩溃记录附带函数名。
    #[setting(cli,title="调用栈",editor=Editor::Toggle)]
    pub backtrace: bool,
}
impl Default for Log {
    fn default() -> Self {
        Self {
            enabled: true,
            level: Level::Info,
            retention: "7".into(),
            crash: true,
            backtrace: true,
        }
    }
}
