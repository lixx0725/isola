//! 时间组件只消费共享时间服务，不拥有系统时钟。
mod config;
pub mod features;
pub use config::Tab;
pub use config::Time;
mod readout;
pub use readout::Readout;
#[cfg(windows)]
pub(crate) mod view;
