//! 本地业务时间可冻结，真实单调时间仅用于界面过渡和交互。
use jiff::{ZonedDateTime, civil::DateTime};
use std::time::{Duration, Instant};

/// 同一采样点的本地读数与相对耗时。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// 本地民用时间，系统校时后可以回拨。
    pub local: DateTime,
    /// 当前时间源启动后的单调耗时，不可跨时间源相减。
    pub elapsed: Duration,
    /// 手动推进时不为业务时钟主动申请下一帧。
    pub frozen: bool,
}
/// 同一帧的时间和日期必须一致。
#[derive(Debug, Clone, Copy)]
pub struct FrameSnapshot {
    /// 真实系统单调时刻，模拟不会暂停 UI。
    pub ui_now: Instant,
    /// 业务时间读数。
    pub business: Reading,
}
/// 时间来源只负责采样，不持有 UI 任务。
pub trait Clock: Send + Sync {
    /// 一次返回本地日期、时间和相对耗时。
    fn sample(&self) -> Reading;
}
/// 进程内共享真实时钟，切换模拟场景不重置起点。
pub struct SystemClock {
    /// 开始计时的真实单调时刻。
    origin: Instant,
}
impl Default for SystemClock {
    fn default() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}
impl Clock for SystemClock {
    fn sample(&self) -> Reading {
        Reading {
            local: ZonedDateTime::now().datetime(),
            elapsed: self.origin.elapsed(),
            frozen: false,
        }
    }
}
/// 不修改操作系统的手动时钟，每次冻结开启新的模拟时间线。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MockClock {
    /// 冻结时的本地日期和时间。
    start: DateTime,
    /// 自冻结以来的手动推进量。
    elapsed: Duration,
}
impl MockClock {
    /// 从指定日期和时刻开始。
    pub fn freeze(start: DateTime) -> Self {
        Self {
            start,
            elapsed: Duration::ZERO,
        }
    }
    /// 越界拒绝整次推进，保留原状态。
    pub fn advance(&mut self, by: Duration) -> Result<(), &'static str> {
        let elapsed = self.elapsed.checked_add(by).ok_or("Duration overflow")?;
        self.start
            .checked_add(elapsed)
            .map_err(|_| "Date out of range")?;
        self.elapsed = elapsed;
        Ok(())
    }
    /// 序列化进程间模拟状态时保留初始锚点。
    pub fn start(&self) -> DateTime {
        self.start
    }
}
impl Clock for MockClock {
    fn sample(&self) -> Reading {
        Reading {
            local: self
                .start
                .checked_add(self.elapsed)
                .expect("validated offset"),
            elapsed: self.elapsed,
            frozen: true,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::AppServices;
    #[test]
    fn year_boundary_and_real_ui_time() {
        let mut c = MockClock::freeze("2026-12-31T23:59:59.999".parse().unwrap());
        c.advance(Duration::from_millis(2)).unwrap();
        let services = AppServices::new(c);
        let a = services.frame();
        let b = services.frame();
        assert_eq!(a.business, b.business);
        assert!(b.ui_now >= a.ui_now);
        assert_eq!(a.business.local.to_string(), "2027-01-01T00:00:00.001");
        assert_eq!(a.business.elapsed, Duration::from_millis(2));
    }
    #[test]
    fn invalid_advance_is_atomic() {
        let mut c = MockClock::freeze("9999-12-31T23:59:59".parse().unwrap());
        let initial = c;
        assert!(c.advance(Duration::from_secs(1)).is_err());
        assert_eq!(c, initial);
    }
}
