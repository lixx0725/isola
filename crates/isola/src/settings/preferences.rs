//! 只在宿主组合根快照。各组件和服务无需依赖宿主。
use super::{Motion, Notification, Preview};
use isola_components::time::Time;
use isola_core::services::config::System;
use isola_ui::config::Appearance;
use serde::{Deserialize, Serialize};
/// 持久设置快照，不包含运行中的任务或凭据。
#[derive(
    Clone,
    Default,
    Debug,
    PartialEq,
    Deserialize,
    Serialize,
    garde::Validate,
    isola_macros::Settings,
)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    /// 系统服务。
    #[setting(group)]
    #[garde(skip)]
    pub system: System,
    /// 公共动效。
    #[setting(group)]
    #[garde(skip)]
    pub motion: Motion,
    /// 静默通知。
    #[setting(group)]
    #[garde(skip)]
    pub notification: Notification,
    /// 公共预览。
    #[setting(group)]
    #[garde(skip)]
    pub preview: Preview,
    /// 时间组件。
    #[setting(group)]
    #[garde(dive)]
    pub time: Time,
    /// 主岛外观。
    #[setting(group)]
    #[garde(dive)]
    pub appearance: Appearance,
}

impl AsRef<Time> for Preferences {
    fn as_ref(&self) -> &Time {
        &self.time
    }
}
#[cfg(windows)]
impl isola_ui::components::Appearance for Preferences {
    fn family(&self) -> &str {
        &self.appearance.font.family
    }
}
use isola_runtime::config::Shake;
use isola_ui::config::MotionMode;
impl Preferences {
    /// 来源先选择等级，全局开关和减少动态效果始终具有最终约束权。
    #[cfg_attr(not(test), expect(dead_code, reason = "通知容器将在倒计时接入"))]
    pub fn notice_policy(
        &self,
        level: isola_runtime::notice::Level,
    ) -> isola_runtime::notice::Policy {
        let strength = match (self.motion.mode, self.notification.shake) {
            (MotionMode::Off | MotionMode::Reduced, _) | (_, Shake::Off) => 0,
            (_, Shake::On(v)) => u8::try_from(v.min(Shake::strength().max)).unwrap_or_default(),
        };
        isola_runtime::notice::Policy {
            enabled: self.notification.enabled,
            level,
            strength,
        }
    }
}
