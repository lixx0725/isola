//! 每帧只比较可见候选。Focus 的行已由外壳过滤，禁止回退到后台任务。
use isola_core::presentation::{ItemId, Outline, Priority};
use std::time::Instant;
/// 胜者的绘制快照，交接时冻结旧值，不跨任务插值。
#[derive(Clone, Copy)]
pub(crate) struct Sample {
    /// 同一组件的不同附属项独立竞争。
    id: ItemId,
    /// 任务等级。
    priority: Priority,
    /// 主题色。
    pub color: u32,
    /// 暂停让位于运行。
    pub paused: bool,
    /// 仅动态目标需要连续帧。
    pub running: bool,
    /// 当前剩余比例。
    pub remaining: f32,
}
/// 保留当前来源，在切换中途允许撤回申请。
#[derive(Default)]
pub(crate) struct Ring {
    /// 正在显示或淡出的来源。
    shown: Option<Sample>,
    /// 本次切换起点。
    start: Option<Instant>,
    /// 淡出结束后进入淡入。
    entering: bool,
}
impl Ring {
    /// 同等级不因列表顺序变化发生跳转。
    pub fn consider(&self, winner: &mut Option<Sample>, id: ItemId, intent: Outline) {
        let Outline::Progress {
            priority,
            paused,
            running,
            remaining,
            color,
        } = intent
        else {
            return;
        };
        let rank = |v: Sample| {
            (
                !v.paused,
                v.priority,
                self.shown.is_some_and(|s| s.id == v.id),
            )
        };
        let next = Sample {
            id,
            priority,
            paused,
            running,
            remaining,
            color,
        };
        if winner.is_none_or(|w| rank(next) > rank(w)) {
            *winner = Some(next);
        }
    }
    /// 两段交接各 100ms，首次出现、释放、聚焦及减少动态效果直接更新。
    pub fn update(
        &mut self,
        next: Option<Sample>,
        now: Instant,
        animate: bool,
    ) -> (Option<(Sample, f32)>, bool) {
        if !animate || self.shown.is_none() || next.is_none() {
            self.shown = next;
            self.start = None;
            self.entering = false;
            return (next.map(|s| (s, 1.)), false);
        }
        if self.shown.map(|s| s.id) != next.map(|s| s.id) {
            if self.entering {
                self.start = None;
                self.entering = false;
            }
            let p = now
                .saturating_duration_since(*self.start.get_or_insert(now))
                .as_secs_f32()
                * 10.;
            if p < 1. {
                return (self.shown.map(|s| (s, 1. - p)), true);
            }
            self.entering = true;
            self.start = Some(now);
        } else if !self.entering {
            self.start = None;
        }
        self.shown = next;
        let alpha = self.start.map_or(1., |t| {
            (now.saturating_duration_since(t).as_secs_f32() * 10.).min(1.)
        });
        if alpha >= 1. {
            self.start = None;
            self.entering = false;
        }
        (next.map(|s| (s, alpha)), alpha < 1.)
    }
}
#[test]
fn stable_priority_pause_and_handover() {
    use isola_core::component::ComponentId;
    let mut ring = Ring::default();
    let id = |name| ItemId {
        owner: ComponentId(name),
        source: None,
    };
    let task = |priority, paused| Outline::Progress {
        priority,
        color: 1,
        paused,
        remaining: 0.7,
        running: !paused,
    };
    let now = Instant::now();
    let mut win = None;
    ring.consider(&mut win, id("a"), task(Priority::Task, false));
    ring.consider(&mut win, id("b"), task(Priority::Deadline, false));
    assert_eq!(win.unwrap().id, id("b"));
    ring.update(win, now, true);
    win = None;
    for n in ["a", "b"] {
        ring.consider(&mut win, id(n), task(Priority::Task, false));
    }
    assert_eq!(win.unwrap().id, id("b"));
    win = None;
    ring.consider(&mut win, id("b"), task(Priority::Deadline, true));
    ring.consider(&mut win, id("a"), task(Priority::Task, false));
    assert_eq!(win.unwrap().id, id("a"));
    let (sample, moving) = ring.update(win, now, true);
    assert!(moving);
    let drawn = sample.unwrap();
    assert_eq!(drawn.0.color, 1);
    assert!(drawn.0.running);
    assert_eq!(drawn.0.remaining, 0.7);
    assert_eq!(sample.unwrap().0.id, id("b"));
    assert_eq!(
        ring.update(win, now + std::time::Duration::from_millis(110), true)
            .0
            .unwrap()
            .0
            .id,
        id("a")
    );
    assert!(!ring.update(win, now, false).1);
    assert!(ring.update(None, now, true).0.is_none());
}
