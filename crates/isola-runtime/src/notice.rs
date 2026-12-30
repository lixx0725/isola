//! 静默提醒与动效策略。只接收已脱敏的展示模型，不持有原始消息和凭据。
//! 设计约定：单次业务撤销调用 dismiss，整个组件停用才调用 release。过期与收起均不代替来源应用的已读操作。
use isola_core::component::ComponentId;
#[cfg(test)]
use std::time::Duration;
use std::time::Instant;

/// 同一个来源的同一业务实例只占一个位置。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Identity {
    /// 所属组件。
    pub owner: ComponentId,
    /// 策略键，例如 weather.alert。
    pub source: &'static str,
    /// 账号内的短期标识，由来源完成账号隔离。
    pub instance: u64,
}
/// 来源等级。枚举顺序决定抢占优先级。
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
    isola_macros::SettingValue,
)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// 仅更新组件状态。
    Silent,
    /// 普通视觉提醒。
    Normal,
    /// 同时到达时优先展示。
    Important,
}
/// 与模板和业务来源解耦的展示阶段。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// 提前上岛。
    Upcoming,
    /// 到达。
    Active,
    /// 完成反馈。
    Completed,
}
/// 最终应用于整座岛的视觉反馈。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motion {
    /// 不播放动效。
    None,
    /// 强度范围 1 到 5。
    Shake(u8),
}
/// 运行环境与用户设置共同限制动效和主动打扰。
#[derive(Default, Clone, Copy)]
pub struct Environment {
    /// 系统全屏。
    pub fullscreen: bool,
    /// 临时免打扰。
    pub quiet: bool,
    /// 系统减少动态效果。
    pub reduced: bool,
}
/// 已合并来源覆盖项的提醒规则。
#[derive(Clone, Copy)]
pub struct Policy {
    /// 全局与来源开关的交集。
    pub enabled: bool,
    /// 用户指定的等级。
    pub level: Level,
    /// 允许的最大抖动强度，零表示关闭。
    pub strength: u8,
}
impl Policy {
    /// 设计约定：文件拖入等交互也能单独申请动效，无需伪造一条通知。
    pub fn motion(self, env: Environment) -> Motion {
        if env.quiet || env.fullscreen || env.reduced || self.strength == 0 {
            Motion::None
        } else {
            Motion::Shake(self.strength.min(5))
        }
    }
}
/// 业务负责提供模型，容器仅管理身份、优先级与过期。
pub struct Notice<T> {
    /// 稳定身份。
    pub id: Identity,
    /// 提醒阶段。
    pub stage: Stage,
    /// 使用真实单调时间，模拟时钟冻结不影响自动收起。
    pub expires: Instant,
    /// 已经脱敏的视图数据。
    pub content: T,
}
/// 小型提醒队列。调用方负责在下一截止时刻触发清理。
pub struct Center<T>(Vec<(Level, Notice<T>)>);
impl<T> Default for Center<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}
impl<T> Center<T> {
    /// 相同阶段只更新内容，不能反复抖动。静默时不堆积待补播卡片。
    pub fn post(
        &mut self,
        item: Notice<T>,
        policy: Policy,
        env: Environment,
        now: Instant,
    ) -> Motion {
        self.expire(now);
        let repeated = self
            .0
            .iter()
            .any(|(_, n)| n.id == item.id && n.stage == item.stage);
        self.dismiss(item.id);
        if !policy.enabled
            || policy.level == Level::Silent
            || env.quiet
            || env.fullscreen
            || item.expires <= now
        {
            return Motion::None;
        }
        let active = matches!(item.stage, Stage::Active | Stage::Completed);
        self.0.push((policy.level, item));
        if active && !repeated {
            policy.motion(env)
        } else {
            Motion::None
        }
    }
    /// 最高优先级，同级取最新。读取前清除超时项目。
    pub fn current(&mut self, now: Instant) -> Option<&Notice<T>> {
        self.expire(now);
        self.0
            .iter()
            .max_by_key(|(level, _)| *level)
            .map(|(_, item)| item)
    }
    /// 通知过期与用户关闭均不改变外部应用已读状态。
    pub fn dismiss(&mut self, id: Identity) {
        self.0.retain(|(_, n)| n.id != id)
    }
    /// 组件关闭时撤回全部展示。
    pub fn release(&mut self, owner: ComponentId) {
        self.0.retain(|(_, n)| n.id.owner != owner)
    }
    /// 使用真实单调时间清理，冻结业务时钟不会延长卡片寿命。
    fn expire(&mut self, now: Instant) {
        self.0.retain(|(_, n)| n.expires > now)
    }
}
#[test]
fn update_is_quiet_and_expiry_is_independent() {
    let mut center = Center::default();
    let now = Instant::now();
    let id = Identity {
        owner: ComponentId("weather"),
        source: "weather.alert",
        instance: 1,
    };
    let item = |stage| Notice {
        id,
        stage,
        expires: now + Duration::from_secs(5),
        content: (),
    };
    let policy = Policy {
        enabled: true,
        level: Level::Important,
        strength: 2,
    };
    let env = Environment::default();
    assert_eq!(
        center.post(item(Stage::Upcoming), policy, env, now),
        Motion::None
    );
    assert_eq!(
        center.post(item(Stage::Active), policy, env, now),
        Motion::Shake(2)
    );
    assert_eq!(
        center.post(item(Stage::Active), policy, env, now),
        Motion::None
    );
    assert!(center.current(now + Duration::from_secs(5)).is_none());
    assert_eq!(
        center.post(
            item(Stage::Active),
            policy,
            Environment { quiet: true, ..env },
            now
        ),
        Motion::None
    );
    assert!(center.current(now).is_none());
}
