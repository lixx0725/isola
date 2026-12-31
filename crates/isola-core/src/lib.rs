//! 共享服务、组件生命周期与业务规则。无桌面和磁盘依赖。
#![forbid(unsafe_code)]
pub mod calendar;
pub mod component;
pub mod event;
pub mod input;
pub mod presentation;
pub mod services;
pub mod settings;
extern crate self as isola_core;
