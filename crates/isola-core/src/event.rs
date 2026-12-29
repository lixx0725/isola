//! 公共系统事件。业务数据通过所属组件的强类型任务结果返回。
/// 与具体组件和平台消息编号解耦的系统变化。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SystemEvent {
    /// 首次启动。
    Started,
    /// 结束休眠。
    Resumed,
    /// 系统校时或时区变化。
    ClockChanged,
    /// 日期变化。
    DayChanged,
    /// 网络恢复。
    NetworkAvailable,
    /// 用户手动触发。
    Manual,
}
/// 临时驻留按原因独立释放，收起面板不会结束业务任务。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// 尚未完成的任务实例。
    Task(u64),
    /// 有内容的组件。
    Content,
    /// 用户主动展开。
    Launcher,
    /// 已固定。
    Focus,
}
