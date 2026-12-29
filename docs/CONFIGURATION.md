# 配置接口

持久路径为 ~/.lixx/isola/settings/config.toml。用 isola config-path 获取实际路径。模板见 [config.toml](../assets/config/config.toml)。只使用最新格式，不读取根目录旧文件。配置和未来 SQLite 都不做历史迁移。凭据仍归 Windows 管理，当前版本不读取天气凭据。

| 规范键 | 别名 | 默认值 | 权限及校验 |
|---|---|---|---|
| time.enabled | 无 | true | 布尔值，CLI、未来设置页。false 释放时间刷新，托盘保留 |
| time.milliseconds | time.ms | false | 布尔值，CLI、托盘、未来设置页。秒始终显示 |
| appearance.font.family | font.family | Maple Mono NF CN | 1 到 96 个字符，不全为空白且不含控制符。CLI、未来设置页 |

isola config 与 isola cfg 等价。省略参数列出公开项，只给键则读取，附带值写入，--unset 删除显式值并恢复默认。布尔值采用 true 或 false。只读查询不会创建文件。check 校验实际文件，文件不存在时报错。mock time 为独立样例，不继承个人设置。

外部文件允许省略字段。空文件、类型错误、未知字段和非法值不覆盖有效运行状态。编辑时使用模板中的分节表，避免内联表，当前写入器只增量修改标准表。锁等待约 500ms 后报错。无文件时首次启动或写入创建模板。外部删除后监听器会重建默认模板。损坏时可先备份原文件再修复。当前尚无自动合并设置窗口草稿或 keymap.toml。
