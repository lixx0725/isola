//! 单线程串行化磁盘通知和托盘命令。文件监听回调不读盘。
use crate::config;
use isola_core::{
    Preferences,
    config::{Edit, SettingId, Source},
};
use notify::{RecursiveMode, Watcher};
use std::{
    io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

/// 写入、重读和生命周期控制命令。
pub(crate) enum Signal {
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
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        if let Ok(event) = result
            && !event.kind.is_access()
            && event.paths.contains(&target)
        {
            let _ = tx.send(Signal::Changed);
        }
    })
    .ok()?;
    watcher
        .watch(path.parent()?, RecursiveMode::NonRecursive)
        .ok()?;
    Some(watcher)
}
/// 监听就绪后主动补读，覆盖初始读取与注册监听之间的修改。
pub(crate) fn start(
    path: PathBuf,
    mut last: Preferences,
) -> io::Result<(Monitor, async_channel::Receiver<Preferences>)> {
    let (commands, rx) = mpsc::channel();
    let tx = commands.clone();
    let (out, updates) = async_channel::unbounded();
    let worker = thread::Builder::new()
        .name("isola-config".into())
        .spawn(move || {
            let watcher = watch(&path, tx);
            if watcher.is_none() {
                tracing::warn!(target:"config","File watcher unavailable");
            }
            let mut dirty = true;
            loop {
                let signal = if dirty {
                    rx.recv_timeout(Duration::from_millis(150))
                        .unwrap_or(Signal::Reload)
                } else if let Ok(signal) = rx.recv() {
                    signal
                } else {
                    break;
                };
                let result = match signal {
                    Signal::Changed => {
                        dirty = true;
                        continue;
                    }
                    Signal::Stop => break,
                    Signal::Reload => config::initialize(&path),
                    Signal::Toggle => config::commit(&path, Source::Quick, |p| {
                        vec![Edit {
                            id: SettingId::Milliseconds,
                            value: Some((!p.time.milliseconds).into()),
                        }]
                    }),
                };
                dirty = false;
                match result {
                    Ok(next) if next != last => {
                        last = next.clone();
                        if out.send_blocking(next).is_err() {
                            break;
                        }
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
            commands,
            worker: Some(worker),
        },
        updates,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 有限等待，失败时不会拖住整个测试进程。
    fn receive(rx: &async_channel::Receiver<Preferences>) -> Preferences {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(p) = rx.try_recv() {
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
}
