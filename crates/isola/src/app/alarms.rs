//! 闹钟只在运行时线程访问 SQLite，界面仅接收变更后的快照。
//! 设计约定：休眠期间错过多个重复点只合并为一次，确认与稍后提醒立即落盘。
use isola_components::time::features::alarm::{Action, Alarm, Rule, Snapshot};
use jiff::ZonedDateTime;
use rusqlite::{Connection, Result, params};
use std::{path::Path, time::Duration};

/// 本进程独占写入逻辑。读盘失败保留文件，不清库。
pub(super) struct Store {
    /// 独立于配置和模拟的数据库。
    db: Connection,
    /// 已提交的数据。定时检查不查询磁盘。
    pub rows: Vec<Alarm>,
    /// 系统时区或用户时区发生变化时重排未来计划。
    zone: Option<jiff::tz::TimeZone>,
}
impl Store {
    /// 在配置旁创建专用文件，未来格式不自动降级。
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_millis(300))?;
        let version: i32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version == 0 {
            // 未标记版本的非空文件可能属于别的应用，拒绝在其中创建表。
            if db.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
                r.get::<_, i64>(0)
            })? != 0
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
            db.execute_batch(
                "BEGIN IMMEDIATE;
            CREATE TABLE time_alarm(
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                minute INTEGER NOT NULL CHECK(minute BETWEEN 0 AND 1439),
                days INTEGER NOT NULL CHECK(days BETWEEN 0 AND 127),
                due INTEGER, ringing INTEGER NOT NULL, snoozed INTEGER NOT NULL
            ); PRAGMA user_version=1; COMMIT;",
            )?;
        } else if version != 1 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let rows = db
            .prepare(
                "SELECT id,minute,days,due,ringing,snoozed FROM time_alarm ORDER BY minute,id",
            )?
            .query_map([], |r| {
                Ok(Alarm {
                    id: r.get(0)?,
                    rule: Rule {
                        minute: r.get(1)?,
                        days: r.get(2)?,
                    },
                    due: r.get(3)?,
                    ringing: r.get(4)?,
                    snoozed: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            db,
            rows,
            zone: None,
        })
    }
    /// 先在副本生成变更，提交成功后才发布。
    fn commit(&mut self, mut rows: Vec<Alarm>) -> Result<()> {
        let tx = self.db.transaction()?;
        for old in &self.rows {
            if !rows.iter().any(|r| r.id == old.id) {
                tx.execute("DELETE FROM time_alarm WHERE id=?", [old.id])?;
            }
        }
        for r in &mut rows {
            if self.rows.contains(r) {
                continue;
            }
            tx.execute("INSERT INTO time_alarm(id,minute,days,due,ringing,snoozed) VALUES(?,?,?,?,?,?)
            ON CONFLICT(id) DO UPDATE SET minute=excluded.minute,days=excluded.days,due=excluded.due,ringing=excluded.ringing,snoozed=excluded.snoozed",
            params![(r.id!=0).then_some(r.id),r.rule.minute,r.rule.days,r.due,r.ringing,r.snoozed])?;
            if r.id == 0 {
                r.id = tx.last_insert_rowid();
            }
        }
        tx.commit()?;
        rows.sort_by_key(|r| (r.rule.minute, r.id));
        self.rows = rows;
        Ok(())
    }
    /// 迟到的编辑不能复活已删除的记录。
    pub fn apply(&mut self, action: Action, now: &ZonedDateTime) -> Result<()> {
        let mut rows = self.rows.clone();
        match action {
            Action::Save(id, rule) => {
                let due = rule.next(now).ok_or(rusqlite::Error::InvalidQuery)?;
                let row = Alarm {
                    id: id.unwrap_or_default(),
                    rule,
                    due: Some(due),
                    ringing: false,
                    snoozed: false,
                };
                if let Some(key) = id {
                    let Some(old) = rows.iter_mut().find(|a| a.id == key) else {
                        return Ok(());
                    };
                    *old = row;
                } else {
                    rows.push(row);
                }
            }
            Action::Delete(id) => rows.retain(|r| r.id != id),
            Action::Enable(id, enable) => {
                if let Some(r) = rows.iter_mut().find(|r| r.id == id) {
                    r.due = if enable { r.rule.next(now) } else { None };
                    r.ringing = false;
                    r.snoozed = false;
                }
            }
            Action::Snooze(id) | Action::Dismiss(id) => {
                if let Some(r) = rows.iter_mut().find(|r| r.id == id && r.ringing) {
                    r.ringing = false;
                    r.snoozed = matches!(action, Action::Snooze(_));
                    r.due = if r.snoozed {
                        Some(now.timestamp().as_second() + 300)
                    } else if r.rule.days != 0 {
                        r.rule.next(now)
                    } else {
                        None
                    };
                }
            }
        }
        self.commit(rows)
    }
    /// 进程退出或明确停用期间不补发旧提醒。休眠恢复仍走 poll 并合并过期点。
    pub fn resume(&mut self, now: &ZonedDateTime) -> Result<()> {
        let mut rows = self.rows.clone();
        for r in &mut rows {
            if r.ringing || r.due.is_some_and(|d| d <= now.timestamp().as_second()) {
                r.ringing = false;
                r.snoozed = false;
                r.due = if r.rule.days == 0 {
                    None
                } else {
                    r.rule.next(now)
                };
            }
        }
        if rows != self.rows {
            self.commit(rows)?;
        }
        Ok(())
    }
    /// 恢复和校时后重新检查墙钟。只对已经越过的截止点发布一次。
    pub fn poll(&mut self, now: &ZonedDateTime) -> Result<bool> {
        let changed = self.zone.as_ref() != Some(now.time_zone());
        let sec = now.timestamp().as_second();
        if !changed && !self.rows.iter().any(|r| r.due.is_some_and(|d| d <= sec)) {
            return Ok(false);
        }
        let mut rows = self.rows.clone();
        let mut fired = false;
        for row in &mut rows {
            if let Some(due) = row.due {
                if due <= sec {
                    row.ringing = true;
                    row.due = None;
                    row.snoozed = false;
                    fired = true;
                } else if changed && !row.snoozed {
                    row.due = row.rule.next(now);
                }
            }
        }
        if rows != self.rows {
            self.commit(rows)?;
        }
        self.zone = Some(now.time_zone().clone());
        Ok(fired)
    }
    /// 最多每十五秒检查一次校时或唤醒，空列表不增加周期任务。
    pub fn wait(&self, now_ms: i64) -> Option<Duration> {
        self.rows.iter().filter_map(|r| r.due).min().map(|due| {
            Duration::from_millis(
                due.saturating_mul(1000)
                    .saturating_sub(now_ms)
                    .clamp(1, 15000) as u64,
            )
        })
    }
    /// 提醒不经外部消息中心。
    pub fn snapshot(&self, notify: bool) -> Snapshot {
        Snapshot {
            rows: self.rows.clone(),
            failed: false,
            notify,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restart_snooze_and_dismiss() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.db");
        let start: ZonedDateTime = "2026-12-30T08:00:00+08:00[Asia/Shanghai]".parse().unwrap();
        let at = |s| start.checked_add(Duration::from_secs(s)).unwrap();
        let mut db = Store::open(&path).unwrap();
        db.apply(
            Action::Save(
                None,
                Rule {
                    minute: 481,
                    days: 0,
                },
            ),
            &start,
        )
        .unwrap();
        let id = db.rows[0].id;
        assert_eq!(
            db.wait(at(59).timestamp().as_millisecond() + 750),
            Some(Duration::from_millis(250))
        );
        assert!(!db.poll(&at(59)).unwrap());
        assert!(db.poll(&at(60)).unwrap());
        assert!(!db.poll(&at(70)).unwrap());
        drop(db);
        let mut db = Store::open(&path).unwrap();
        assert!(db.rows[0].ringing);
        db.apply(Action::Snooze(id), &at(70)).unwrap();
        assert!(!db.poll(&at(369)).unwrap());
        assert!(db.poll(&at(370)).unwrap());
        db.apply(Action::Dismiss(id), &at(371)).unwrap();
        assert!(db.rows[0].due.is_none());
        db.apply(
            Action::Save(
                Some(id),
                Rule {
                    minute: 500,
                    days: 127,
                },
            ),
            &start,
        )
        .unwrap();
        assert!(db.poll(&at(180000)).unwrap());
        db.apply(Action::Dismiss(id), &at(180000)).unwrap();
        assert!(db.rows[0].due.unwrap() > at(180000).timestamp().as_second());
        db.apply(Action::Enable(id, false), &start).unwrap();
        assert!(db.wait(0).is_none());
        db.apply(Action::Delete(id), &start).unwrap();
        assert!(db.rows.is_empty());
    }
    #[test]
    fn restart_skips_missed_occurrences_and_preserves_future() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.db");
        let t: ZonedDateTime = "2026-12-30T08:00:00+08:00[Asia/Shanghai]".parse().unwrap();
        let mut db = Store::open(&path).unwrap();
        for (minute, days) in [(481, 0), (482, 127), (485, 0)] {
            db.apply(Action::Save(None, Rule { minute, days }), &t)
                .unwrap();
        }
        let later = t.checked_add(Duration::from_secs(180)).unwrap();
        drop(db);
        let mut db = Store::open(&path).unwrap();
        db.resume(&later).unwrap();
        assert!(!db.poll(&later).unwrap());
        assert!(db.rows[0].due.is_none());
        assert_eq!(
            db.rows[1].due,
            Some(t.timestamp().as_second() + 86400 + 120)
        );
        assert_eq!(db.rows[2].due, Some(t.timestamp().as_second() + 300));
    }
    #[test]
    fn unknown_schema_is_preserved() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.db");
        Connection::open(&p)
            .unwrap()
            .execute_batch("PRAGMA user_version=42")
            .unwrap();
        assert!(Store::open(&p).is_err());
        assert_eq!(
            Connection::open(p)
                .unwrap()
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))
                .unwrap(),
            42
        );
    }
}
