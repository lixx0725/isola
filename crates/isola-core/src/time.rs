//! 时间由调用者逐帧注入，系统时钟和测试样例走同一条路径。
use crate::config::Time;
use jiff::civil::Time as LocalTime;
use std::time::Duration;

/// 仅对可见的时间主体安排下一次刷新。
#[derive(Debug, PartialEq, Eq)]
pub enum Refresh {
    /// 没有可见读数。
    Idle,
    /// 秒边界前仅需要一个定时器。
    After(Duration),
    /// 跟随显示器帧率，不启动一毫秒定时器。
    Frame,
}
impl Time {
    /// 按当前本地时间重新对齐，系统校时后不追赶过去的帧。
    pub fn refresh(&self, at: LocalTime, visible: bool) -> Refresh {
        if !visible || !self.enabled {
            return Refresh::Idle;
        }
        if self.milliseconds {
            return Refresh::Frame;
        }
        Refresh::After(Duration::from_nanos(
            1_000_000_000 - at.subsec_nanosecond() as u64,
        ))
    }
    /// 读数始终显示秒，毫秒使用同一帧的时间值。
    pub fn readout(&self, at: LocalTime) -> String {
        let (h, m, s) = (at.hour(), at.minute(), at.second());
        if self.milliseconds {
            format!("{h:02}:{m:02}:{s:02}.{:03}", at.millisecond())
        } else {
            format!("{h:02}:{m:02}:{s:02}")
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn mock(at: &str) -> LocalTime {
        at.parse().unwrap()
    }
    #[test]
    fn crossing_midnight() {
        let t = Time {
            milliseconds: true,
            ..Time::default()
        };
        assert_eq!(t.readout(mock("23:59:59.999999999")), "23:59:59.999");
        assert_eq!(t.readout(mock("00:00:00.001")), "00:00:00.001");
    }
    #[test]
    fn resync_after_rollback() {
        let t = Time::default();
        for (at, ms) in [
            ("14:00:01.700", 300),
            ("13:00:01", 1000),
            ("13:00:01.999", 1),
        ] {
            assert_eq!(
                t.refresh(mock(at), true),
                Refresh::After(Duration::from_millis(ms))
            );
        }
        assert_eq!(t.readout(mock("01:02:03.500")), "01:02:03");
    }
    #[test]
    fn hidden_and_disabled_stop_frames() {
        let at = mock("20:30:00");
        let mut t = Time {
            milliseconds: true,
            ..Time::default()
        };
        assert_eq!(t.refresh(at, true), Refresh::Frame);
        assert_eq!(t.refresh(at, false), Refresh::Idle);
        t.enabled = false;
        assert_eq!(t.refresh(at, true), Refresh::Idle);
    }
}
