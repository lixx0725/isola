//! 组件描述与运行时生命周期。注册表不依赖 GPUI。
mod registry;
use crate::{Preferences, services::AppServices};
pub use registry::ComponentRegistry;
use std::time::Duration;

/// 静态标识与标签文字、显示顺序、时间页签无关。
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct ComponentId(pub &'static str);
/// 每个组件在注册期间提供一份不可变描述。
#[derive(Clone, Copy)]
pub struct ComponentDescriptor {
    /// 稳定身份。
    pub id: ComponentId,
    /// 人类可读的名称。
    pub name: &'static str,
    /// 从已校验快照获取启用状态。
    pub enabled: fn(&Preferences) -> bool,
}
/// 只在生命周期回调内借用，不存储窗口或全局可变状态。
pub struct ComponentContext<'a> {
    /// 共享数据服务。
    pub services: &'a AppServices,
    /// 当前生效的配置。
    pub preferences: &'a Preferences,
}
/// 注册项拥有资源，重复快照不会再次启动同一实例。
pub trait Component {
    /// 身份在组件生命周期中保持稳定。
    fn descriptor(&self) -> ComponentDescriptor;
    /// 从禁用转为启用时执行。
    fn activate(&mut self, cx: &ComponentContext<'_>);
    /// 配置或时间源已变化。
    fn update(&mut self, cx: &ComponentContext<'_>);
    /// 停用与注册表析构时释放资源。
    fn deactivate(&mut self);
}
/// 每个可见组件声明自己的刷新需求。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refresh {
    /// 等待外部事件。
    Idle,
    /// 到达给定延迟时刷新。
    After(Duration),
    /// 跟随显示器帧率。
    Frame,
}
impl Refresh {
    /// 共享一个唤醒点，选择最早到期的请求。
    pub fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Frame, _) | (_, Self::Frame) => Self::Frame,
            (Self::Idle, x) | (x, Self::Idle) => x,
            (Self::After(a), Self::After(b)) => Self::After(a.min(b)),
        }
    }
}
