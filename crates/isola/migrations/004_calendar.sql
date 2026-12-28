-- 普通位图保持原约束，已跳过的发生不能被年表刷新重新排入。
ALTER TABLE alarms ADD COLUMN calendar_mode INTEGER NOT NULL DEFAULT 0 CHECK(calendar_mode IN (0,128,129));
ALTER TABLE alarms ADD COLUMN skipped INTEGER NOT NULL DEFAULT 0;
