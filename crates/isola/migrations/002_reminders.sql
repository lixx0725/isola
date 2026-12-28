-- 当前待处理或稍后提醒的事件。停止后不保留历史或标签副本。
CREATE TABLE reminders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    alarm_id INTEGER NOT NULL REFERENCES alarms(id) ON DELETE CASCADE,
    scheduled INTEGER NOT NULL,
    wake INTEGER NOT NULL,
    active INTEGER NOT NULL CHECK(active IN(0,1)),
    UNIQUE(alarm_id,scheduled)
);
CREATE INDEX reminders_wake ON reminders(active,wake);
-- 单个可恢复的倒计时，仅在状态变更时写入。
CREATE TABLE countdown (
    id INTEGER PRIMARY KEY CHECK(id=1),
    total_ms INTEGER NOT NULL CHECK(total_ms>0),
    paused INTEGER NOT NULL CHECK(paused IN(0,1)),
    value_ms INTEGER NOT NULL CHECK(value_ms>0)
);
