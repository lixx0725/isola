//! 共享服务、组件生命周期与业务规则。无桌面和磁盘依赖。
#![forbid(unsafe_code)]
pub mod component;
pub mod config;
pub mod features;
pub mod services;
pub use config::Preferences;
