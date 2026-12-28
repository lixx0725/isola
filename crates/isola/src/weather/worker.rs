//! 单独的阻塞工作线程，串行请求、合并刷新，不占用 UI 和闹钟线程。
use super::{
    Cache, Forecast, WeatherSettings,
    client::Client,
    data::{self, Place},
    schedule,
};
use crate::settings;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{self, Sender},
    time::Duration,
};

/// 配置改变与一次性操作分开传递。
pub enum Request {
    /// 最新配置。
    Apply(WeatherSettings),
    /// 面板刷新。
    Refresh,
    /// CLI 通知，检查一次性标志。
    Check,
}
fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}
fn save(path: &Path, item: &impl Serialize) {
    if serde_json::to_string(item)
        .ok()
        .is_none_or(|s| settings::write(path, &s, false).is_err())
    {
        tracing::warn!(target:"weather","Weather cache write failed")
    }
}
/// 串行任务的可变状态，只有后台线程持有。
struct Worker {
    /// 当前配置。
    prefs: WeatherSettings,
    /// 缓存根目录。
    dir: PathBuf,
    /// 仅当前地点。
    place: Option<Place>,
    /// 地点查询失败后的重试时间。
    retry: i64,
    /// 每种数据最多接受一个待执行刷新请求。
    forced: [bool; 5],
    /// 当前快照和请求记录。
    cache: Cache,
    /// 投递给主线程。
    out: async_channel::Sender<(Forecast, bool)>,
}
impl Worker {
    /// 切换地点时先隔离旧快照。关闭分组立即清理其提醒。
    fn configure(&mut self, p: WeatherSettings) {
        if !p.enabled || self.prefs.location != p.location || !self.prefs.enabled {
            self.place = None;
            self.cache = read::<Cache>(&self.dir.join("cache.json"))
                .filter(|c| p.enabled && c.forecast.location == p.location)
                .unwrap_or_default();
            self.cache.forecast.location = p.location.clone();
        }
        self.retry = 0;
        if !p.alert.enabled {
            self.cache.forecast.alerts.clear()
        }
        if !p.precipitation.enabled {
            self.cache.forecast.rain = None
        }
        for (i, (_, minutes)) in schedule(&p).into_iter().enumerate() {
            if minutes == 0 {
                self.cache.failed[i] = 0;
                self.cache.updated[i] = 0;
                self.cache.forecast.credits[i].clear()
            }
        }
        self.prefs = p;
        if self.active() {
            self.publish(false)
        }
    }
    fn active(&self) -> bool {
        self.prefs.enabled && !self.prefs.location.is_empty()
    }
    fn publish(&mut self, notify: bool) {
        self.cache.forecast.stale = self.retry > 0 || self.cache.failed.iter().any(|v| *v > 0);
        let _ = self
            .out
            .send_blocking((self.cache.forecast.clone(), notify));
    }
    /// CLI 操作留下标志。普通配置重载不会额外消耗接口额度。
    fn handle(&mut self, action: Request) {
        match action {
            Request::Apply(p) if p != self.prefs => self.configure(p),
            Request::Check if fs::remove_file(self.dir.join("refresh")).is_ok() => {
                self.place = None;
                self.handle(Request::Refresh);
            }
            Request::Refresh => {
                self.forced.fill(true);
                self.retry = 0;
            }
            _ => {}
        }
    }
    /// 优先读取单个已解析的地点。手工编辑 TOML 后首次运行才需要联网查询。
    fn locate(&mut self, now: i64) {
        let file = self.dir.join("location.json");
        let q = &self.prefs.location;
        self.place = read::<Place>(&file).filter(|p| &p.query == q).or_else(|| {
            let p = Client::new(&self.dir, self.prefs.monthly_limit)
                .lookup(q)
                .ok()?;
            save(&file, &p);
            Some(p)
        });
        if let Some(p) = &self.place {
            self.cache.forecast.name = p.name.clone();
            self.retry = 0;
        } else {
            self.retry = now + 300;
            tracing::warn!(target:"weather","Weather location unavailable");
        }
        self.publish(false);
    }
    /// 每次最多发起一个网络请求，随后优先处理新配置。
    fn poll(&mut self) -> Duration {
        if !self.active() {
            return Duration::from_secs(86400);
        }
        let now = jiff::Timestamp::now().as_second();
        let idle = Duration::from_secs(30);
        if now < self.retry {
            return idle;
        }
        let Some(loc) = &self.place else {
            self.locate(now);
            return Duration::ZERO;
        };
        for (i, (feed, minutes)) in schedule(&self.prefs).into_iter().enumerate() {
            let force = std::mem::take(&mut self.forced[i]);
            if !self.cache.due(i, minutes, now, force) {
                continue;
            }
            let client = Client::new(&self.dir, self.prefs.monthly_limit);
            let ok = client
                .get(&feed.path(loc), None)
                .ok()
                .and_then(|v| data::apply(&mut self.cache.forecast, feed, i, &v, now))
                .is_some();
            if ok {
                self.cache.updated[i] = now;
                self.cache.failed[i] = 0;
            } else {
                self.cache.failed[i] = now;
                tracing::warn!(target:"weather",?feed,"Weather update failed");
            }
            let notify = ok
                && matches!(feed, data::Feed::Alerts | data::Feed::Rain)
                && self.cache.notify(now);
            self.publish(notify);
            save(&self.dir.join("cache.json"), &self.cache);
            return Duration::ZERO;
        }
        idle
    }
}
/// 关闭通道后退出，未启用时等待配置事件。
pub fn start(
    dir: PathBuf,
    prefs: WeatherSettings,
) -> (Sender<Request>, async_channel::Receiver<(Forecast, bool)>) {
    let (tx, rx) = mpsc::channel();
    let (out, updates) = async_channel::unbounded();
    std::thread::spawn(move || {
        let mut worker = Worker {
            dir,
            out,
            place: None,
            retry: 0,
            forced: [false; 5],
            prefs: Default::default(),
            cache: Default::default(),
        };
        worker.configure(prefs);
        worker.handle(Request::Check);
        loop {
            while let Ok(action) = rx.try_recv() {
                worker.handle(action)
            }
            let wait = worker.poll();
            match rx.recv_timeout(wait) {
                Ok(action) => worker.handle(action),
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    });
    (tx, updates)
}
