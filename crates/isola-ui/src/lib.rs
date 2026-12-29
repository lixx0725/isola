//! Windows 视图与独立可测的布局算法。
#![forbid(unsafe_code)]
#[cfg(windows)]
pub mod components;
#[cfg(windows)]
mod island;
#[cfg(any(test, windows))]
mod layout;
#[cfg(windows)]
pub mod theme;
#[cfg(windows)]
pub use island::{HEIGHT, Island, PAD, WIDTH};
