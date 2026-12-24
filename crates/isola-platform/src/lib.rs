//! 平台入口。界面只提供几何信息，原生区域资源由平台层管理。
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::clip_window;
