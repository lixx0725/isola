//! Windows 视图与独立可测的布局算法。
#![forbid(unsafe_code)]
#[cfg(any(windows, test))]
mod arbitration;
#[cfg(windows)]
pub mod controls;
#[cfg(windows)]
mod island;
#[cfg(any(test, windows))]
mod layout;
#[cfg(windows)]
pub mod theme;
#[cfg(windows)]
pub mod view;
#[cfg(windows)]
pub use island::{HEIGHT, Island, PAD, WIDTH};
pub mod config;

pub mod input;
#[cfg(any(windows, test))]
pub mod motion;
#[cfg(windows)]
pub use motion::Tween;

#[cfg(windows)]
pub mod templates;

#[cfg(any(windows, test))]
#[path = "controls/tab_layout.rs"]
mod tab_layout;
