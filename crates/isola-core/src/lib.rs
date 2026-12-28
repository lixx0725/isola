#![forbid(unsafe_code)]
//! 时钟规则。传入同一份本地时间快照，绘制和唤醒使用一致的时间基准。
use jiff::civil::Time;
pub mod config;
mod event;
mod features;
mod island;
pub use config::preferences;
pub use event::{reminder, scheduler};
pub use features::{
    calendar,
    time::{alarm, countdown, stopwatch},
    weather,
};
pub use island::{interaction, policy, presentation, registry};

pub use preferences::Preferences;
use std::time::Duration;

/// 固定宽度的 24 小时制时间，避免系统区域设置改变排版。
pub fn clock_text(now: Time, milliseconds: bool) -> String {
    let mut text = format!("{:02}:{:02}:{:02}", now.hour(), now.minute(), now.second());
    if milliseconds {
        text.push_str(&format!(".{:03}", now.millisecond()));
    }
    text
}

/// 下一整秒边界的剩余时间。每次醒来重新采样，避免累积误差。
pub fn until_next_second(now: Time) -> Duration {
    Duration::from_secs(1) - Duration::from_nanos(now.subsec_nanosecond() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precision_preserves_leading_zeroes() {
        let t = Time::new(1, 2, 3, 4_999_999).unwrap();
        assert_eq!(clock_text(t, false), "01:02:03");
        assert_eq!(clock_text(t, true), "01:02:03.004");
    }

    #[test]
    fn default_clock_includes_seconds() {
        let t = Time::new(21, 0, 9, 875_000_000).unwrap();
        assert_eq!(
            clock_text(t, Preferences::default().time.clock.milliseconds),
            "21:00:09"
        );
        assert_eq!(until_next_second(t), Duration::from_millis(125));
    }

    #[test]
    fn wake_up_at_midnight() {
        let t = Time::new(23, 59, 59, 999_999_999).unwrap();
        assert_eq!(until_next_second(t), Duration::from_nanos(1));
        assert_eq!(until_next_second(Time::midnight()), Duration::from_secs(1));
    }
}
