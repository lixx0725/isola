//! 运行时事件、配置并发和模拟时间协议集成测试。
use super::*;

/// 有限等待，失败时不会拖住整个测试进程。
fn receive(rx: &async_channel::Receiver<Event>) -> Preferences {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(Event::Preferences(p)) = rx.try_recv() {
            return *p;
        }
        assert!(std::time::Instant::now() < deadline, "Update timed out");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn tray_and_file_share_one_stream() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let p = config::initialize(&path).unwrap();
    let (worker, updates) = start(path.clone(), p).unwrap();
    worker.commands.send(Signal::Toggle).unwrap();
    assert!(receive(&updates).time.milliseconds);
    worker.commands.send(Signal::Reload).unwrap();
    std::fs::write(&path, "[time]\nenabled=false\n").unwrap();
    let next = receive(&updates);
    assert!(!next.time.enabled && !next.time.milliseconds);
    drop(worker);
    assert!(updates.is_closed());
}

#[test]
fn external_edits_are_observed_after_watcher_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let p = config::initialize(&path).unwrap();
    let (worker, updates) = start(path.clone(), p).unwrap();
    worker.commands.send(Signal::Toggle).unwrap();
    assert!(receive(&updates).time.milliseconds);
    std::fs::write(&path, "[time]\nenabled=false\n").unwrap();
    assert!(!receive(&updates).time.enabled);
}

/// CLI 模拟入口和运行时共享真实文件协议，不操作用户目录。
#[test]
fn mock_updates_do_not_write_preferences() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let p = config::initialize(&path).unwrap();
    let original = std::fs::read(&path).unwrap();
    let run = |args: &[&str]| {
        crate::mock::dispatch(
            &path,
            "time",
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )
    };
    assert!(run(&["freeze", "2026-12-31T23:59:59"]).is_err());
    let (worker, events) = start(path.clone(), p).unwrap();
    assert!(!worker.initial.time().frozen);
    run(&["freeze", "2026-12-31", "23:59:59"]).unwrap();
    run(&["advance", "2s"]).unwrap();
    assert!(run(&["advance", "0s"]).is_err());
    worker.commands.send(Signal::Reload).unwrap();
    worker.commands.send(Signal::Stop).unwrap();
    drop(worker);
    let mut value = None;
    while let Ok(event) = events.try_recv() {
        if let Event::Services(clock) = event {
            value = Some(clock)
        }
    }
    let clock = value.unwrap().time();
    assert_eq!(clock.now.datetime().to_string(), "2027-01-01T00:00:01");
    assert_eq!(clock.elapsed, Duration::from_secs(2));
    assert!(run(&["status"]).is_err());
    let session = Session::new(&path);
    let _owner = session.open().unwrap();
    assert_eq!(run(&["status"]).unwrap(), "System clock");
    run(&["freeze", "2026-12-31T23:59:59.990"]).unwrap();
    run(&["advance", "10ms"]).unwrap();
    assert_eq!(run(&["resume"]).unwrap(), "System clock");
    assert_eq!(std::fs::read(&path).unwrap(), original);
}

#[test]
fn freeze_uses_configured_zone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "[system.time]\ntimezone='Asia/Shanghai'\n").unwrap();
    let session = Session::new(&path);
    let _owner = session.open().unwrap();
    let freeze = |args: &[&str]| {
        crate::mock::dispatch(
            &path,
            "time",
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )
    };
    freeze(&["freeze", "2027-01-01", "07:59:50"]).unwrap();
    let start = session.read().unwrap().unwrap();
    assert_eq!(
        start.start().timestamp().to_string(),
        "2026-12-31T23:59:50Z"
    );
    assert!(freeze(&["freeze", "2027-02-29", "07:59:50"]).is_err());
    assert_eq!(session.read().unwrap().unwrap(), start);
    std::fs::write(&path, "[system.time]\ntimezone='UTC'\n").unwrap();
    assert_eq!(freeze(&["status"]).unwrap(), "Frozen 2026-12-31T23:59:50");
}

#[test]
fn frozen_countdown_completes_without_a_window() {
    use isola_components::time::features::timer::{Action, State};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let p = config::initialize(&path).unwrap();
    let (worker, events) = start(path.clone(), p).unwrap();
    let simulate = |args: &[&str]| {
        crate::mock::dispatch(
            &path,
            "time",
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )
        .unwrap();
        worker.commands.send(Signal::Reload).unwrap();
    };
    let next = || {
        let stop = std::time::Instant::now() + Duration::from_secs(3);
        loop {
            if let Ok(Event::Timer(u)) = events.try_recv() {
                return u.state;
            }
            assert!(std::time::Instant::now() < stop);
            thread::sleep(Duration::from_millis(5));
        }
    };
    simulate(&["freeze", "2027-01-01", "07:59:50"]);
    assert_eq!(next(), State::Idle);
    worker
        .commands
        .send(Signal::Timer(Action::Start(10), true))
        .unwrap();
    assert!(matches!(next(), State::Running { .. }));
    simulate(&["advance", "10s"]);
    assert!(matches!(next(), State::Completed(_)));
    simulate(&["resume"]);
    assert_eq!(next(), State::Idle);
}

#[test]
fn alarm_and_watch_publish_without_rendering() {
    use isola_components::time::features::{alarm, stopwatch};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let p = config::initialize(&path).unwrap();
    let (worker, rx) = start(path, p).unwrap();
    worker
        .commands
        .send(Signal::Alarm(alarm::Action::Save(
            None,
            alarm::Rule {
                minute: 600,
                days: 127,
            },
            String::new(),
        )))
        .unwrap();
    worker
        .commands
        .send(Signal::Watch(
            stopwatch::Action::Start,
            std::time::Instant::now(),
        ))
        .unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(4);
    let mut seen = false;
    loop {
        match rx.try_recv() {
            Ok(Event::Alarm(data, n)) => {
                assert!(!data.failed);
                assert_eq!(n, 0);
                seen |= !data.rows.is_empty();
            }
            Ok(Event::Watch(w)) => {
                assert!(seen && w.running());
                break;
            }
            _ => thread::sleep(Duration::from_millis(5)),
        }
        assert!(std::time::Instant::now() < deadline);
    }
}
