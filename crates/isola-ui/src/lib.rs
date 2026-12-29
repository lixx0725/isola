//! GPUI 时间岛。非 Windows 构建不引入桌面库。
#![forbid(unsafe_code)]
#[cfg(windows)]
mod island;
#[cfg(windows)]
mod surface;
#[cfg(windows)]
pub use island::{HEIGHT, Island, PAD, WIDTH};
