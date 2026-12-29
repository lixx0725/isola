//! Windows 视图与独立可测的布局算法。
#![forbid(unsafe_code)]
#[cfg(windows)]
mod components;
#[cfg(windows)]
mod island;
#[cfg(any(test, windows))]
mod layout;
#[cfg(windows)]
mod theme;
#[cfg(windows)]
pub use island::{HEIGHT, Island, PAD, WIDTH};
