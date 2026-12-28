-- 已发布的初始结构。后续修改追加迁移，不改写历史。
CREATE TABLE alarms (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    minute INTEGER NOT NULL CHECK(minute BETWEEN 0 AND 1439),
    days INTEGER NOT NULL CHECK(days BETWEEN 0 AND 127),
    label TEXT NOT NULL,
    enabled INTEGER NOT NULL CHECK(enabled IN (0, 1)),
    deadline INTEGER NOT NULL DEFAULT 0
);
