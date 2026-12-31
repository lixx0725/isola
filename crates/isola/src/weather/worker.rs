//! 每轮只执行一个有界请求，返回后优先消费城市变更和关闭命令。
use super::{
    Cache, WeatherSettings,
    client::{Client, Failure},
    data::{self, Feed},
};
use crate::app::runtime::Event;
use isola_components::weather::Action;
use std::{path::PathBuf, sync::mpsc, time::Duration};
/// 配置替换和普通用户动作使用不同分支，避免错误通道承载正常命令。
pub(crate) enum Command {
    /// 切换或停用数据源。
    Configure(WeatherSettings),
    /// 刷新、收起与恢复。
    Action(Action),
}
/// 设计约定：最后一个发送者释放后退出。等待上限由单个 HTTPS 请求超时决定。
pub(crate) fn start(
    path: PathBuf,
    out: async_channel::Sender<Event>,
    prefs: WeatherSettings,
) -> mpsc::Sender<Command> {
    let (tx, rx) = mpsc::channel::<Command>();
    let _ = std::thread::Builder::new()
        .name("isola-weather".into())
        .spawn(move || {
            let dir = path.with_file_name("data").join("weather");
            let _ = std::fs::create_dir_all(&dir);
            let marker = dir.join("refresh");
            let db = rusqlite::Connection::open(path.with_file_name("isola.db"))
                .ok()
                .filter(|db| {
                    db.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0)) == Ok(1)
                });
            let mut current = prefs;
            let client = Client::new(&dir, &current);
            let mut cache = Cache::default();
            let mut reset = true;
            let mut due = [0_i64; 6];
            let mut failures = [0_u32; 6];
            let mut wait = Duration::ZERO;
            let mut last_force = 0;
            let mut limited_until = 0;
            loop {
                let command = match rx.recv_timeout(wait) {
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(_) => None,
                    Ok(v) => Some(v),
                };
                let now = jiff::Timestamp::now().as_second();
                if let Some(Command::Configure(p)) = &command
                    && p != &current
                {
                    current = p.clone();
                    reset = true
                }
                wait = Duration::from_secs(10);
                if !current.enabled {
                    wait = Duration::from_secs(3600);
                    continue;
                }
                // 一天常规最多 296 次，强制刷新和失败重试仍计入本机预算。
                let initialized = reset;
                if reset {
                    cache = if current.demo {
                        Cache {
                            state: isola_components::weather::demo(now),
                            place: None,
                        }
                    } else {
                        db.as_ref()
                            .and_then(|d| Cache::load(d, &current.location).ok())
                            .unwrap_or_default()
                    };
                    if !current.demo {
                        cache.state.data.location = current.location.clone()
                    }
                    due = cache.state.data.expiry;
                    failures.fill(0);
                    reset = false;
                }
                let old = cache.state.data.alerts.len();
                cache.state.data.restrict(&current);
                cache.state.prune(now);
                let mut changed =
                    old != cache.state.data.alerts.len() || command.is_some() || initialized;
                if let Some(Command::Action(action)) = &command {
                    cache.state.apply(action, now)
                }
                let force = matches!(command, Some(Command::Action(Action::Refresh)))
                    || std::fs::remove_file(&marker).is_ok();
                if force && now >= limited_until && now - last_force >= 15 {
                    due.fill(0);
                    last_force = now;
                }
                if current.demo {
                    if force {
                        cache.state = isola_components::weather::next_demo(now, &cache.state);
                        cache.state.data.restrict(&current);
                    }
                    if changed || force {
                        let _ = out.send_blocking(Event::Weather(Box::new(cache.state.clone())));
                    }
                    continue;
                }
                if initialized {
                    let _ = out.send_blocking(Event::Weather(Box::new(cache.state.clone())));
                }
                // 收起与恢复先落盘，网络请求无权延迟确认或覆盖同一批记录。
                if matches!(command, Some(Command::Action(Action::Visibility(..)))) {
                    if db.as_ref().is_none_or(|db| cache.save(db).is_err()) {
                        cache.state.status = "缓存不可用";
                    }
                    let _ = out.send_blocking(Event::Weather(Box::new(cache.state.clone())));
                    wait = Duration::ZERO;
                    continue;
                }
                let state = &mut cache.state;
                if now < limited_until {
                    wait = Duration::from_secs(10);
                } else if current.location.is_empty() {
                    state.status = "请先设置城市";
                    wait = Duration::from_secs(3600);
                    changed = true;
                } else if isola_platform::vault::read().is_err() {
                    changed |= state.status != "请先配置天气凭据";
                    state.status = "请先配置天气凭据";
                } else if cache.place.is_none() {
                    match client.lookup(&current.location) {
                        Ok(place) => {
                            state.data.name = place.name.clone();
                            cache.place = Some(place);
                            wait = Duration::ZERO;
                            state.status = "更新中";
                        }
                        Err(_) => {
                            state.status = "地点查询失败";
                            wait = Duration::from_secs(60);
                        }
                    }
                    changed = true;
                } else if let Some(place) = &cache.place {
                    let feeds = [
                        (Feed::Current, 1200, true),
                        (Feed::Hourly, 3600, true),
                        (Feed::Daily, 10800, true),
                        (Feed::Alerts, 900, current.alerts),
                        (Feed::Rain, 1200, current.rain),
                        (Feed::Air, 3600, current.air),
                    ];
                    let index = [0, 3, 2, 1, 4, 5]
                        .into_iter()
                        .find(|&i| feeds[i].2 && due[i] <= now);
                    if let Some(i) = index {
                        let (feed, interval, _) = feeds[i];
                        let result = client.get(&feed.path(place), None);
                        if result
                            .as_ref()
                            .ok()
                            .and_then(|json| data::apply(&mut state.data, feed, i, json, now))
                            .is_some()
                        {
                            failures[i] = 0;
                            due[i] = now + interval;
                            state.updated = now;
                            state.data.expiry[i] = due[i];
                            state.prune(now);
                        } else {
                            failures[i] = (failures[i] + 1).min(6);
                            due[i] = now + 30 * (1 << failures[i]);
                            if matches!(result, Err(Failure::Limited)) {
                                limited_until = now + 900;
                                for t in &mut due {
                                    *t = (*t).max(now + 900)
                                }
                            }
                            tracing::warn!(target:"weather",feed=i,"Weather refresh failed");
                        }
                        state.data.stale = failures.iter().any(|&n| n > 0);
                        state.status = if state.data.stale {
                            "部分更新失败"
                        } else {
                            ""
                        };
                        wait = Duration::from_millis(120);
                        changed = true;
                    }
                }
                if changed {
                    if db.as_ref().is_none_or(|db| cache.save(db).is_err()) {
                        cache.state.status = "缓存不可用";
                    }
                    if out
                        .send_blocking(Event::Weather(Box::new(cache.state.clone())))
                        .is_err()
                    {
                        break;
                    }
                }
            }
        });
    tx
}
