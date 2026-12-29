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
    /// 打开面板时只检查过期数据。
    Inspect,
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
    /// 模拟截止秒。真实快照始终独立存放。
    simulated_until: Option<i64>,
    /// 当前配置。
    prefs: WeatherSettings,
    /// 缓存根目录。
    dir: PathBuf,
    /// 仅当前地点。
    place: Option<Place>,
    /// 地点查询失败后的重试时间。
    retry: i64,
    /// 每种数据最多接受一个待执行刷新请求。
    forced: [bool; 6],
    /// 上一次系统网络提示。
    offline: bool,
    /// 遇到服务限流时，全部来源共享的冷却期限。
    backoff: i64,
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
        self.cache.forecast.restrict(&p);
        for (i, (_, minutes)) in schedule(&p, false).into_iter().enumerate() {
            if minutes == 0 {
                self.cache.failed[i] = 0;
                self.cache.forecast.expiry[i] = 0;
                self.cache.updated[i] = 0;
                self.cache.forecast.credits[i].clear()
            }
        }
        self.prefs = p;
        if self.active() && self.simulated_until.is_none() {
            self.publish(false)
        }
    }
    fn active(&self) -> bool {
        self.prefs.enabled && !self.prefs.location.is_empty()
    }
    fn publish(&mut self, notify: bool) {
        self.cache.forecast.stale =
            self.offline || self.retry > 0 || self.cache.failed.iter().any(|v| *v > 0);
        let _ = self
            .out
            .send_blocking((self.cache.forecast.clone(), notify));
    }
    /// CLI 操作留下标志。普通配置重载不会额外消耗接口额度。
    fn handle(&mut self, action: Request) {
        if matches!(action, Request::Check)
            && let Some(mock) =
                super::mock::receive(&self.dir.join("../../runtime/mock/weather.json"))
        {
            if let Some((f, end)) = mock {
                self.simulated_until = Some(end);
                let notify = f.wet || !f.alerts.is_empty() || !f.samples.is_empty();
                let _ = self.out.send_blocking((f, notify));
                tracing::info!(target:"weather","Weather simulation started");
            } else {
                self.restore();
            }
        }
        match action {
            Request::Apply(p) if p != self.prefs => self.configure(p),
            Request::Check if fs::remove_file(self.dir.join("refresh")).is_ok() => {
                self.place = None;
                self.handle(Request::Refresh);
            }
            Request::Refresh if self.simulated_until.is_none() => {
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
            let p = Client::new(&self.dir, &self.prefs).lookup(q).ok()?;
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
    /// 主动清除和过期共用恢复逻辑，不重放旧提醒。
    fn restore(&mut self) {
        if self.simulated_until.take().is_some() {
            self.publish(false);
            tracing::info!(target:"weather","Weather simulation ended");
        }
    }
    /// 每次最多发起一个网络请求，随后优先处理新配置。
    fn poll(&mut self) -> Duration {
        if let Some(end) = self.simulated_until {
            let left = end - jiff::Timestamp::now().as_second();
            if left > 0 {
                return Duration::from_secs(left.min(5) as u64);
            }
            self.restore();
        }
        if !self.active() {
            return Duration::from_secs(86400);
        }
        let now = jiff::Timestamp::now().as_second();
        let idle = Duration::from_secs(15);
        if isola_platform::availability::offline() {
            if !self.offline {
                self.offline = true;
                self.publish(false);
            }
            return idle;
        }
        if self.offline {
            self.offline = false;
            self.retry = 0;
            self.cache.failed.fill(0);
            self.publish(false);
        }
        if now < self.backoff {
            return idle;
        }
        let locked = isola_platform::availability::locked();
        if now < self.retry {
            return idle;
        }
        let Some(loc) = &self.place else {
            self.locate(now);
            return Duration::ZERO;
        };
        let plan = schedule(&self.prefs, locked);
        // 先检查预警、降水和实况，索引仍与原有磁盘格式一致。
        for i in [3, 4, 0, 1, 2, 5] {
            let (feed, minutes) = plan[i];
            let force = std::mem::take(&mut self.forced[i]);
            // 过期时提前复核，锁屏时仍优先使用低频计划。
            let expired = self.cache.forecast.expiry[i] > 0 && now >= self.cache.forecast.expiry[i];
            let interval = if expired && !locked {
                minutes.min(5)
            } else {
                minutes
            };
            if locked
                && now - self.cache.updated[i].max(self.cache.failed[i]) < i64::from(minutes) * 60
            {
                continue;
            }
            if !self.cache.due(i, interval, now, force) {
                continue;
            }
            let client = Client::new(&self.dir, &self.prefs);
            let result = client.get(&feed.path(loc), None);
            if matches!(&result, Err(super::client::Failure::Limited)) {
                self.backoff = now + 900;
            }
            let ok = result
                .ok()
                .and_then(|v| data::apply(&mut self.cache.forecast, feed, i, &v, now))
                .is_some();
            if ok {
                self.cache
                    .received(feed, i, now, schedule(&self.prefs, false)[i].1);
            } else {
                self.cache.failed[i] = now;
                tracing::warn!(target:"weather",?feed,"Weather update failed");
            }
            let notify = !locked
                && ok
                && matches!(feed, data::Feed::Alerts | data::Feed::Rain)
                && self.cache.notify(now, feed, &self.prefs);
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
        let _ = fs::create_dir_all(&dir);
        let _ = fs::remove_file(dir.join("../../runtime/mock/weather.json"));
        let mut worker = Worker {
            simulated_until: None,
            dir,
            out,
            place: None,
            retry: 0,
            forced: [false; 6],
            offline: false,
            backoff: 0,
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
