//! 展示身份与仲裁。用户的聚焦意图只影响主体，不能抢占右侧入口或通知区域。
//! 预留设计：接管时保留意图，结束前重新核验目标。不要缓存整棵旧视图。
use crate::component::ComponentId;

/// 同一组件的常驻项与附属项独立寻址，不使用布局序号作为身份。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ItemId {
    /// 注册表中的稳定所有者。
    pub owner: ComponentId,
    /// 主体为空，附属项使用组件内唯一且非空的名字。
    pub source: Option<&'static str>,
}

/// 活动任务独立于面板，入口消失后仍可保留有效的当前页。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelSession {
    /// 用于再次单击同一入口时切换显隐。续存只检查所属组件和当前页。
    pub origin: ItemId,
}

/// 主体独占意图。可见性变化不会改写业务任务。
#[derive(Default)]
pub struct FocusState {
    /// 挂起时继续保存，目标失效时清空。
    requested: Option<ItemId>,
    /// 预留设计：强提醒占用主体，普通微信与邮件不应设置此标记。
    suspended: bool,
}
impl FocusState {
    /// 当前应参与布局的聚焦项。
    pub fn active(&self) -> Option<ItemId> {
        self.requested.filter(|_| !self.suspended)
    }
    /// 只有仍具备聚焦资格的目标才接受双击。拒绝时保留原意图。
    pub fn toggle(&mut self, id: ItemId, allowed: bool) -> bool {
        if !allowed || self.suspended {
            return false;
        }
        self.requested = (self.requested != Some(id)).then_some(id);
        true
    }
    /// 退出或停用时撤销意图。
    pub fn clear(&mut self) {
        self.requested = None;
    }
    /// 强提醒接管主体时暂停展示。
    pub fn suspend(&mut self) {
        self.suspended = true;
    }
    /// 更新布局时检查目标，接管结束时也必须重新检查。
    pub fn validate(&mut self, valid: impl FnOnce(ItemId) -> bool) {
        self.requested = self.requested.filter(|id| valid(*id));
    }
    /// 仅恢复仍然存在且有效的目标。
    pub fn resume(&mut self, valid: impl FnOnce(ItemId) -> bool) {
        self.validate(valid);
        self.suspended = false;
    }
}

#[test]
fn takeover_cannot_revive_removed_target() {
    let clock = ItemId {
        owner: ComponentId("time"),
        source: None,
    };
    let timer = ItemId {
        owner: clock.owner,
        source: Some("timer"),
    };
    let mut focus = FocusState::default();
    assert!(focus.toggle(timer, true));
    assert!(!focus.toggle(clock, false));
    assert_eq!(focus.active(), Some(timer));
    focus.suspend();
    assert_eq!(focus.active(), None);
    assert!(!focus.toggle(clock, true));
    focus.resume(|id| id == timer);
    assert_eq!(focus.active(), Some(timer));
    focus.suspend();
    focus.resume(|id| id == clock);
    assert_eq!(focus.active(), None);
    assert!(focus.toggle(clock, true));
    assert!(focus.toggle(clock, true));
    assert_eq!(focus.active(), None);
}

/// 分离区域的可见内容。预留设计：用户阅读和编辑优先于被动消息；呼吸灯独立可见。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detached {
    /// 主动打开的面板或消息列表。
    Interaction,
    /// 经隐私和时效检查的最新卡片。
    Notification,
    /// 悬停产生的摘要。
    Preview,
}

/// 只裁决当前画面，不消费消息，不决定 Launcher 的最终位置。
pub fn detached(interacting: bool, notification: bool, preview: bool) -> Option<Detached> {
    if interacting {
        Some(Detached::Interaction)
    } else if notification {
        Some(Detached::Notification)
    } else {
        preview.then_some(Detached::Preview)
    }
}

/// 同类优先保留当前来源，暂停的任务让位给运行任务。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    /// 持续播放。
    Background,
    /// 有终点的普通任务。
    Task,
    /// 时间敏感任务。
    Deadline,
}
/// 外圈意图与聚焦资格相互独立。由主岛根据当前视觉归属绘制一次。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outline {
    /// 常驻项允许其他可见任务提供外圈。
    Inherit,
    /// 当前聚焦内容不接收后台任务的进度。
    Suppress,
    /// 可见进度。刷新策略由绘制者结合暂停、冻结和减少动效设置决定。
    Progress {
        /// 来源选择的主题颜色。
        color: u32,
        /// 任务类别。
        priority: Priority,
        /// 剩余比例，绘制时限制在零到一。
        remaining: f32,
        /// 暂停用暗色；冻结模拟画面只停止推进，不改变业务色。
        paused: bool,
        /// 任务是否正在计时。
        running: bool,
    },
}

#[test]
fn messages_yield_to_reading_without_stealing_focus() {
    assert_eq!(detached(true, true, true), Some(Detached::Interaction));
    assert_eq!(detached(false, true, true), Some(Detached::Notification));
    assert_eq!(detached(false, false, true), Some(Detached::Preview));
    assert_eq!(detached(false, false, false), None);
}

/// 预留设计：P3 空布局仍可通过快捷键调用。中键只在存在合法命中目标时路由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    /// 从单行 Launcher 选择已启用组件。
    Launcher(ComponentId),
    /// 已解析并完成冲突检查的快捷键目标。
    Shortcut(ItemId),
    /// 由调度或事件临时展示，释放时校验实例身份。
    Task(ItemId, u64),
}

/// 系统右侧入口不占用组件排序位置，也不使用普通组件的悬停定时器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageIndicator {
    /// 无有效消息或功能关闭。
    Hidden,
    /// 有未处理消息，静态光点。
    Pending,
    /// 新消息到达且允许动效。
    Pulse,
}
