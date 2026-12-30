//! 时间内置功能。注册时创建状态，切页只切换渲染入口。
pub mod alarm;
#[cfg(windows)]
pub(crate) mod clock;
pub mod stopwatch;
pub mod timer;
