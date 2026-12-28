-- 运行记忆与用户配置分开，只记录秒数和提醒年份。
CREATE TABLE runtime_state (
    key TEXT PRIMARY KEY CHECK(key IN ('timer_seconds','birthday_year')),
    value INTEGER NOT NULL
) STRICT;
