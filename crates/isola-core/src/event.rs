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
    /// 用户仍在操作详情。任务结束只能释放 Task，不能代替用户关闭页面。
    Interaction,
    /// 用户选入常驻布局，独立于临时调用。
    Pinned,
    /// 已固定。
    Focus,
}

/// 预留设计：P4 按展示项保存来源集合，重复申请幂等。释放后由布局决定是否退场。
#[derive(Default)]
pub struct Residency(Vec<Presence>);
impl Residency {
    /// 只更新指定原因，返回更新后是否仍需驻留。
    pub fn set(&mut self, reason: Presence, active: bool) -> bool {
        if active {
            if !self.0.contains(&reason) {
                self.0.push(reason);
            }
        } else {
            self.0.retain(|r| *r != reason);
        }
        !self.0.is_empty()
    }
}
#[test]
fn independent_release() {
    let mut r = Residency::default();
    for reason in [
        Presence::Launcher,
        Presence::Interaction,
        Presence::Task(1),
        Presence::Focus,
    ] {
        assert!(r.set(reason, true));
        assert!(r.set(reason, true));
    }
    for reason in [Presence::Launcher, Presence::Task(1), Presence::Focus] {
        assert!(r.set(reason, false));
    }
    assert!(!r.set(Presence::Interaction, false));
}
