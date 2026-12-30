//! 应用操作与桌面运行时。CLI、托盘和未来设置窗口共享写入口。
pub(crate) mod action;
#[cfg(any(windows, test))]
mod alarms;
#[cfg(any(windows, test))]
mod countdown;
#[cfg(windows)]
pub(crate) mod desktop;
#[cfg(any(windows, test))]
pub(crate) mod runtime;
