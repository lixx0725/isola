//! 独立于窗口生命周期的单线程调度。修改任务立即打断等待，运行中的计时与闹钟共用线程内连接。
use crate::storage::{Snapshot, Store};
use isola_core::{
    alarm::entries,
    countdown::Timer,
    preferences::AlarmSettings,
    scheduler::{self, Action, Client, Event, PlanSource},
};
use jiff::ZonedDateTime;
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// 正常退出前按队列顺序完成已经提交的写操作。
pub struct Runtime {
    /// 退出信号。
    tx: mpsc::Sender<Action>,
    /// 唯一调度线程。
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = self.tx.send(Action::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
/// 后台持有 SQLite，GPUI 只持有通道。
#[cfg(test)]
pub fn start(path: PathBuf, settings: AlarmSettings) -> (Runtime, Client) {
    start_with_calendar(path, settings, Default::default())
}
/// 先装入年表再检查离线期间错过的闹钟。
pub fn start_with_calendar(
    path: PathBuf,
    settings: AlarmSettings,
    holidays: isola_core::calendar::Holidays,
) -> (Runtime, Client) {
    let (tx, rx) = mpsc::channel();
    let (out, events) = async_channel::unbounded();
    let worker = thread::spawn(move || run(&path, rx, out, settings, holidays));
    (
        Runtime {
            tx: tx.clone(),
            worker: Some(worker),
        },
        Client {
            actions: tx,
            events,
        },
    )
}
/// 仅在计时状态改变时同步数据库。写入失败时保留最新任务，重试时重新换算时间。
#[derive(Default)]
struct Timers {
    /// 单调时钟上的完成和释放节点。
    schedule: scheduler::CountdownSchedule,
    /// 最近一次用户提交的状态。
    current: Option<Timer>,
    /// 启动恢复只能发生一次，用户启动新任务后旧数据立即失效。
    initialized: bool,
    /// 保存失败后在单调时间上重试。
    retry: Option<Instant>,
}
impl Timers {
    /// 先恢复任务，再投递界面，已过期任务只清理。
    fn restore(&mut self, db: &Store, out: &async_channel::Sender<Event>) {
        if self.initialized {
            return;
        }
        let Ok(saved) = db.timer() else {
            tracing::warn!(target: "storage", "Countdown recovery failed");
            return;
        };
        self.initialized = true;
        if let Some(saved) = saved {
            self.current = saved.restore(Instant::now(), jiff::Timestamp::now().as_millisecond());
            if let Some(timer) = self.current {
                self.schedule.replace(timer.deadline());
                let _ = out.try_send(Event::Restored(timer));
                tracing::info!(target: "time.timer", paused = timer.paused(), "Countdown restored");
            } else {
                self.persist(Some(db));
            }
        }
    }
    /// 暂停时保留剩余量，结束时删除快照。
    fn persist(&mut self, db: Option<&Store>) {
        let now = Instant::now();
        let snapshot = self
            .current
            .and_then(|t| t.checkpoint(now, jiff::Timestamp::now().as_millisecond()));
        if db.is_some_and(|db| db.save_timer(snapshot).is_ok()) {
            self.retry = None;
        } else {
            if self.retry.is_none() {
                tracing::warn!(target: "storage", "Countdown checkpoint unavailable");
            }
            self.retry = Some(now + Duration::from_secs(5));
        }
    }
    /// 窗口隐藏或未绘制时仍处理完成和释放。
    fn poll(&mut self, db: Option<&Store>, out: &async_channel::Sender<Event>) {
        let now = Instant::now();
        while let Some(event) = self.schedule.poll(now) {
            if matches!(event, Event::Completed(..)) {
                self.current = None;
                self.persist(db);
            }
            let _ = out.try_send(event);
        }
        if self.retry.is_some_and(|t| t <= now) {
            self.persist(db)
        }
    }
}
/// 主循环只等待最近的有效节点。数据库提交失败后沿用最后确认的快照。
fn run(
    path: &Path,
    rx: mpsc::Receiver<Action>,
    out: async_channel::Sender<Event>,
    mut settings: AlarmSettings,
    mut holidays: isola_core::calendar::Holidays,
) {
    let mut db = None;
    let mut state = Snapshot::default();
    let mut timers = Timers::default();
    let mut command = Some(Action::Reload);
    let mut retry = None;
    // 同时到期的项目逐个获得完整处理窗口。普通计划刷新不重置起点。
    let mut front = None;
    let mut started = Instant::now();
    let mut compact = false;
    let mut timeout;
    loop {
        let now = ZonedDateTime::now();
        let sec = now.timestamp().as_second();
        let mut source = PlanSource::Tick;
        let due = state
            .rows
            .iter()
            .any(|a| a.rule.enabled && a.scheduled.is_some_and(|d| d <= sec))
            || state.deferred.first().is_some_and(|a| a.token.wake <= sec);
        let automatic = settings.phase(started.elapsed().as_secs()).0
            == isola_core::reminder::Phase::Missed
            && command.is_none()
            && compact
            && retry.is_none()
            && front.is_some();
        if automatic && let Some(token) = front {
            command = Some(Action::Respond(token, isola_core::reminder::Response::Stop));
        }
        let response = matches!(command, Some(Action::Respond(..)));
        let requested = matches!(
            command,
            Some(Action::Save(..) | Action::Delete(..) | Action::Skip(..) | Action::Reload)
        );
        if let Some(Action::Calendar(ref data)) = command {
            holidays = (**data).clone();
        }
        if command.is_some() || retry.map_or(due, |t| Instant::now() >= t) {
            let result = (|| {
                if db.is_none() || matches!(command, Some(Action::Reload)) {
                    let mut store = Store::open(path)?;
                    store.use_calendar(holidays.clone());
                    db = Some(store);
                }
                let store = db.as_mut().expect("database opened");
                timers.restore(store, &out);
                store.update(command.as_ref(), &now, settings.snooze_minutes)
            })();
            match result {
                Ok(next) => {
                    if retry.take().is_some() {
                        source = PlanSource::Recovered;
                        tracing::info!(target: "storage", "Alarm storage recovered");
                    }
                    if requested {
                        source = if matches!(command, Some(Action::Skip(_))) {
                            PlanSource::Skipped
                        } else {
                            PlanSource::Committed
                        };
                    }
                    if automatic && let Some(item) = state.alerts.first() {
                        let _ = out.try_send(Event::Missed(item.alarm));
                        tracing::info!(target:"time.alarm","Reminder expired");
                    }
                    if next.deferred != state.deferred {
                        let _ = out.try_send(Event::Deferred(next.deferred.clone()));
                    }
                    if response || next.alerts != state.alerts {
                        tracing::info!(target: "time.alarm", count = next.alerts.len(), "Active reminders changed");
                        let _ = out.try_send(Event::Alerts(next.alerts.clone()));
                    }
                    if let Some(action) = &command {
                        let operation = match action {
                            Action::Save(..) => "save",
                            Action::Delete(_) => "delete",
                            Action::Skip(..) => "skip",
                            Action::Respond(..) if automatic => "expire",
                            Action::Respond(_, isola_core::reminder::Response::Stop) => "stop",
                            Action::Respond(..) => "snooze",
                            _ => "reload",
                        };
                        tracing::info!(target: "time.alarm", operation, count = next.rows.len(), "Alarm plan committed");
                    }
                    state = next;
                }
                Err(error) => {
                    if retry.is_none() || command.is_some() {
                        tracing::warn!(target: "storage", error_code = %error, "Alarm transaction failed");
                    }
                    retry = Some(Instant::now() + Duration::from_secs(5));
                    if command.is_some() {
                        let _ = out.try_send(if response {
                            Event::ResponseFailed
                        } else {
                            Event::Failed
                        });
                    }
                }
            }
        }
        let key = state.alerts.first().map(|a| a.token);
        if front != key {
            front = key;
            started = Instant::now();
            compact = false;
        }
        timeout = None;
        if let Some(token) = front {
            use isola_core::reminder::Phase;
            let (phase, at) = settings.phase(started.elapsed().as_secs());
            let small = phase != Phase::Takeover;
            if compact != small {
                compact = small;
                let _ = out.try_send(Event::Compact(token, small));
            }
            if retry.is_none() {
                timeout = at
                    .map(|s| started + Duration::from_secs(s))
                    .or_else(|| (phase == Phase::Missed).then_some(started));
            }
        }
        let plan = entries(&state.rows, &now);
        let wall = scheduler::boundary(&plan, sec, settings.lead_seconds())
            .into_iter()
            .chain(
                state
                    .deferred
                    .iter()
                    .map(|a| a.token.wake)
                    .filter(|t| *t > sec),
            )
            .min();
        if out.try_send(Event::Plan(plan, source)).is_err() {
            return;
        }
        loop {
            timers.poll(db.as_ref(), &out);
            let next = timers
                .schedule
                .next_at()
                .into_iter()
                .chain(timeout)
                .chain(timers.retry)
                .chain(retry)
                .min();
            let delay = scheduler::wait(
                wall,
                jiff::Timestamp::now().as_millisecond(),
                next,
                Instant::now(),
            );
            let event = match delay {
                None => rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                // Windows 休眠期间等待超时可能暂停。限制单次阻塞，恢复后重新核对两种时钟。
                Some(d) => rx.recv_timeout(d.min(Duration::from_secs(5))),
            };
            match event {
                Ok(Action::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    if timers.retry.is_some() || timers.current.is_some() {
                        timers.persist(db.as_ref());
                    }
                    return;
                }
                Ok(Action::Hold(hold)) => timers.schedule.set_hold(hold),
                Ok(Action::RememberTimer(n)) => {
                    if db
                        .as_ref()
                        .is_none_or(|store| store.remember_timer(n).is_err())
                    {
                        tracing::warn!(target:"time.timer","Timer draft unavailable");
                    }
                }
                Ok(Action::AlarmSettings(next)) => {
                    settings = next;
                    command = None;
                    break;
                }
                Ok(Action::Timer(task)) => {
                    timers.initialized = true;
                    timers.current = task;
                    timers.schedule.replace(task.and_then(Timer::deadline));
                    timers.persist(db.as_ref());
                }
                Ok(other) => {
                    command = Some(other);
                    break;
                }
                // 尚未到达墙上时间节点时只检查计时，不重建计划或唤醒窗口。
                Err(mpsc::RecvTimeoutError::Timeout)
                    if timeout.is_none_or(|t| Instant::now() < t)
                        && wall.is_none_or(|t| jiff::Timestamp::now().as_second() < t)
                        && retry.is_none_or(|t| Instant::now() < t)
                        && jiff::Timestamp::now().as_second() >= sec =>
                {
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    command = None;
                    break;
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use isola_core::{alarm::Rule, countdown::TimerId};
    #[test]
    fn worker_runs_without_a_window() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db");
        let (runtime, c) = start(path.clone(), AlarmSettings::default());
        assert!(matches!(
            c.events.recv_blocking(),
            Ok(Event::Plan(_, PlanSource::Committed))
        ));
        let r = Rule {
            minute: 450,
            days: 127,
            label: "测试".into(),
            enabled: true,
        };
        c.actions.send(Action::Save(None, r)).unwrap();
        assert!(
            matches!(c.events.recv_blocking(),Ok(Event::Plan(v,PlanSource::Committed)) if v.len()==1)
        );
        c.actions
            .send(Action::Delete(isola_core::alarm::AlarmId(999)))
            .unwrap();
        assert!(matches!(c.events.recv_blocking(), Ok(Event::Failed)));
        assert!(
            matches!(c.events.recv_blocking(),Ok(Event::Plan(v,PlanSource::Tick)) if v.len()==1)
        );
        let id = TimerId::default();
        let now = Instant::now();
        c.actions
            .send(Action::Timer(Timer::start(
                id,
                1,
                now - Duration::from_secs(1),
            )))
            .unwrap();
        assert!(matches!(c.events.recv_blocking(),Ok(Event::Completed(_,t)) if t==now));
        drop(runtime);
        assert_eq!(
            Store::open(&path)
                .unwrap()
                .update(None, &ZonedDateTime::now(), 10)
                .unwrap()
                .rows
                .len(),
            1
        );
    }
}

#[test]
fn paused_checkpoint_round_trip_and_cancel() {
    use isola_core::countdown::TimerId;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("isola.db");
    let (runtime, client) = start(path.clone(), AlarmSettings::default());
    let t = Instant::now();
    let mut timer = Timer::start(TimerId::default(), 90, t).unwrap();
    timer.toggle(t + Duration::from_secs(15));
    client.actions.send(Action::Timer(Some(timer))).unwrap();
    drop(runtime);
    let (runtime, client) = start(path.clone(), AlarmSettings::default());
    let Event::Restored(timer) = client.events.recv_blocking().unwrap() else {
        panic!("expected restored countdown")
    };
    assert!(timer.paused());
    assert_eq!(timer.seconds(Instant::now()), 75);
    client.actions.send(Action::Timer(None)).unwrap();
    drop(runtime);
    assert!(Store::open(&path).unwrap().timer().unwrap().is_none());
}

#[test]
fn restart_delivers_and_acknowledges_one_pending_alert() {
    use isola_core::{alarm::Rule, reminder::Response};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("isola.db");
    // 用固定时刻准备一条尚未确认的提醒，不依赖主机当前时区。
    let before = "2026-12-26T07:29:00Z[UTC]".parse().unwrap();
    let due = "2026-12-26T07:30:00Z[UTC]".parse().unwrap();
    let mut db = Store::open(&path).unwrap();
    let add = Action::Save(
        None,
        Rule {
            minute: 450,
            days: 0,
            enabled: true,
            label: String::new(),
        },
    );
    db.update(Some(&add), &before, 10).unwrap();
    db.update(None, &due, 10).unwrap();
    drop(db);
    let (runtime, c) = start(path.clone(), AlarmSettings::default());
    let Event::Alerts(items) = c.events.recv_blocking().unwrap() else {
        panic!("expected pending alarm")
    };
    assert_eq!(items.len(), 1);
    assert!(matches!(c.events.recv_blocking(), Ok(Event::Plan(..))));
    c.actions
        .send(Action::Respond(items[0].token, Response::Stop))
        .unwrap();
    assert!(matches!(c.events.recv_blocking(),Ok(Event::Alerts(v)) if v.is_empty()));
    drop(runtime);
    let (_runtime, c) = start(path, AlarmSettings::default());
    assert!(matches!(c.events.recv_blocking(), Ok(Event::Plan(..))));
}

/// 不依赖渲染帧或用户输入，自动到期只清理本次发生。
#[test]
fn timeout_commits_before_missed_event() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("isola.db");
    let mut db = Store::open(&path).unwrap();
    let before = "2026-12-26T07:29:00Z[UTC]".parse().unwrap();
    let due = "2026-12-26T07:30:00Z[UTC]".parse().unwrap();
    let add = Action::Save(
        None,
        isola_core::alarm::Rule {
            minute: 450,
            days: 0,
            enabled: true,
            label: String::new(),
        },
    );
    db.update(Some(&add), &before, 10).unwrap();
    db.update(None, &due, 10).unwrap();
    drop(db);
    let (runtime, c) = start(
        path.clone(),
        AlarmSettings {
            takeover_seconds: 0,
            marker_seconds: 0,
            ..Default::default()
        },
    );
    let end = Instant::now() + Duration::from_secs(3);
    let mut compact = false;
    let mut missed = false;
    while Instant::now() < end {
        match c.events.try_recv() {
            Ok(Event::Compact(_, true)) => compact = true,
            Ok(Event::Missed(_)) => {
                missed = true;
                break;
            }
            _ => thread::sleep(Duration::from_millis(5)),
        }
    }
    assert!(compact && missed);
    drop(runtime);
    assert!(
        Store::open(&path)
            .unwrap()
            .update(None, &due, 10)
            .unwrap()
            .alerts
            .is_empty()
    );
}
