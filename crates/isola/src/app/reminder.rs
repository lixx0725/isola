//! 仅负责一次提醒的可见性。到期计划归 SQLite，显示时间使用单调时钟。
use isola_components::time::{AlarmPreferences, seconds};
use std::time::{Duration, Instant};
/// 同一批到达只触发一次接管和一次补震。
#[derive(Default)]
pub(super) struct Reminder {
    /// 最多暂停一分钟，窗口意外隐藏丢失离开事件时仍能释放。
    inspecting: Option<Instant>,
    /// 补震截止点，退出独占时取消。
    repeat: Option<Instant>,
    /// 独占截止点。
    focus: Option<Instant>,
    /// 收起并推进计划的截止点。
    end: Option<Instant>,
}
impl Reminder {
    /// 新到达的任务刷新一批提醒，过期补震不重放。
    pub fn start(&mut self, now: Instant, cfg: &AlarmPreferences) {
        self.inspecting = None;
        let duration = |s: &str| Duration::from_secs(seconds(s).unwrap_or(1));
        let focus = now + duration(&cfg.focus_duration);
        self.focus = Some(focus);
        self.end = Some(focus + duration(&cfg.compact_duration));
        let repeat = now + duration(&cfg.shake_interval);
        self.repeat = (cfg.repeat_shake && repeat < focus).then_some(repeat);
    }
    /// 主动退出不删除提醒。
    pub fn collapse(&mut self, now: Instant, cfg: &AlarmPreferences) {
        self.inspecting = None;
        if self.focus.take().is_some() {
            self.end =
                Some(now + Duration::from_secs(seconds(&cfg.compact_duration).unwrap_or(60)));
        }
        self.repeat = None;
    }
    /// 交互时停止补震。离开后继续消耗原来剩余的时间。
    pub fn inspect(&mut self, inside: bool, now: Instant) {
        if inside && self.end.is_some() {
            self.inspecting.get_or_insert(now);
            self.repeat = None;
        } else if let Some(start) = self.inspecting.take() {
            let delta = now
                .saturating_duration_since(start)
                .min(Duration::from_secs(60));
            self.focus = self.focus.map(|v| v + delta);
            self.end = self.end.map(|v| v + delta);
        }
    }
    /// 返回是否需要补震和是否到期。
    pub fn tick(&mut self, now: Instant) -> (bool, bool) {
        if let Some(at) = self.inspecting {
            if now.saturating_duration_since(at) < Duration::from_secs(60) {
                return (false, false);
            }
            self.inspect(false, now);
        }
        if self.end.is_some_and(|t| now >= t) {
            *self = Self::default();
            return (false, true);
        }
        if self.focus.is_some_and(|t| now >= t) {
            self.focus = None;
            self.repeat = None;
        }
        let shake = self.repeat.is_some_and(|t| now >= t);
        if shake {
            self.repeat = None;
        }
        (shake, false)
    }
    /// 位于独占时间段内。
    pub fn exclusive(&self) -> bool {
        self.focus.is_some()
    }
    /// 等待最近边沿，静止时不占用帧。
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        if let Some(at) = self.inspecting {
            return Some((at + Duration::from_secs(60)).saturating_duration_since(now));
        }
        [self.focus, self.repeat, self.end]
            .into_iter()
            .flatten()
            .min()
            .map(|t| t.saturating_duration_since(now))
    }
}
#[test]
fn reminder_edges() {
    let mut r = Reminder::default();
    let start = Instant::now();
    let at = |s| start + Duration::from_secs(s);
    let cfg = AlarmPreferences::default();
    r.start(start, &cfg);
    assert_eq!(r.wait(start), Some(Duration::from_secs(5)));
    assert_eq!(r.tick(at(5)), (true, false));
    assert_eq!(r.tick(at(6)), (false, false));
    r.tick(at(15));
    assert!(!r.exclusive());
    assert_eq!(r.tick(at(75)), (false, true));
    assert_eq!(r.wait(at(76)), None);
    r.start(start, &cfg);
    r.collapse(at(3), &cfg);
    assert_eq!(r.tick(at(5)), (false, false));
    assert_eq!(r.tick(at(63)), (false, true));
    r.start(start, &cfg);
    assert_eq!(r.tick(at(90)), (false, true));
}
#[test]
fn inspecting_pauses_timeout_but_cannot_leave_a_stuck_reminder() {
    let now = Instant::now();
    let at = |s| now + Duration::from_secs(s);
    let mut r = Reminder::default();
    r.start(now, &AlarmPreferences::default());
    r.inspect(true, at(2));
    assert_eq!(r.tick(at(20)), (false, false));
    assert!(r.exclusive());
    r.inspect(false, at(22));
    r.tick(at(35));
    assert!(!r.exclusive());
    assert_eq!(r.tick(at(95)), (false, true));
    r.start(now, &AlarmPreferences::default());
    r.inspect(true, at(1));
    assert_eq!(r.tick(at(136)), (false, true));
}
#[test]
fn repeat_obeys_policy_and_focus_boundary() {
    let mut cfg = AlarmPreferences {
        repeat_shake: false,
        ..Default::default()
    };
    let now = Instant::now();
    let mut r = Reminder::default();
    r.start(now, &cfg);
    assert_eq!(r.wait(now), Some(Duration::from_secs(15)));
    cfg.repeat_shake = true;
    cfg.focus_duration = "3s".into();
    r.start(now, &cfg);
    assert_eq!(r.wait(now), Some(Duration::from_secs(3)));
    assert_eq!(r.tick(now + Duration::from_secs(5)), (false, false));
}
