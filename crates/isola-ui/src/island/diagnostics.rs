//! 过渡动画的轻量帧间隔诊断。
use std::time::Instant;

/// 按完整动画汇总帧间隔，只在明显停顿时写一条诊断日志。
#[derive(Default)]
pub struct FrameStats {
    /// 上一次绘制时刻，空闲期不计入。
    last: Option<Instant>,
    /// 本轮最长帧间隔，单位毫秒。
    worst: u128,
    /// 有效帧间隔数。
    intervals: u32,
}

impl FrameStats {
    /// 不记录用户内容或输入坐标。
    pub fn observe(&mut self, now: Instant, moving: bool) {
        if let Some(last) = self.last {
            self.intervals += 1;
            self.worst = self
                .worst
                .max(now.saturating_duration_since(last).as_millis());
        }
        if moving {
            self.last = Some(now);
        } else if self.last.is_some() {
            if self.worst >= 50 {
                tracing::warn!(target: "platform.window", intervals = self.intervals, max_frame_ms = self.worst as u64, "Slow island transition");
            }
            *self = Self::default();
        }
    }
}
