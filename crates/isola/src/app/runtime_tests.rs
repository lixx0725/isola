//! 运行时事件、配置并发和模拟时间协议集成测试。
use super::*;

/// 有限等待，失败时不会拖住整个测试进程。
fn receive(rx: &async_channel::Receiver<Event>) -> Preferences {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(Event::Preferences(p)) = rx.try_recv() {
            return p;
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

use isola_core::services::time::Clock;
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
    run(&["freeze", "2026-12-31T23:59:59"]).unwrap();
    run(&["advance", "2s"]).unwrap();
    assert!(run(&["advance", "0s"]).is_err());
    worker.commands.send(Signal::Reload).unwrap();
    worker.commands.send(Signal::Stop).unwrap();
    drop(worker);
    let mut value = None;
    while let Ok(event) = events.try_recv() {
        if let Event::Clock(clock) = event {
            value = clock
        }
    }
    let clock = value.unwrap().sample();
    assert_eq!(clock.local.to_string(), "2027-01-01T00:00:01");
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
