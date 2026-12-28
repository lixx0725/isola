//! 秒表累计单调时间。分段只记录按下时的快照，不参与走时。
use std::time::{Duration, Instant};

/// 已完成的分段。
#[derive(Debug, Clone, Copy)]
pub struct Lap {
    /// 本段时长，排除暂停。
    pub duration: Duration,
    /// 从开始到该段结束的累计时长。
    pub total: Duration,
}

/// 一个进程内的秒表，空闲与暂停零秒也可区分。
#[derive(Default)]
pub struct Stopwatch {
    /// 最近一次开始或继续的时刻。
    since: Option<Instant>,
    /// 已暂停时累计的有效时间，空闲时为空。
    bank: Option<Duration>,
    /// 按时间顺序保存的分段。
    laps: Vec<Lap>,
    /// 已完成分段中的最短和最长时间，以显示精度比较。
    range: Option<(u128, u128)>,
}
impl Stopwatch {
    /// 是否已启动且尚未重置。
    pub fn active(&self) -> bool {
        self.since.is_some() || self.bank.is_some()
    }
    /// 暂停时不需要高频刷新。
    pub fn running(&self) -> bool {
        self.since.is_some()
    }
    /// 当前有效时长，读取不改变状态。
    pub fn elapsed(&self, now: Instant) -> Duration {
        self.bank.unwrap_or_default()
            + self
                .since
                .map_or(Duration::ZERO, |s| now.saturating_duration_since(s))
    }
    /// 启动、暂停或从冻结的值继续。
    pub fn toggle(&mut self, now: Instant) {
        if self.running() {
            self.bank = Some(self.elapsed(now));
            self.since = None
        } else {
            self.since = Some(now)
        }
    }
    /// 运行时才允许计次，重复的同一时刻忽略。
    pub fn lap(&mut self, now: Instant) {
        if !self.running() {
            return;
        }
        let total = self.elapsed(now);
        let duration = total.saturating_sub(self.laps.last().map_or(Duration::ZERO, |l| l.total));
        if duration.is_zero() {
            return;
        }
        let n = duration.as_millis() / 10;
        let (min, max) = self.range.unwrap_or((n, n));
        self.range = Some((min.min(n), max.max(n)));
        self.laps.push(Lap { duration, total });
    }
    /// 保持原始顺序，展示层自行选取可见范围。
    pub fn laps(&self) -> &[Lap] {
        &self.laps
    }
    /// 只标出有差异的最快与最慢分段，并列显示相同标志。
    pub fn rank(&self, lap: Lap) -> Option<Speed> {
        let (min, max) = self.range?;
        if min == max {
            return None;
        }
        let n = lap.duration.as_millis() / 10;
        if n == min {
            Some(Speed::Fastest)
        } else if n == max {
            Some(Speed::Slowest)
        } else {
            None
        }
    }
    /// 先暂停才能重置，防止误触导致计次丢失。
    pub fn reset(&mut self) {
        if !self.running() {
            *self = Self::default();
        }
    }
}
/// 分段速度标记。
#[derive(Debug, PartialEq, Eq)]
pub enum Speed {
    /// 最短分段。
    Fastest,
    /// 最长分段。
    Slowest,
}
/// 以百分之一秒向下截断，超过一小时保留小时。
pub fn display(d: Duration) -> String {
    let s = d.as_secs();
    let text = format!(
        "{:02}:{:02}.{:02}",
        s / 60 % 60,
        s % 60,
        d.subsec_millis() / 10
    );
    if s >= 3600 {
        format!("{:02}:{text}", s / 3600)
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pauses_do_not_count() {
        let mut w = Stopwatch::default();
        let t = Instant::now();
        let ms = Duration::from_millis;
        w.toggle(t);
        w.lap(t + ms(400));
        w.toggle(t + ms(800));
        w.lap(t + ms(900));
        w.toggle(t + ms(4000));
        w.lap(t + ms(4600));
        assert_eq!(w.elapsed(t + ms(4600)), ms(1400));
        assert_eq!(w.laps().len(), 2);
        assert_eq!(w.laps()[1].duration, ms(1000));
        assert_eq!(w.rank(w.laps()[0]), Some(Speed::Fastest));
        assert_eq!(w.rank(w.laps()[1]), Some(Speed::Slowest));
    }
    #[test]
    fn reset_and_restart() {
        let mut w = Stopwatch::default();
        let t = Instant::now();
        w.toggle(t);
        w.reset();
        assert!(w.running());
        w.toggle(t);
        assert!(w.active());
        w.reset();
        assert!(!w.active());
        w.toggle(t);
        for n in 1..=1000 {
            w.lap(t + Duration::from_secs(n));
        }
        assert_eq!(w.rank(w.laps()[999]), None);
        w.toggle(t + Duration::from_secs(1001));
        w.reset();
        assert!(w.laps().is_empty());
    }
    #[test]
    fn boundaries() {
        assert_eq!(display(Duration::from_millis(3599999)), "59:59.99");
        assert_eq!(display(Duration::from_millis(3600019)), "01:00:00.01");
    }
}
