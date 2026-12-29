//! 与桌面和文件系统无关的设置与时间组件。
#![forbid(unsafe_code)]
pub mod config;
pub mod time;
pub use config::Preferences;
