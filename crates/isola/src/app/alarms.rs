//! 闹钟只在运行时线程访问 SQLite，界面仅接收变更后的快照。
//! 设计约定：休眠期间错过多个重复点只合并为一次，确认与稍后提醒立即落盘。
use isola_components::time::features::alarm::{Action, Alarm, Rule, Snapshot};
use jiff::ZonedDateTime;
use rusqlite::{Connection, Result, params};
use std::{path::Path, time::Duration};

/// 本进程独占写入逻辑。读盘失败保留文件，不清库。
pub(super) struct Store {
    /// 只读班休表，单次和稍后提醒独立于年度安排。
    pub holidays: std::sync::Arc<isola_core::calendar::Holidays>,
    /// 一次撤销，超时或下一次写入即作废。
    pub undo: Option<(std::time::Instant, Alarm, &'static str)>,
    /// 从最新设置快照读取的延时。
    pub snooze: i64,
    /// 应用共享数据库。
    db: Connection,
    /// 已提交的数据。定时检查不查询磁盘。
    pub rows: Vec<Alarm>,
    /// 系统时区或用户时区发生变化时重排未来计划。
    zone: Option<jiff::tz::TimeZone>,
}
impl Store {
    /// 在配置旁创建应用数据文件，未来格式不自动降级。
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
                label TEXT NOT NULL, days INTEGER NOT NULL CHECK(days BETWEEN 0 AND 127),
                due INTEGER, ringing INTEGER NOT NULL, snoozed INTEGER NOT NULL
            ); PRAGMA user_version=1; COMMIT;",
            )?;
        } else if version != 1 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let rows = db
            .prepare(
                "SELECT id,minute,days,due,ringing,snoozed,label FROM time_alarm ORDER BY minute,id",
            )?
            .query_map([], |r| {
                Ok(Alarm {
                    label:r.get(6)?, id: r.get(0)?,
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
            holidays: Default::default(),
            undo: None,
            snooze: 300,
            db,
            rows,
            zone: None,
        })
    }
    /// 先在副本生成变更，提交成功后才发布。
    fn commit(&mut self, mut rows: Vec<Alarm>) -> Result<()> {
        let tx = self.db.transaction()?;
        let previous: std::collections::HashMap<_, _> =
            self.rows.iter().map(|r| (r.id, r)).collect();
        let retained: std::collections::HashSet<_> = rows.iter().map(|r| r.id).collect();
        for old in &self.rows {
            if !retained.contains(&old.id) {
                tx.execute("DELETE FROM time_alarm WHERE id=?", [old.id])?;
            }
        }
        for r in &mut rows {
            if previous.get(&r.id).copied() == Some(&*r) {
                continue;
            }
            tx.execute("INSERT INTO time_alarm(id,minute,days,due,ringing,snoozed,label) VALUES(?,?,?,?,?,?,?)
            ON CONFLICT(id) DO UPDATE SET label=excluded.label,minute=excluded.minute,days=excluded.days,due=excluded.due,ringing=excluded.ringing,snoozed=excluded.snoozed",
            params![(r.id!=0).then_some(r.id),r.rule.minute,r.rule.days,r.due,r.ringing,r.snoozed,r.label])?;
            if r.id == 0 {
                r.id = tx.last_insert_rowid();
            }
        }
        tx.commit()?;
        rows.sort_by_key(|r| (r.rule.minute, r.id));
        self.rows = rows;
        Ok(())
    }
    /// 已到期记录交给 poll，避免热更新吞掉提醒或恢复跳过的计划。
    pub fn calendar(
        &mut self,
        h: std::sync::Arc<isola_core::calendar::Holidays>,
        now: &ZonedDateTime,
    ) -> Result<()> {
        if std::sync::Arc::ptr_eq(&h, &self.holidays) {
            return Ok(());
        }
        let mut rows = self.rows.clone();
        if *h != *self.holidays {
            for r in &mut rows {
                if matches!(r.rule.days, 31 | 96)
                    && !r.snoozed
                    && r.due.is_some_and(|d| d > now.timestamp().as_second())
                    && r.rule.next_with(now, &self.holidays) == r.due
                {
                    r.due = r.rule.next_with(now, &h);
                }
            }
            if rows != self.rows {
                self.commit(rows)?;
            }
        }
        self.holidays = h;
        Ok(())
    }
    /// 迟到的编辑不能复活已删除的记录。
    pub fn apply(&mut self, action: Action, now: &ZonedDateTime) -> Result<()> {
        let mut rows = self.rows.clone();
        let restore = match action {
            Action::Delete(id) => Some((id, "已删除")),
            Action::Skip(id, _) => Some((id, "已跳过")),
            _ => None,
        }
        .and_then(|(id, msg)| {
            rows.iter().find(|r| r.id == id && !r.ringing).map(|r| {
                (
                    std::time::Instant::now() + Duration::from_secs(6),
                    r.clone(),
                    msg,
                )
            })
        });
        match action {
            Action::Inspect(_) | Action::Retry | Action::Collapse | Action::Seen => return Ok(()),
            Action::Undo => {
                if let Some((until, old, _)) = self.undo.take()
                    && until > std::time::Instant::now()
                    && old.due.is_none_or(|v| v > now.timestamp().as_second())
                {
                    rows.retain(|r| r.id != old.id);
                    rows.push(old);
                }
            }
            Action::Skip(id, due) => {
                if let Some(r) = rows
                    .iter_mut()
                    .find(|r| r.id == id && r.due == Some(due) && due > now.timestamp().as_second())
                {
                    r.snoozed = false;
                    r.due = if r.rule.days == 0 {
                        None
                    } else {
                        let at = jiff::Timestamp::from_second(due)
                            .map_err(|_| rusqlite::Error::InvalidQuery)?
                            .to_zoned_datetime(now.time_zone().clone());
                        r.rule.next_with(&at, &self.holidays)
                    };
                }
            }
            Action::Save(id, rule, label) => {
                let due = rule
                    .next_with(now, &self.holidays)
                    .ok_or(rusqlite::Error::InvalidQuery)?;
                let row = Alarm {
                    label: label.trim().to_owned(),
                    id: id.unwrap_or_default(),
                    rule,
                    due: Some(due),
                    ringing: false,
                    snoozed: false,
                };
                if let Some(key) = id {
                    let Some(old) = rows.iter_mut().find(|a| a.id == key) else {
                        return Err(rusqlite::Error::QueryReturnedNoRows);
                    };
                    *old = row;
                } else {
                    rows.push(row);
                }
            }
            Action::Delete(id) => rows.retain(|r| r.id != id),
            Action::Enable(id, enable) => {
                if let Some(r) = rows.iter_mut().find(|r| r.id == id) {
                    r.due = if enable {
                        r.rule.next_with(now, &self.holidays)
                    } else {
                        None
                    };
                    r.ringing = false;
                    r.snoozed = false;
                }
            }
            Action::Snooze(id) | Action::Dismiss(id) => {
                if let Some(r) = rows.iter_mut().find(|r| r.id == id && r.ringing) {
                    r.ringing = false;
                    r.snoozed = matches!(action, Action::Snooze(_));
                    r.due = if r.snoozed {
                        Some(now.timestamp().as_second() + self.snooze)
                    } else if r.rule.days != 0 {
                        r.rule.next_with(now, &self.holidays)
                    } else {
                        None
                    };
                }
            }
        }
        if rows != self.rows {
            self.commit(rows)?;
            self.undo = restore;
        }
        Ok(())
    }
    /// 超时后结算整批计划。重复规则要继续调度，未处理提示独立留在会话中。
    pub fn expire(&mut self, now: &ZonedDateTime) -> Result<Vec<String>> {
        let mut rows = self.rows.clone();
        let mut missed = Vec::new();
        for r in rows.iter_mut().filter(|r| r.ringing) {
            missed.push(format!("{} {}", r.rule.label(), r.label));
            r.ringing = false;
            r.due = if r.rule.days == 0 {
                None
            } else {
                r.rule.next_with(now, &self.holidays)
            };
        }
        self.commit(rows)?;
        Ok(missed)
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
                    r.rule.next_with(now, &self.holidays)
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
        // 首次载入保留已落盘的跳过结果，运行中切换时区才重排。
        let changed = self.zone.as_ref().is_some_and(|z| z != now.time_zone());
        if self.zone.is_none() {
            self.zone = Some(now.time_zone().clone());
        }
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
                    row.due = row.rule.next_with(now, &self.holidays);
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
    /// 预告边界由运行时唤醒，避免空闲时不断重绘。
    pub fn announcement(&self, now_ms: i64, lead: i64) -> (Option<i64>, Option<Duration>) {
        let Some(r) = self
            .rows
            .iter()
            .filter(|r| r.due.is_some())
            .min_by_key(|r| r.due)
        else {
            return (None, None);
        };
        let left = r.due.unwrap().saturating_mul(1000).saturating_sub(now_ms);
        if lead == 0 || left <= 0 {
            (None, None)
        } else if left <= lead {
            (Some(r.id), None)
        } else {
            (None, Some(Duration::from_millis((left - lead) as u64)))
        }
    }
    /// 提醒不经外部消息中心。
    pub fn snapshot(&self, notify: bool) -> Snapshot {
        Snapshot {
            rows: self.rows.clone(),
            failed: false,
            notify,
            ..Default::default()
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
                String::new(),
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
                String::new(),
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
            db.apply(Action::Save(None, Rule { minute, days }, String::new()), &t)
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

#[test]
fn preview_skip_restart_and_stale_click() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("isola.db");
    let start: ZonedDateTime = "2026-12-30T08:00:00+08:00[Asia/Shanghai]".parse().unwrap();
    let ms = start.timestamp().as_millisecond();
    let mut db = Store::open(&path).unwrap();
    db.apply(
        Action::Save(
            None,
            Rule {
                minute: 486,
                days: 127,
            },
            " 晨会 ".into(),
        ),
        &start,
    )
    .unwrap();
    let id = db.rows[0].id;
    let due = db.rows[0].due.unwrap();
    assert_eq!(
        db.announcement(ms, 300000),
        (None, Some(Duration::from_secs(60)))
    );
    assert_eq!(db.announcement(ms + 60000, 300000), (Some(id), None));
    assert_eq!(db.announcement(ms + 60000, 0), (None, None));
    db.apply(Action::Skip(id, due), &start).unwrap();
    drop(db);
    let mut db = Store::open(&path).unwrap();
    db.resume(&start).unwrap();
    db.poll(&start).unwrap();
    db.apply(Action::Skip(id, due), &start).unwrap();
    assert_eq!(db.rows[0].label, "晨会");
    assert_eq!(db.rows[0].due, Some(due + 86400));
    assert!(
        !db.poll(&start.checked_add(Duration::from_secs(360)).unwrap())
            .unwrap()
    );
}
#[test]
fn skip_once_never_disables_another_alarm() {
    let now: ZonedDateTime = "2026-12-30T08:00:00+08:00[Asia/Shanghai]".parse().unwrap();
    let mut db = Store::open(Path::new(":memory:")).unwrap();
    for name in ["甲", "乙"] {
        db.apply(
            Action::Save(
                None,
                Rule {
                    minute: 481,
                    days: 0,
                },
                name.into(),
            ),
            &now,
        )
        .unwrap();
    }
    db.apply(Action::Skip(db.rows[0].id, db.rows[0].due.unwrap()), &now)
        .unwrap();
    assert!(db.rows[0].due.is_none());
    assert!(
        db.poll(&now.checked_add(Duration::from_secs(60)).unwrap())
            .unwrap()
    );
    assert!(!db.rows[0].ringing && db.rows[1].ringing);
}

#[test]
fn undo_and_timeout_preserve_schedule() {
    let now: ZonedDateTime = "2026-12-30T08:00:00+08:00[Asia/Shanghai]".parse().unwrap();
    let mut db = Store::open(Path::new(":memory:")).unwrap();
    db.apply(
        Action::Save(
            None,
            Rule {
                minute: 481,
                days: 127,
            },
            "晨会".into(),
        ),
        &now,
    )
    .unwrap();
    let row = db.rows[0].clone();
    db.apply(Action::Skip(row.id, row.due.unwrap()), &now)
        .unwrap();
    db.apply(Action::Undo, &now).unwrap();
    assert_eq!(db.rows[0], row);
    db.apply(Action::Delete(row.id), &now).unwrap();
    assert!(db.rows.is_empty());
    db.apply(Action::Undo, &now).unwrap();
    assert_eq!(db.rows[0], row);
    let at = now.checked_add(Duration::from_secs(60)).unwrap();
    assert!(db.poll(&at).unwrap());
    assert_eq!(db.expire(&at).unwrap(), ["08:01 晨会"]);
    assert!(!db.rows[0].ringing);
    assert_eq!(db.rows[0].due, Some(at.timestamp().as_second() + 86400));
}
