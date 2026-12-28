//! 单线程持有 SQLite 连接。事务提交前校验整份快照，不向界面暴露 SQL 或驱动错误。
mod reminders;
use isola_core::{
    alarm::{Alarm, AlarmId, Rule},
    countdown::Checkpoint,
    reminder::Target,
    scheduler::Action,
};
pub use reminders::Snapshot;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::{path::Path, time::Duration};

/// 数据库版本等于已应用的迁移数，与程序版本无关。
const MIGRATIONS: &[&str] = &[
    include_str!("../../migrations/001_alarms.sql"),
    include_str!("../../migrations/002_reminders.sql"),
    include_str!("../../migrations/003_state.sql"),
    include_str!("../../migrations/004_calendar.sql"),
];

/// 只向日志发送稳定分类，底层错误可能包含路径和用户文本。
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// 用户目录无法创建。
    #[error("directory_unavailable")]
    Directory,
    /// SQLite 打开、查询或提交失败。
    #[error("sqlite_error")]
    Sql(#[from] rusqlite::Error),
    /// 拒绝降级或负版本号。
    #[error("unsupported_schema")]
    Version,
    /// 无效的规则或记录。
    #[error("invalid_alarm")]
    Invalid,
    /// 目标已经删除。
    #[error("missing_alarm")]
    Missing,
}
/// 存储层统一返回类型。
type Result<T> = std::result::Result<T, Error>;

/// 每个连接仅在创建它的线程内使用。
pub struct Store(Connection, isola_core::calendar::Holidays);

impl Store {
    /// 使用调度线程的最新年表。
    pub fn use_calendar(&mut self, calendar: isola_core::calendar::Holidays) {
        self.1 = calendar;
    }
    /// 仅在旧数据未导入时初始化，然后返回最近一次启动时长。
    pub fn last_timer(&self, legacy: u32) -> Result<u32> {
        self.0.execute(
            "INSERT OR IGNORE INTO runtime_state VALUES('timer_seconds',?1)",
            [legacy],
        )?;
        let n = self.0.query_row(
            "SELECT value FROM runtime_state WHERE key='timer_seconds'",
            [],
            |r| r.get::<_, u32>(0),
        )?;
        if !(1..=isola_core::countdown::MAX).contains(&n) {
            return Err(Error::Invalid);
        }
        Ok(n)
    }
    /// 仅在用户启动时更新，加时和暂停不影响下次草稿。
    pub fn remember_timer(&self, n: u32) -> Result<()> {
        self.0.execute(
            "INSERT OR REPLACE INTO runtime_state VALUES('timer_seconds',?1)",
            [n],
        )?;
        Ok(())
    }
    /// 同年重复写入影响行数为零，避免并发重复提醒。
    pub fn mark_birthday(&self, year: i16) -> Result<bool> {
        Ok(self.0.execute("INSERT INTO runtime_state VALUES('birthday_year',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value WHERE value<>excluded.value",[year])?==1)
    }

    /// 保留旧版 v1 表和自增序列，空库按顺序建表。
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|_| Error::Directory)?;
        }
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_millis(250))?;
        db.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut db, MIGRATIONS)?;
        Ok(Self(db, Default::default()))
    }

    /// 不把计时状态混入用户配置。暂停、恢复、取消各只执行一条语句。
    pub fn save_timer(&self, state: Option<Checkpoint>) -> Result<()> {
        if let Some(c) = state {
            self.0.execute(
                "INSERT OR REPLACE INTO countdown VALUES(1,?1,?2,?3)",
                params![c.total_ms, c.paused, c.value_ms],
            )?;
        } else {
            self.0.execute("DELETE FROM countdown", [])?;
        }
        Ok(())
    }
    /// 空表表示没有待恢复任务。
    pub fn timer(&self) -> Result<Option<Checkpoint>> {
        Ok(self
            .0
            .query_row(
                "SELECT total_ms,paused,value_ms FROM countdown WHERE id=1",
                [],
                |row| {
                    Ok(Checkpoint {
                        total_ms: row.get(0)?,
                        paused: row.get(1)?,
                        value_ms: row.get(2)?,
                    })
                },
            )
            .optional()?)
    }
    /// 修改计划、登记发生、推进下一次时间和读取快照共用一个事务。
    pub fn update(
        &mut self,
        action: Option<&Action>,
        now: &jiff::ZonedDateTime,
        snooze_minutes: u16,
    ) -> Result<Snapshot> {
        if let Some(Action::Calendar(data)) = action {
            self.1 = (**data).clone();
        }
        let calendar = &self.1;
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if matches!(action, Some(Action::Calendar(_) | Action::Reload)) {
            reminders::replan(&tx, now, calendar)?;
        }
        match action {
            Some(Action::Save(id, rule)) => {
                if save(&tx, *id, rule, now, calendar)? != 1 {
                    return Err(Error::Missing);
                }
                if let Some(id) = id {
                    tx.execute(
                        "DELETE FROM reminders WHERE alarm_id=?1 AND active=0",
                        [id.0],
                    )?;
                }
            }
            Some(Action::Delete(id)) => {
                if tx.execute("DELETE FROM alarms WHERE id=?1", [id.0])? != 1 {
                    return Err(Error::Missing);
                }
            }
            Some(Action::Skip(Target::Deferred(token))) => {
                if tx.execute(
                    "DELETE FROM reminders WHERE id=?1 AND wake=?2 AND active=0 AND wake>?3",
                    params![token.id, token.wake, now.timestamp().as_second()],
                )? != 1
                {
                    return Err(Error::Missing);
                }
            }
            Some(Action::Skip(Target::Scheduled(id, due))) => {
                reminders::skip(&tx, *id, *due, now, calendar)?
            }
            Some(Action::Respond(token, response)) => reminders::respond(
                &tx,
                *token,
                *response,
                now.timestamp().as_second(),
                snooze_minutes,
            )?,
            _ => {}
        }
        let snapshot = reminders::refresh(&tx, now, calendar)?;
        tx.commit()?;
        Ok(snapshot)
    }
}

/// 表变更与版本号原子更新。即使第二步迁移失败也不会留下半张表。
fn migrate(db: &mut Connection, steps: &[&str]) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let start = usize::try_from(version).map_err(|_| Error::Version)?;
    for (index, sql) in steps.get(start..).ok_or(Error::Version)?.iter().enumerate() {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (start + index + 1) as i64)?;
    }
    tx.commit()?;
    Ok(())
}

/// 只使用绑定参数。单次计划在提交时固定下次发生的 Unix 秒。
fn save(
    db: &Connection,
    id: Option<AlarmId>,
    rule: &Rule,
    now: &jiff::ZonedDateTime,
    calendar: &isola_core::calendar::Holidays,
) -> Result<usize> {
    if !rule.valid() {
        return Err(Error::Invalid);
    }
    let deadline = if rule.enabled {
        rule.next_with(now, calendar).ok_or(Error::Invalid)?
    } else {
        0
    };
    let Rule {
        minute,
        days,
        label,
        enabled,
    } = rule;
    let (days, mode) = if *days >= 128 { (0, *days) } else { (*days, 0) };
    Ok(match id {
        Some(id) => db.execute(
            "UPDATE alarms SET minute=?1,days=?2,label=?3,enabled=?4,deadline=?5,calendar_mode=?7,skipped=0 WHERE id=?6",
            params![minute, days, label, enabled, deadline, id.0,mode],
        )?,
        None => db.execute(
            "INSERT INTO alarms(minute,days,label,enabled,deadline,calendar_mode) VALUES(?1,?2,?3,?4,?5,?6)",
            params![minute, days, label, enabled, deadline,mode],
        )?,
    })
}

/// 读取旧库时也应用领域校验，不跳过坏行。
fn load(db: &Connection) -> Result<Vec<Alarm>> {
    let mut stmt = db.prepare(
        "SELECT id,minute,max(days,calendar_mode),label,enabled,deadline FROM alarms ORDER BY id",
    )?;
    let mut cursor = stmt.query([])?;
    let mut alarms = Vec::new();
    while let Some(row) = cursor.next()? {
        let rule = Rule {
            minute: row.get(1)?,
            days: row.get(2)?,
            label: row.get(3)?,
            enabled: row.get(4)?,
        };
        let deadline: i64 = row.get(5)?;
        if !rule.valid() || (rule.enabled && rule.days == 0 && deadline <= 0) {
            return Err(Error::Invalid);
        }
        alarms.push(Alarm {
            id: AlarmId(row.get(0)?),
            rule,
            scheduled: (deadline > 0).then_some(deadline),
        });
    }
    Ok(alarms)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_expire() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("测试目录/isola.db");
        let now = "2026-12-26T00:00:00Z[UTC]".parse().unwrap();
        let later = "2026-12-26T00:01:00Z[UTC]".parse().unwrap();
        let rule = Rule {
            minute: 1,
            days: 0,
            label: "学习 ' ?".into(),
            enabled: true,
        };
        let add = Action::Save(None, rule.clone());
        let mut db = Store::open(&path).unwrap();
        let id = db.update(Some(&add), &now, 10).unwrap().rows[0].id;
        drop(db);
        let mut db = Store::open(&path).unwrap();
        let rows = db.update(Some(&add), &now, 10).unwrap();
        assert_eq!(rows.rows[0].rule, rule);
        assert_eq!(rows.rows.len(), 2);
        let edit = Action::Save(Some(rows.rows[1].id), Rule { days: 127, ..rule });
        db.update(Some(&edit), &now, 10).unwrap();
        assert!(matches!(
            db.update(Some(&Action::Delete(AlarmId(999))), &later, 10),
            Err(Error::Missing)
        ));
        assert!(load(&db.0).unwrap()[0].rule.enabled);
        let list = db.update(None, &later, 10).unwrap();
        assert!(!list.rows[0].rule.enabled && list.rows[1].rule.enabled);
        db.update(Some(&Action::Delete(id)), &later, 10).unwrap();
        assert!(db.update(Some(&add), &later, 10).unwrap().rows[1].id > rows.rows[1].id);
    }
    #[test]
    fn rollback_and_future_version() {
        let mut db = Connection::open_in_memory().unwrap();
        assert!(migrate(&mut db, &[MIGRATIONS[0], "INVALID SQL"]).is_err());
        migrate(&mut db, MIGRATIONS).unwrap();
        db.pragma_update(None, "user_version", 9).unwrap();
        assert!(matches!(migrate(&mut db, MIGRATIONS), Err(Error::Version)));
        assert_eq!(
            db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
                .unwrap(),
            9
        );
    }
}

#[cfg(test)]
mod reminder_tests {
    use super::*;
    use isola_core::reminder::{Response, Target};
    use jiff::ZonedDateTime;

    /// 固定时区，避免依赖测试机器的日期或实际等待。
    fn at(time: &str) -> ZonedDateTime {
        format!("2026-12-26T{time}:00Z[UTC]").parse().unwrap()
    }
    /// 同一天 07:30，分别覆盖单次和重复场景。
    fn add(days: u8) -> Action {
        Action::Save(
            None,
            Rule {
                minute: 450,
                days,
                enabled: true,
                label: "测试".into(),
            },
        )
    }
    #[test]
    fn calendar_reload_respects_makeup_days_and_skips() {
        use isola_core::alarm::{RESTDAY, WORKDAY};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("isola.db");
        let mut db = Store::open(&path).unwrap();
        let date = |d: u8| {
            format!("2030-01-{d:02}T07:30:00Z[UTC]")
                .parse::<ZonedDateTime>()
                .unwrap()
        };
        let now = date(4);
        let sec = |d| Some(date(d).timestamp().as_second());
        assert_eq!(
            db.update(Some(&add(WORKDAY)), &now, 10).unwrap().rows[0].scheduled,
            sec(7)
        );
        db.update(Some(&add(RESTDAY)), &now, 10).unwrap();
        let mut h = isola_core::calendar::Holidays::default();
        h.install(2030,r#"{"schema_version":1,"year":2030,"revision":1,
"source":{"title":"例","document":"例","published_at":"2029-11-10"},
"holidays":[{"id":"test","name":"测试","start":"2030-01-07","end":"2030-01-08","workdays":["2030-01-05"]}]}"#).unwrap();
        let rows = db
            .update(Some(&Action::Calendar(Box::new(h.clone()))), &now, 10)
            .unwrap()
            .rows;
        assert_eq!(rows[0].scheduled, sec(5));
        assert_eq!(rows[1].scheduled, sec(6));
        let skip = Action::Skip(Target::Scheduled(rows[0].id, sec(5).unwrap()));
        db.update(Some(&skip), &now, 10).unwrap();
        drop(db);
        let mut db = Store::open(&path).unwrap();
        db.use_calendar(h);
        assert_eq!(
            db.update(Some(&Action::Reload), &now, 10).unwrap().rows[0].scheduled,
            sec(9)
        );
    }
    #[test]
    fn simultaneous_snooze_restart_and_stale_actions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("isola.db");
        let mut db = Store::open(&path).unwrap();
        db.update(Some(&add(0)), &at("07:29"), 10).unwrap();
        db.update(Some(&add(127)), &at("07:29"), 10).unwrap();
        let first = db.update(None, &at("07:30"), 10).unwrap();
        assert_eq!(first.alerts.len(), 2);
        let a = first.alerts[0].token;
        let b = first.alerts[1].token;
        assert_ne!(a.id, b.id);
        let later = Action::Respond(a, Response::Snooze);
        let pending = db.update(Some(&later), &at("07:30"), 10).unwrap();
        assert_eq!(pending.alerts.len(), 1);
        assert_eq!(pending.alerts[0].token, b);
        assert_eq!(pending.deferred[0].token.wake, a.wake + 600);
        assert!(db.update(Some(&later), &at("07:30"), 10).is_err());
        drop(db);
        let mut db = Store::open(&path).unwrap();
        let same = db.update(None, &at("07:31"), 10).unwrap();
        assert_eq!(same.alerts[0].token, b);
        db.update(Some(&Action::Respond(b, Response::Stop)), &at("07:31"), 10)
            .unwrap();
        assert!(db.update(None, &at("07:39"), 10).unwrap().alerts.is_empty());
        let again = db.update(None, &at("07:40"), 10).unwrap();
        assert_eq!(again.alerts.len(), 1);
        let next = again.alerts[0].token;
        assert_eq!(a.id, next.id);
        assert_ne!(a.wake, next.wake);
        assert!(
            db.update(Some(&Action::Respond(a, Response::Stop)), &at("07:40"), 10)
                .is_err()
        );
        db.update(
            Some(&Action::Respond(next, Response::Stop)),
            &at("07:40"),
            10,
        )
        .unwrap();
        for time in ["07:27", "07:30", "07:40"] {
            assert!(db.update(None, &at(time), 10).unwrap().alerts.is_empty());
        }
    }
    #[test]
    fn skip_once_and_repeat_preserve_identity() {
        let mut db = Store(Connection::open_in_memory().unwrap(), Default::default());
        migrate(&mut db.0, MIGRATIONS).unwrap();
        for days in [0, 127] {
            let rows = db.update(Some(&add(days)), &at("07:26"), 10).unwrap().rows;
            let alarm = rows.last().unwrap();
            let due = alarm.scheduled.unwrap();
            let skip = Action::Skip(Target::Scheduled(alarm.id, due));
            let result = db.update(Some(&skip), &at("07:27"), 10).unwrap();
            let next = result.rows.last().unwrap();
            assert_eq!(next.rule.enabled, days != 0);
            if days != 0 {
                assert_eq!(next.scheduled, Some(due + 86400));
            }
            assert!(db.update(Some(&skip), &at("07:28"), 10).is_err());
        }
        assert!(db.update(None, &at("07:30"), 10).unwrap().alerts.is_empty());
    }
    #[test]
    fn cold_start_obeys_grace_window() {
        for (time, count) in [("07:35", 1), ("07:36", 0)] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("isola.db");
            Store::open(&path)
                .unwrap()
                .update(Some(&add(0)), &at("07:29"), 10)
                .unwrap();
            let result = Store::open(&path)
                .unwrap()
                .update(None, &at(time), 10)
                .unwrap();
            assert_eq!(result.alerts.len(), count);
            assert!(!result.rows[0].rule.enabled);
        }
    }
    #[test]
    fn skip_deferred_does_not_disable_repeat() {
        let mut db = Store(Connection::open_in_memory().unwrap(), Default::default());
        migrate(&mut db.0, MIGRATIONS).unwrap();
        db.update(Some(&add(127)), &at("07:25"), 10).unwrap();
        let due = db.update(None, &at("07:30"), 10).unwrap().alerts[0].token;
        let pending = db
            .update(
                Some(&Action::Respond(due, Response::Snooze)),
                &at("07:30"),
                10,
            )
            .unwrap();
        let skip = Action::Skip(Target::Deferred(pending.deferred[0].token));
        let result = db.update(Some(&skip), &at("07:36"), 10).unwrap();
        assert!(result.deferred.is_empty() && result.rows[0].rule.enabled);
        assert!(db.update(None, &at("07:40"), 10).unwrap().alerts.is_empty());
    }
}

#[test]
fn runtime_memory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let db = Store::open(&path).unwrap();
    assert_eq!(db.last_timer(127).unwrap(), 127);
    db.remember_timer(90).unwrap();
    drop(db);
    assert_eq!(Store::open(&path).unwrap().last_timer(300).unwrap(), 90);
}
