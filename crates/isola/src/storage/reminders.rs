//! 调度事务内生成、确认和延迟提醒。只保存进行中的发生记录。
use super::{Error, Result, load};
use isola_core::calendar::Holidays;
use isola_core::{
    alarm::{Alarm, AlarmId},
    reminder::{Alert, GRACE, Response, Token},
};
use jiff::{Timestamp, ZonedDateTime};
use rusqlite::{Connection, params};

/// 每次提交后的完整快照。只有提交成功后才能通知界面。
#[derive(Default)]
pub struct Snapshot {
    /// 闹钟定义与持久化的下一次截止点。
    pub rows: Vec<Alarm>,
    /// 已到期且尚未被用户处理的提醒。
    pub alerts: Vec<Alert>,
    /// 等待再次提醒的事件，按唤醒时间排序。
    pub deferred: Vec<Alert>,
}
/// 当前时区下的指定 Unix 秒。
fn local(sec: i64, now: &ZonedDateTime) -> Result<ZonedDateTime> {
    Ok(Timestamp::from_second(sec)
        .map_err(|_| Error::Invalid)?
        .to_zoned_datetime(now.time_zone().clone()))
}
/// 单次计划停用，重复计划从本次之后按本地星期重新推算。
fn advance(
    db: &Connection,
    alarm: &Alarm,
    after: &ZonedDateTime,
    calendar: &Holidays,
) -> Result<()> {
    let next = if alarm.rule.days == 0 {
        0
    } else {
        alarm
            .rule
            .next_with(after, calendar)
            .ok_or(Error::Invalid)?
    };
    db.execute(
        "UPDATE alarms SET enabled=?1,deadline=?2 WHERE id=?3",
        params![next != 0, next, alarm.id.0],
    )?;
    Ok(())
}
/// 不允许陈旧的预览跨过新的截止点。
pub(super) fn skip(
    db: &Connection,
    id: AlarmId,
    due: i64,
    now: &ZonedDateTime,
    calendar: &Holidays,
) -> Result<()> {
    let alarm = load(db)?
        .into_iter()
        .find(|a| {
            a.id == id
                && a.scheduled == Some(due)
                && a.rule.enabled
                && due > now.timestamp().as_second()
        })
        .ok_or(Error::Missing)?;
    db.execute(
        "UPDATE alarms SET skipped=?1 WHERE id=?2",
        params![due, id.0],
    )?;
    advance(db, &alarm, &local(due, now)?, calendar)
}
/// 将已经到期的事件改为等待状态，或仅删除当前事件。
pub(super) fn respond(
    db: &Connection,
    key: Token,
    response: Response,
    sec: i64,
    minutes: u16,
) -> Result<()> {
    let count = match response {
        Response::Stop => db.execute(
            "DELETE FROM reminders WHERE id=?1 AND wake=?2 AND active=1",
            params![key.id, key.wake],
        )?,
        Response::Snooze => db.execute(
            "UPDATE reminders SET active=0,wake=?3 WHERE id=?1 AND wake=?2 AND active=1",
            params![key.id, key.wake, sec + i64::from(minutes) * 60],
        )?,
    };
    if count != 1 {
        return Err(Error::Missing);
    }
    Ok(())
}
/// 只补发最近五分钟的事件。长时间离线时也检查最近一个重复周期。
pub(super) fn refresh(
    db: &Connection,
    now: &ZonedDateTime,
    calendar: &Holidays,
) -> Result<Snapshot> {
    let sec = now.timestamp().as_second();
    for alarm in load(db)?.into_iter().filter(|a| a.rule.enabled) {
        let Some(mut due) = alarm.scheduled else {
            // 初始结构的重复计划没有绝对截止点。
            advance(db, &alarm, now, calendar)?;
            continue;
        };
        if due > sec {
            continue;
        }
        if due < sec - GRACE && alarm.rule.days != 0 {
            due = alarm
                .rule
                .next_with(&local(sec - GRACE - 1, now)?, calendar)
                .ok_or(Error::Invalid)?;
        }
        if (sec - GRACE..=sec).contains(&due) {
            db.execute("INSERT INTO reminders(alarm_id,scheduled,wake,active) VALUES(?1,?2,?2,1) ON CONFLICT(alarm_id,scheduled) DO NOTHING",params![alarm.id.0,due])?;
        }
        advance(db, &alarm, now, calendar)?;
    }
    db.execute(
        "DELETE FROM reminders WHERE active=0 AND wake<?1",
        [sec - GRACE],
    )?;
    db.execute(
        "UPDATE reminders SET active=1 WHERE active=0 AND wake<=?1",
        [sec],
    )?;
    let mut stmt=db.prepare("SELECT r.id,r.alarm_id,r.wake,a.label,r.active FROM reminders r JOIN alarms a ON r.alarm_id=a.id ORDER BY r.wake,r.id")?;
    let mut cursor = stmt.query([])?;
    let mut alerts = vec![];
    let mut deferred = vec![];
    while let Some(row) = cursor.next()? {
        let wake = row.get(2)?;
        let at = local(wake, now)?;
        let queue = if row.get::<_, bool>(4)? {
            &mut alerts
        } else {
            &mut deferred
        };
        queue.push(Alert {
            token: Token {
                id: row.get(0)?,
                wake,
            },
            alarm: AlarmId(row.get(1)?),
            time: format!("{:02}:{:02}", at.hour(), at.minute()),
            label: row.get(3)?,
        });
    }
    Ok(Snapshot {
        rows: load(db)?,
        alerts,
        deferred,
    })
}

/// 服务重启和年表变动时保留有效的补发机会，重算其他班休截止点。
pub(super) fn replan(db: &Connection, now: &ZonedDateTime, calendar: &Holidays) -> Result<()> {
    let sec = now.timestamp().as_second();
    for alarm in load(db)?
        .into_iter()
        .filter(|a| a.rule.enabled && a.rule.days >= 128)
    {
        let skipped: i64 = db.query_row(
            "SELECT skipped FROM alarms WHERE id=?1",
            [alarm.id.0],
            |r| r.get(0),
        )?;
        let base = if alarm.scheduled.is_some_and(|t| t <= sec) {
            sec - GRACE - 1
        } else {
            sec
        };
        let mut next = alarm
            .rule
            .next_with(&local(base, now)?, calendar)
            .ok_or(Error::Invalid)?;
        if next == skipped {
            next = alarm
                .rule
                .next_with(&local(next, now)?, calendar)
                .ok_or(Error::Invalid)?;
        }
        db.execute(
            "UPDATE alarms SET deadline=?1 WHERE id=?2",
            params![next, alarm.id.0],
        )?;
    }
    Ok(())
}
