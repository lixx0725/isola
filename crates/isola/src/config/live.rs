//! 监听目录以覆盖编辑器的原子替换写入。系统回调只发送信号，解析在后台完成。
use crate::{holidays::AnnualFiles, settings};
use isola_core::{Preferences, calendar::Holidays};
use notify::{RecursiveMode, Watcher};
use std::{fs, path::Path, sync::mpsc, time::Duration};

/// 宿主传递已经验证的变化，界面不接触文件。
pub enum Update {
    /// 完整偏好快照。
    Preferences(Box<Preferences>),
    /// 重建后的年度索引。
    Holidays(Holidays),
    /// 首次进入生日当天。
    Birthday(i16),
}

/// 生日提醒按本地年份去重。记录不包含出生日期。
fn celebrate(root: &Path, p: &Preferences, day: jiff::civil::Date) -> bool {
    if !p.calendar.enabled
        || !p.calendar.birthday_reminder
        || !p.calendar.visible
        || !p.privacy.preview(true)
        || p.calendar.birthday.and_then(|b| b.age_on(day)).is_none()
    {
        return false;
    }
    let path = root.join("data/birthday.year");
    let year = day.year().to_string();
    if fs::read_to_string(&path).is_ok_and(|s| s == year) {
        return false;
    }
    crate::storage::Store::open(&root.join("data/isola.db"))
        .and_then(|db| db.mark_birthday(day.year()))
        .unwrap_or_else(|_| {
            tracing::warn!(target:"config","Birthday state unavailable");
            false
        })
}

/// 控制线程寿命，防止监听器持有发送端导致后台线程不能退出。
pub struct Monitor(mpsc::Sender<Signal>);
/// 区分已提交的 CLI 变更与可能尚未写完的外部文件。
enum Signal {
    /// 来自 Windows 会话事件。
    Reload,
    /// 需要防抖的磁盘通知。
    File(bool),
    /// 主程序退出。
    Stop,
}
impl Monitor {
    /// CLI 已完成原子替换，无须等待编辑器防抖。
    pub fn reload(&self) {
        let _ = self.0.send(Signal::Reload);
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        let _ = self.0.send(Signal::Stop);
    }
}
/// 建立监听并返回立即刷新入口。通道释放后线程和监听器一同退出。
pub fn start(
    root: &Path,
    mut files: AnnualFiles,
    mut prefs: Preferences,
) -> (Monitor, async_channel::Receiver<Update>) {
    let root = root.to_owned();
    let config = root.join("config.toml");
    let dir = root.join("data/holidays/cn");
    let (tx, rx) = mpsc::channel();
    let (out, updates) = async_channel::unbounded();
    let changes = tx.clone();
    let watched = config.clone();
    let annual = dir.clone();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if let Ok(event) = event
            && !event.kind.is_access()
            && event.paths.iter().any(|p| {
                p == &watched
                    || p == &annual
                    || (p.starts_with(&annual) && p.extension().is_some_and(|s| s == "json"))
            })
        {
            let _ = changes.send(Signal::File(
                event.paths.iter().any(|p| p.starts_with(&annual)),
            ));
        }
    })
    .ok();
    // 缩小监听范围，不为数据库、运行日志或锁文件触发重读。
    if fs::create_dir_all(&dir).is_err()
        || watcher.as_mut().is_none_or(|w| {
            w.watch(&root, RecursiveMode::NonRecursive).is_err()
                || w.watch(&dir, RecursiveMode::NonRecursive).is_err()
        })
    {
        tracing::warn!(target:"config","File monitoring unavailable");
    }
    let _ = tx.send(Signal::Reload);
    std::thread::spawn(move || {
        let _watcher = watcher;
        let mut debounce = false;
        let mut annual_dirty = true;
        let mut checked = None;
        let mut invalid = false;
        loop {
            let timeout = if debounce {
                Duration::from_millis(200)
            } else {
                let now = jiff::ZonedDateTime::now();
                Duration::from_millis(60000 - now.second() as u64 * 1000 - now.millisecond() as u64)
            };
            let reload = match rx.recv_timeout(timeout) {
                Ok(Signal::File(annual)) => {
                    annual_dirty |= annual;
                    debounce = true;
                    continue;
                }
                Ok(Signal::Reload) => true,
                Ok(Signal::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => debounce,
            };
            if reload {
                debounce = false;
                match settings::initialize(&config, false).and_then(|_| settings::load(&config)) {
                    Ok(next) => {
                        if prefs != next || invalid {
                            prefs = next.clone();
                            checked = None;
                            if out
                                .send_blocking(Update::Preferences(Box::new(next)))
                                .is_err()
                            {
                                break;
                            }
                            tracing::info!(target:"config","Preferences reloaded");
                        }
                        invalid = false;
                    }
                    Err(_) => {
                        if !invalid {
                            tracing::warn!(target:"config","Invalid preferences ignored");
                        }
                        invalid = true;
                    }
                }
                if std::mem::take(&mut annual_dirty)
                    && let Some(data) = files.refresh(&dir)
                    && out.send_blocking(Update::Holidays(data)).is_err()
                {
                    break;
                }
            }
            let day = jiff::ZonedDateTime::now().date();
            if checked != Some(day) {
                checked = Some(day);
                if celebrate(&root, &prefs, day)
                    && out.send_blocking(Update::Birthday(day.year())).is_err()
                {
                    break;
                }
            }
        }
    });
    (Monitor(tx), updates)
}

#[test]
fn hot_reload_and_manual_changes() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("config.toml");
    let (monitor, events) = start(root.path(), AnnualFiles::default(), Preferences::default());
    let receive = || {
        let start = std::time::Instant::now();
        loop {
            if let Ok(event) = events.try_recv() {
                return event;
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    settings::update(&path, "calendar.visible", Some("false")).unwrap();
    monitor.reload();
    let Update::Preferences(p) = receive() else {
        panic!()
    };
    assert!(!p.calendar.visible);
    fs::write(&path, "schema_version=1\nprivacy='strict'").unwrap();
    let Update::Preferences(p) = receive() else {
        panic!()
    };
    assert!(p.calendar.visible && !p.privacy.preview(true));
    let year = root.path().join("data/holidays/cn/2030.json");
    fs::write(&year,r#"{"schema_version":1,"year":2030,"revision":1,
    "source":{"title":"例","document":"例","published_at":"2029-11-10"},
    "holidays":[{"id":"test","name":"测试","start":"2030-01-01","end":"2030-01-02","workdays":["2030-01-05"]}]}"#).unwrap();
    let Update::Holidays(data) = receive() else {
        panic!()
    };
    assert_eq!(
        data.kind("2030-01-05".parse().unwrap()),
        isola_core::calendar::DayKind::Makeup
    );
    let today = jiff::ZonedDateTime::now().date();
    fs::write(
        &path,
        format!("schema_version=1\n[calendar]\nbirthday='{today}'"),
    )
    .unwrap();
    assert!(matches!(receive(), Update::Preferences(_)));
    let Update::Birthday(y) = receive() else {
        panic!()
    };
    assert_eq!(y, today.year());
    fs::remove_file(&path).unwrap();
    let Update::Preferences(reset) = receive() else {
        panic!()
    };
    assert_eq!(*reset, Preferences::default());
    assert_eq!(fs::read_to_string(path).unwrap(), settings::TEMPLATE);
}
#[test]
fn once_per_year() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("data")).unwrap();
    let mut p = Preferences::default();
    p.calendar.birthday = Some("2000-02-29".to_owned().try_into().unwrap());
    let d = "2026-02-28".parse().unwrap();
    assert!(celebrate(root.path(), &p, d));
    assert!(!celebrate(root.path(), &p, d));
}
