//! 平台入口。界面只提供几何信息，原生区域资源由平台层管理。
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{animations_enabled, clip_window, outside_press, place_window, quiet_mode};

#[cfg(any(windows, test))]
mod console;

#[cfg(windows)]
pub use console::{console_interrupts, selection_key};

#[cfg(windows)]
mod desktop;
#[cfg(windows)]
pub use desktop::{Desktop, DesktopAction, Tray, notify_preferences, notify_running, show_window};

#[cfg(windows)]
pub mod vault;

#[cfg(windows)]
pub mod availability;
