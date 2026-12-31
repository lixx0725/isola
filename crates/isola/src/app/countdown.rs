//! 为每条时间线独立持有一次性任务。宿主负责等待，组件提供状态转换。
use crate::settings::Preferences;
use isola_components::time::features::timer::{Action, State};
use isola_core::{component::ComponentId, services::time::TimeSnapshot};
use isola_runtime::{
    config::Shake,
    notice::{Center, Environment, Identity, Level, Motion, Notice, Stage},
    schedule::{Key, Plan, Scheduler},
};
use std::time::{Duration, Instant};
/// 同一时间线最多运行一个倒计时。
const KEY: Key = Key(ComponentId("time"), "timer", 0);
/// 设计约定：单次取消只清理对应提醒，避免未来共享时间组件时顺带清掉闹钟。
const COMPLETION: Identity = Identity {
    owner: KEY.0,
    source: "time.timer",
    instance: 0,
};
/// 调度器和提示中心与同一时间线一起释放。
#[derive(Default)]
struct Lane {
    /// 当前可投影的快照。
    state: State,
    /// 一次性截止计划，暂停即撤销。
    scheduler: Scheduler,
    /// 完成提示过期由真实时钟控制。
    center: Center<()>,
}
/// 两条时间线的进度绝不互相换算。
#[derive(Default)]
pub(super) struct Countdown {
    /// 进入模拟期间真实任务继续计时。
    real: Lane,
    /// 退出模拟后立即丢弃。
    demo: Lane,
    /// 上一帧已发送状态，避免读秒时重复通知。
    sent: (bool, State),
    /// 识别重新冻结和推进，不能沿用另一条模拟基准。
    origin: Option<jiff::Timestamp>,
}
/// 可见状态的边沿更新，动效只消费一次。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Update {
    /// 当前来源上的业务状态。
    pub state: State,
    /// 一次性反馈。
    pub motion: Motion,
}
impl Lane {
    /// 所有动作在监听线程串行执行，避免暂停与完成重复生效。
    fn apply(&mut self, action: Action, t: &TimeSnapshot) {
        let next = self.state.apply(action, t.elapsed);
        if next == self.state {
            return;
        }
        self.scheduler.cancel(KEY);
        self.center.dismiss(COMPLETION);
        self.state = next;
        if let State::Running { .. } = next {
            self.scheduler
                .register(KEY, Plan::default().after(next.remaining(t.elapsed)), t)
                .expect("bounded positive timer");
        }
        tracing::debug!(target:"app","Countdown state changed");
    }
    /// 每次外部信号或到期唤醒时结算，返回动效和到下次唤醒的间隔。
    fn poll(
        &mut self,
        p: &Preferences,
        t: &TimeSnapshot,
        now: Instant,
        visible: bool,
    ) -> (Motion, Option<Duration>) {
        if !p.time.enabled || !p.time.timer.enabled {
            self.apply(Action::Cancel, t);
            return (Motion::None, None);
        }
        let mut due = false;
        self.scheduler.dispatch(
            t,
            None,
            |ticket| due = ticket.key == KEY,
            |_, _| tracing::warn!(target:"app","Invalid countdown schedule"),
        );
        let mut motion = Motion::None;
        let cfg = &p.time.timer.notification;
        if due {
            self.scheduler.cancel(KEY);
            self.state = State::Completed(self.state.initial());
            let mut policy = p.notice_policy(cfg.level);
            policy.enabled &= cfg.enabled && visible;
            policy.strength = policy.strength.min(match cfg.shake {
                Shake::On(v) => v as u8,
                Shake::Off => 0,
            });
            let notice = Notice {
                id: COMPLETION,
                stage: Stage::Completed,
                expires: now + cfg.lifetime(),
                content: (),
            };
            motion = self.center.post(notice, policy, environment(p), now);
            tracing::info!(target:"app",?motion,"Countdown finished");
        }
        if matches!(self.state, State::Completed(_)) {
            if visible
                && cfg.enabled
                && p.notification.enabled
                && cfg.level != Level::Silent
                && let Some(n) = self.center.current(now)
            {
                return (motion, Some(n.expires.saturating_duration_since(now)));
            }
            self.apply(Action::Cancel, t);
        }
        (Motion::None, self.scheduler.wait(t))
    }
}
/// 只在真实到期边沿查询 Windows，不在渲染路径查询。
#[cfg(all(windows, not(test)))]
pub(super) fn environment(p: &Preferences) -> Environment {
    Environment {
        quiet: isola_platform::quiet_mode(),
        reduced: p.motion.mode == isola_ui::config::MotionMode::System
            && !isola_platform::animations_enabled(),
        ..Default::default()
    }
}
/// 单元测试不依赖运行机器的演示状态。
#[cfg(test)]
pub(super) fn environment(_: &Preferences) -> Environment {
    Environment::default()
}
impl Countdown {
    /// 动作带来源标记，换源过程中迟到的点击不能操作另一条时间线。
    pub(super) fn apply(
        &mut self,
        action: Action,
        frozen: bool,
        t: &TimeSnapshot,
        p: &Preferences,
    ) {
        if t.frozen == frozen && p.time.enabled && p.time.timer.enabled {
            if frozen {
                &mut self.demo
            } else {
                &mut self.real
            }
            .apply(action, t);
        }
    }
    /// 模拟来源不主动唤醒业务时间，仍参与真实提示过期和真实任务唤醒。
    pub(super) fn poll(
        &mut self,
        p: &Preferences,
        real: &TimeSnapshot,
        active: &TimeSnapshot,
        now: Instant,
    ) -> (Option<Update>, Option<Duration>) {
        let origin = active
            .frozen
            .then(|| active.now.timestamp().checked_sub(active.elapsed).ok())
            .flatten();
        if origin != self.origin {
            self.demo = Lane::default();
            self.origin = origin;
        }
        let (motion, wait) = self.real.poll(p, real, now, !active.frozen);
        let (state, motion, wait) = if active.frozen {
            let (motion, delay) = self.demo.poll(p, active, now, true);
            (self.demo.state, motion, wait.into_iter().chain(delay).min())
        } else {
            (self.real.state, motion, wait)
        };
        let update = (self.sent != (active.frozen, state)).then_some(Update { state, motion });
        self.sent = (active.frozen, state);
        (update, wait)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isola_core::services::AppServices;
    #[test]
    fn extend_replaces_previous_wakeup() {
        let mut lane = Lane::default();
        let mut t = AppServices::default().time();
        lane.apply(Action::Start(15), &t);
        lane.apply(Action::Extend, &t);
        t.elapsed += Duration::from_secs(15);
        let p = Preferences::default();
        assert_eq!(
            lane.poll(&p, &t, Instant::now(), true).1,
            Some(Duration::from_secs(60))
        );
        lane.apply(Action::Pause, &t);
        lane.apply(Action::Extend, &t);
        assert_eq!(lane.poll(&p, &t, Instant::now(), true).1, None);
        lane.apply(Action::Resume, &t);
        assert_eq!(
            lane.poll(&p, &t, Instant::now(), true).1,
            Some(Duration::from_secs(120))
        );
    }
    #[test]
    fn hidden_tab_keeps_task_disable_releases_it() {
        let mut p = Preferences::default();
        let mut lane = Lane::default();
        let t = AppServices::default().time();
        lane.apply(Action::Start(60), &t);
        p.time.tabs.clear();
        assert_eq!(
            lane.poll(&p, &t, Instant::now(), true).1,
            Some(Duration::from_secs(60))
        );
        p.time.timer.enabled = false;
        assert_eq!(lane.poll(&p, &t, Instant::now(), true).1, None);
        assert_eq!(lane.state, State::Idle);
        p.time.timer.enabled = true;
        assert_eq!(lane.poll(&p, &t, Instant::now(), true).1, None);
    }
    #[test]
    fn completion_expires_in_real_time_and_obeys_global_policy() {
        for enabled in [true, false] {
            let mut p = Preferences::default();
            p.notification.enabled = enabled;
            p.notification.shake = Shake::On(1);
            let mut lane = Lane::default();
            let mut t = AppServices::default().time();
            t.frozen = true;
            let start = Instant::now();
            lane.apply(Action::Start(10), &t);
            assert_eq!(lane.poll(&p, &t, start, true).1, None);
            t.elapsed += Duration::from_secs(10);
            let (motion, wait) = lane.poll(&p, &t, start, true);
            assert_eq!(
                motion,
                if enabled {
                    Motion::Shake(1)
                } else {
                    Motion::None
                }
            );
            assert_eq!(wait, enabled.then_some(Duration::from_secs(5)));
            assert_eq!(lane.poll(&p, &t, start, true).0, Motion::None);
            assert_eq!(
                lane.poll(&p, &t, start + Duration::from_secs(5), true).1,
                None
            );
            assert_eq!(lane.state, State::Idle);
        }
    }
    #[test]
    fn simulated_actions_cannot_cancel_real_task() {
        let p = Preferences::default();
        let mut engine = Countdown::default();
        let real = AppServices::default().time();
        let mut demo = real.clone();
        demo.frozen = true;
        let now = Instant::now();
        engine.apply(Action::Start(30), false, &real, &p);
        engine.poll(&p, &real, &demo, now);
        engine.apply(Action::Cancel, false, &demo, &p);
        engine.apply(Action::Start(1), true, &demo, &p);
        assert_eq!(
            engine.poll(&p, &real, &demo, now).1,
            Some(Duration::from_secs(30))
        );
        let (u, _) = engine.poll(&p, &real, &real, now);
        assert_eq!(u.unwrap().state.total(), Duration::from_secs(30));
        assert_eq!(engine.demo.state, State::Idle);
    }
}
