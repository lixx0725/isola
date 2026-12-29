//! Windows 适配层。原生句柄和平台调用仅限此包。
#[cfg(any(windows, test))]
mod console;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use console::console_interrupts;
#[cfg(windows)]
pub use desktop::{Desktop, DesktopAction, Tray, notify_preferences, notify_running, show_window};
#[cfg(windows)]
pub use windows::clip_window;
