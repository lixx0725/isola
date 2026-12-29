//! 通用数据能力不依赖组件的启用状态。
pub mod time;
use std::sync::Arc;
use time::{Clock, FrameSnapshot, SystemClock};

/// 由宿主装配，派生共享句柄时不复制时钟状态。
#[derive(Clone)]
pub struct AppServices {
    /// 真实与可控时钟通过同一契约采样。
    clock: Arc<dyn Clock>,
}
impl Default for AppServices {
    fn default() -> Self {
        Self::new(SystemClock::default())
    }
}
impl AppServices {
    /// 注入业务时钟，无需创建轮询线程。
    pub fn new(clock: impl Clock + 'static) -> Self {
        Self {
            clock: Arc::new(clock),
        }
    }
    /// 每帧由宿主调用一次，所有组件借用同一快照。
    pub fn frame(&self) -> FrameSnapshot {
        FrameSnapshot {
            ui_now: std::time::Instant::now(),
            business: self.clock.sample(),
        }
    }
}
