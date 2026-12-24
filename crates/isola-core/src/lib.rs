//! 时钟规则。传入同一份本地时间快照，绘制和唤醒使用一致的时间基准。
use jiff::civil::Time;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// 保存到配置文件的显示偏好。展开状态只属于当前窗口。
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    /// 是否在常驻时钟显示秒和三位毫秒。
    pub milliseconds: bool,
}

/// 固定宽度的 24 小时制时间，避免系统区域设置改变排版。
pub fn clock_text(now: Time, milliseconds: bool) -> String {
    let mut text = format!("{:02}:{:02}", now.hour(), now.minute());
    if milliseconds {
        text.push_str(&format!(":{:02}.{:03}", now.second(), now.millisecond()));
    }
    text
}

/// 下一分钟边界的剩余时间。每次醒来重新采样，避免累积误差。
pub fn until_next_minute(now: Time) -> Duration {
    Duration::from_secs(60 - now.second() as u64)
        - Duration::from_nanos(now.subsec_nanosecond() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precision_preserves_leading_zeroes() {
        let t = Time::new(1, 2, 3, 4_999_999).unwrap();
        assert_eq!(clock_text(t, false), "01:02");
        assert_eq!(clock_text(t, true), "01:02:03.004");
    }

    #[test]
    fn wake_up_at_midnight() {
        let t = Time::new(23, 59, 59, 999_999_999).unwrap();
        assert_eq!(until_next_minute(t), Duration::from_nanos(1));
        assert_eq!(until_next_minute(Time::midnight()), Duration::from_secs(60));
    }
}
