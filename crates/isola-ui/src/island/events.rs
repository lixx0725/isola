//! 调度事件统一分发。窗口隐藏时仍接收计划、到期与释放事件。
use crate::*;
use isola_core::scheduler::{Event, PlanSource};
impl Island {
    /// 仅接受与当前计时标识和截止时间都一致的完成事件。
    pub(crate) fn event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Plan(rows, source) => {
                self.alarms.sampled = None;
                self.alarms.rows = rows;
                if source == PlanSource::Recovered && self.alarms.edit.is_none() {
                    self.alarms.failed = false;
                }
                if source == PlanSource::Skipped {
                    self.alarms.busy = false;
                    self.alarms.failed = false;
                }
                if source == PlanSource::Committed {
                    self.alarms.failed = false;
                    self.alarms.busy = false;
                    self.alarms.edit = None;
                }
                self.alarms.offset = self
                    .alarms
                    .offset
                    .min(self.alarms.rows.len().saturating_sub(3));
            }
            Event::Failed => {
                self.alarms.busy = false;
                self.alarms.failed = true;
            }
            Event::Completed(id, end) => {
                if self.timer.and_then(Timer::deadline) != Some((id, end)) {
                    return;
                }
                self.completed = Some(end);
                if self.quick_page == Countdown {
                    self.hide_preview();
                }
                tracing::info!(target: "time.timer", "Countdown completed");
                self.wake = None;
            }
            Event::Release(id, end) => {
                if self.timer.and_then(Timer::deadline) == Some((id, end)) {
                    self.release_expired();
                }
            }
            Event::Deferred(items) => {
                self.alarms.deferred = items;
                self.alarms.sampled = None;
            }
            Event::Restored(timer) => {
                if self.serial == TimerId::default() && self.timer.is_none() {
                    self.timer = Some(timer);
                    self.wake = None;
                }
            }
            Event::ResponseFailed => self.alert.failed(),
            Event::Alerts(queue) => {
                self.hide_preview();
                self.hover_target = Default::default();
                for light in &mut self.lights {
                    light.target(0., Instant::now());
                }
                self.release_expired();
                self.last = None;
                self.alert.replace(queue);
                self.policy_at = None;
                self.wake = None;
            }
        }
        cx.notify()
    }
}
