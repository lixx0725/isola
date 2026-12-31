//! 通用数据能力不依赖组件的启用状态。
pub mod time;
use std::sync::Arc;
use time::{Clock, FrameSnapshot, SystemClock};

/// 由宿主装配，派生共享句柄时不复制时钟状态。
#[derive(Clone)]
pub struct AppServices {
    /// 共享年度快照，日历隐藏后仍服务于工作日闹钟。
    pub holidays: Arc<crate::calendar::Holidays>,
    /// 真实与可控时钟通过同一契约采样。
    clock: Arc<dyn Clock>,
    /// None 表示保留时间源时区。
    zone: Option<jiff::tz::TimeZone>,
}
impl Default for AppServices {
    fn default() -> Self {
        Self::new(SystemClock::default())
    }
}
impl AppServices {
    /// 只替换已验证的班休表。
    pub fn with_holidays(mut self, h: Arc<crate::calendar::Holidays>) -> Self {
        self.holidays = h;
        self
    }
    /// 注入业务时钟，无需创建轮询线程。
    pub fn new(clock: impl Clock + 'static) -> Self {
        Self {
            clock: Arc::new(clock),
            zone: None,
            holidays: Default::default(),
        }
    }
    /// 保持绝对时刻和单调基准，仅改变业务时区。
    pub fn with_zone(mut self, zone: Option<jiff::tz::TimeZone>) -> Self {
        self.zone = zone;
        self
    }
    /// 调度器独立于渲染取样，隐藏窗口时仍能处理任务。
    pub fn time(&self) -> time::TimeSnapshot {
        let mut snapshot = self.clock.sample();
        if let Some(zone) = &self.zone {
            snapshot.now = snapshot.now.with_time_zone(zone.clone())
        }
        snapshot
    }
    /// 每帧由宿主调用一次，所有组件借用同一快照。
    pub fn frame(&self) -> FrameSnapshot {
        FrameSnapshot {
            ui_now: std::time::Instant::now(),
            business: self.time(),
        }
    }
}
pub mod config;
pub mod network;
