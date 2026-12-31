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
pub use desktop::{
    Desktop, DesktopAction, Tray, mark_ready, notify_preferences, notify_running, place_window,
    primary_scale, ready, request_stop, running, show_window,
};
#[cfg(windows)]
pub use windows::{animations_enabled, clip_window, quiet_mode};

#[cfg(windows)]
pub mod vault;
