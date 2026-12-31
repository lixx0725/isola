//! 单线程串行化到期、磁盘通知和托盘命令。文件监听回调不读盘。
//! 设计约定：UI 显隐不停止任务。读秒由视图采样，只将状态变化和一次性反馈投递给主线程。
use crate::settings::Preferences;
use crate::{app::action::Action, config, mock::session::Session};
use isola_components::time::features::{alarm, stopwatch};
use isola_core::services::AppServices;
use notify::{RecursiveMode, Watcher};
use std::{
    io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

/// 后台只发布已验证的快照，UI 不读取文件。
pub(crate) enum Event {
    /// 后台只发送完成的天气快照。
    #[cfg(windows)]
    Weather(Box<isola_components::weather::Snapshot>),
    /// 闹钟列表与一次性提醒强度。
    Alarm(alarm::Snapshot, u8),
    /// 秒表只在操作或禁用时发布。
    Watch(stopwatch::Watch),
    /// 动作或到期改变了可见快照。
    Timer(super::countdown::Update),
    /// 设置事务成功或用户保存了有效文件。
    Preferences(Box<Preferences>),
    /// 完整服务快照，接收方无需区分数据来源。
    Services(AppServices),
}
/// 写入、重读和生命周期控制命令。
pub(crate) enum Signal {
    /// 天气命令交独立线程执行，不能阻塞到时处理。
    #[cfg(windows)]
    Weather(isola_components::weather::Action),
    /// 设置窗口复用配置事务。结果只返回发起者。
    #[cfg(windows)]
    Configure(crate::settings::Edit, async_channel::Sender<bool>),
    /// 用户编辑真实闹钟。
    Alarm(alarm::Action),
    /// 秒表使用真实单调时间。
    Watch(stopwatch::Action, std::time::Instant),
    /// 第二项标记输入来自冻结时间线。
    Timer(isola_components::time::features::timer::Action, bool),
    /// 编辑器可能连续写入多次。
    Changed,
    /// CLI 已完成提交。
    Reload,
    /// 托盘按钮切换精度。
    Toggle,
    /// 应用退出。
    Stop,
}
/// 持有停止句柄，不依赖 watcher 自身释放发送端。
pub(crate) struct Monitor {
    /// 初始化和恢复共用同一个真实时钟。
    pub(crate) initial: AppServices,
    /// 唤醒文件线程。
    pub(crate) commands: mpsc::Sender<Signal>,
    /// 应用退出时回收。
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Monitor {
    fn drop(&mut self) {
        let _ = self.commands.send(Signal::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
/// 监听目录以支持编辑器先写临时文件再替换的保存方式。
fn watch(path: &Path, tx: mpsc::Sender<Signal>) -> Option<notify::RecommendedWatcher> {
    let target = path.to_owned();
    let folder = path.with_file_name("holidays");
    let holidays = folder.clone();
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        if let Ok(event) = result
            && !event.kind.is_access()
            && (event.paths.contains(&target)
                || event.paths.iter().any(|p| p.starts_with(&holidays)))
        {
            let _ = tx.send(Signal::Changed);
        }
    })
    .ok()?;
    watcher
        .watch(path.parent()?, RecursiveMode::NonRecursive)
        .ok()?;
    if folder.is_dir() {
        let _ = watcher.watch(&folder, RecursiveMode::NonRecursive);
    }
    Some(watcher)
}
/// 监听就绪后主动补读，覆盖初始读取与注册监听之间的修改。
pub(crate) fn start(
    path: PathBuf,
    mut last: Preferences,
) -> io::Result<(Monitor, async_channel::Receiver<Event>)> {
    let session = Session::new(&path);
    let owner = session
        .open()
        .map_err(|_| tracing::warn!(target:"app","Live time simulation unavailable"))
        .ok();
    let (commands, rx) = mpsc::channel();
    let tx = commands.clone();
    let (out, updates) = async_channel::unbounded();
    let mut sources = crate::mock::Sources::default();
    let initial = sources
        .real
        .clone()
        .with_zone(last.system.time.zone().ok().flatten());
    let worker = thread::Builder::new()
        .name("isola-runtime".into())
        .spawn(move || {
            let active_session = owner;

            let directory = path.with_file_name("holidays");
            let _ = std::fs::create_dir_all(&directory);
            let mut files = super::holidays::AnnualFiles::default();
            let watcher = watch(&path, tx);
            let mut holidays = std::sync::Arc::new(isola_core::calendar::Holidays::default());
            if let Some(h) = files.refresh(&directory) {
                holidays = std::sync::Arc::new(h);
                let _ = out.send_blocking(Event::Services(sources.current().with_holidays(holidays.clone()).with_zone(last.system.time.zone().ok().flatten())));
            }
            if watcher.is_none() {
                tracing::warn!(target:"config","File watcher unavailable");
            }
            let mut dirty = Some(std::time::Instant::now());
            let file = path.with_file_name("isola.db");
            let mut alarms = super::alarms::Store::open(&file).ok();
            #[cfg(windows)]
            let weather = crate::weather::start(path.clone(), out.clone(), last.weather.clone());
            let mut saved = false;
            let mut upcoming = None;
            let mut reminder = super::reminder::Reminder::default();
            let mut missed = Vec::<String>::new();
            let mut publish = true;
            let mut resuming = true;
            let mut watch_state = stopwatch::Watch::default();
            let mut timer = super::countdown::Countdown::default();
            loop {
                let now = std::time::Instant::now();
                let real = sources.real.time();
                let active = sources.current().time();
                let enabled = last.time.enabled && last.time.alarm.enabled;
                let mut wait_alarm = None;
                let mut strength = 0;
                if enabled && let Some(db) = alarms.as_mut() {
                    let local = sources
                        .real
                        .clone()
                        .with_zone(last.system.time.zone().ok().flatten())
                        .time()
                        .now;
                    let cfg = &last.time.alarm;
                    db.snooze = isola_components::time::seconds(&cfg.snooze).unwrap_or(300) as i64;
                    if db.undo.as_ref().is_some_and(|(until, ..)| *until <= now) {
                        db.undo = None;
                        publish = true;
                    }
                    let result = db.calendar(holidays.clone(), &local).and_then(|()| if resuming { db.resume(&local) } else { Ok(()) });
                    resuming = false;
                    let was = reminder.exclusive();
                    let (repeat, expired) = reminder.tick(now);
                    publish |= expired || was != reminder.exclusive() || repeat;
                    match result.and_then(|()| {
                        if expired {
                            missed.extend(db.expire(&local)?);
                            if missed.len() > 32 {
                                missed.drain(..missed.len() - 32);
                            }
                        }
                        db.poll(&local)
                    }) {
                        Ok(fired) => {
                            publish |= fired;
                            if fired {
                                reminder.start(now, cfg);
                            }
                            let ringing = db.rows.iter().any(|r| r.ringing);
                            if !ringing {
                                reminder = Default::default();
                            }
                            if (fired || repeat)
                                && ringing
                                && !active.frozen
                                && last.notification.enabled
                                && let isola_runtime::notice::Motion::Shake(n) = last
                                    .notice_policy(isola_runtime::notice::Level::Important)
                                    .motion(super::countdown::environment(&last))
                            {
                                strength = n;
                            }
                            if (fired||repeat) && ringing{
                                tracing::info!(target:"app",repeat,strength,"Alarm feedback evaluated");
                            }
                            let ms = local.timestamp().as_millisecond();
                            let lead = isola_components::time::seconds(&last.time.alarm.advance)
                                .unwrap_or_default() as i64
                                * 1000;
                            let (next, boundary) = db.announcement(ms, lead);
                            publish |= next != upcoming;
                            upcoming = next;
                            wait_alarm = db
                                .wait(ms)
                                .into_iter()
                                .chain(boundary)
                                .chain(reminder.wait(now))
                                .chain(
                                    db.undo
                                        .as_ref()
                                        .map(|(t, ..)| t.saturating_duration_since(now)),
                                )
                                .min();
                        }
                        Err(_) => {
                            alarms = None;
                            publish = true;
                        }
                    }
                }
                if publish {
                    let data = if !enabled {
                        alarm::Snapshot::default()
                    } else if let Some(db) = &alarms {
                        alarm::Snapshot {
                            shake_ms: last.time.alarm.shake_ms().unwrap_or(600),
                            exclusive: reminder.exclusive(),
                            missed: missed.clone(),
                            undo: db.undo.as_ref().map(|(_, _, s)| *s),
                            snooze: last.time.alarm.snooze.clone(),
                            upcoming,
                            saved,
                            ..db.snapshot(last.notification.enabled)
                        }
                    } else {
                        alarm::Snapshot {
                            failed: true,
                            ..Default::default()
                        }
                    };
                    if out.send_blocking(Event::Alarm(data, strength)).is_err() {
                        break;
                    }
                    publish = false;
                    saved = false;
                }
                let (update, wait) = timer.poll(&last, &real, &active, now);
                if let Some(update) = update
                    && out.send_blocking(Event::Timer(update)).is_err()
                {
                    break;
                }
                // 设计约定：防抖和到期共用等待点。计时唤醒不能触发无关的磁盘读取。
                let signal = if dirty.is_some_and(|deadline| deadline <= now) {
                    Signal::Reload
                } else if let Some(timeout) = wait
                    .into_iter()
                    .chain(wait_alarm)
                    .chain(dirty.map(|d| d.saturating_duration_since(now)))
                    .min()
                {
                    match rx.recv_timeout(timeout) {
                        Ok(s) => s,
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(_) => break,
                    }
                } else if let Ok(s) = rx.recv() {
                    s
                } else {
                    break;
                };
                let result = match signal {
                    Signal::Watch(action, at) => {
                        if last.time.enabled && last.time.stopwatch.enabled {
                            watch_state.apply(action, at);
                            if out
                                .send_blocking(Event::Watch(watch_state.clone()))
                                .is_err()
                            {
                                break;
                            }
                        }
                        continue;
                    }
                    Signal::Alarm(action) => {
                        if let alarm::Action::Inspect(inside) = action {
                            reminder.inspect(inside, std::time::Instant::now());
                            continue;
                        }
                        if matches!(action, alarm::Action::Collapse) {
                            reminder.collapse(std::time::Instant::now(), &last.time.alarm);
                            publish = true;
                            continue;
                        }
                        if matches!(action, alarm::Action::Seen) {
                            missed.clear();
                            publish = true;
                            continue;
                        }
                        if matches!(action, alarm::Action::Retry) {
                            alarms = super::alarms::Store::open(&file).ok();
                            publish = true;
                            continue;
                        }
                        if enabled
                            && !sources.current().time().frozen
                            && let Some(db) = alarms.as_mut()
                        {
                            let local = sources
                                .real
                                .clone()
                                .with_zone(last.system.time.zone().ok().flatten())
                                .time()
                                .now;
                            saved = matches!(action, alarm::Action::Save(..));
                            if db.apply(action, &local).is_err() {
                                saved = false;
                                alarms = None;
                            }
                            publish = true;
                        }
                        continue;
                    }
                    Signal::Changed => {
                        dirty = Some(std::time::Instant::now() + Duration::from_millis(150));
                        continue;
                    }
                    Signal::Stop => break,
                    #[cfg(windows)]
                    Signal::Weather(action) => {
                        let _ = weather.send(crate::weather::Command::Action(action));
                        continue;
                    }
                    Signal::Timer(action, frozen) => {
                        let t = sources.current().time();
                        timer.apply(action, frozen, &t, &last);
                        continue;
                    }
                    Signal::Reload => {
                        if let Some(h) = files.refresh(&directory) {
                            holidays = std::sync::Arc::new(h);
                            publish = true;
                            let services = sources.current().with_holidays(holidays.clone()).with_zone(last.system.time.zone().ok().flatten());
                            if out.send_blocking(Event::Services(services)).is_err() { break; }
                        }
                        if active_session.is_some() {
                            match sources.reload(&session) {
                                Ok(Some(services)) => {
                                    if out
                                        .send_blocking(Event::Services(
                                            services.with_holidays(holidays.clone())
                                                .with_zone(last.system.time.zone().ok().flatten()),
                                        ))
                                        .is_err()
                                    {
                                        break;
                                    }
                                }
                                Ok(_) => {}
                                Err(_) => tracing::warn!(target:"app","Invalid mock snapshot"),
                            }
                        }
                        config::initialize(&path)
                    }
                    #[cfg(windows)]
                    Signal::Configure(edit, reply) => {
                        let result = Action::Apply(crate::settings::Source::Settings, vec![edit])
                            .dispatch(&path);
                        let _ = reply.try_send(result.is_ok());
                        result
                    }
                    Signal::Toggle => Action::ToggleMilliseconds.dispatch(&path),
                };
                dirty = None;
                match result {
                    Ok(next) if next != last => {
                        #[cfg(windows)]
                        crate::logging::configure(&next.log);
                        #[cfg(windows)]
                        let weather_changed = last.weather != next.weather;
                        if next.system != last.system
                            && out
                                .send_blocking(Event::Services(
                                    sources
                                        .current().with_holidays(holidays.clone())
                                        .with_zone(next.system.time.zone().ok().flatten()),
                                ))
                                .is_err()
                        {
                            break;
                        }
                        if watch_state.active
                            && (!next.time.enabled || !next.time.stopwatch.enabled)
                        {
                            watch_state = Default::default();
                            let _ = out.send_blocking(Event::Watch(watch_state.clone()));
                        }
                        if !next.time.enabled || !next.time.alarm.enabled {
                            resuming = true;
                            reminder = Default::default();
                        }
                        publish = true;
                        last = next.clone();
                        if out
                            .send_blocking(Event::Preferences(Box::new(next)))
                            .is_err()
                        {
                            break;
                        }
                        // 先让桌面切换数据源，再发布命中缓存的首份天气，避免首帧被旧配置过滤。
                        #[cfg(windows)]
                        if weather_changed { let _ = weather.send(crate::weather::Command::Configure(last.weather.clone())); }
                        tracing::info!(target:"config","Preferences updated");
                    }
                    Ok(_) => {}
                    Err(error) => {
                        tracing::warn!(target:"config",%error,"Keeping last valid settings")
                    }
                }
            }
        })?;
    Ok((
        Monitor {
            initial,
            commands,
            worker: Some(worker),
        },
        updates,
    ))
}

#[cfg(test)]
#[path = "runtime_tests.rs"]
mod tests;
