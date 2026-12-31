# 配置接口

持久路径为 ~/.lixx/isola/config.toml。用 isola config-path 获取实际路径。模板见 [config.toml](../assets/config/config.toml)。只使用最新格式，不导入上个版本的子目录文件，根目录文件按当前格式校验。配置和 SQLite 都不做历史迁移。凭据仍归 Windows 管理，当前版本不读取天气凭据。

| 规范键 | 别名 | 默认值 | 权限及校验 |
|---|---|---|---|
| time.enabled | 无 | true | 布尔值，CLI、设置窗口。false 释放时间刷新，托盘保留 |
| time.milliseconds | time.ms | false | 布尔值，CLI、托盘、设置窗口。秒始终显示 |
| time.tabs | 无 | ["clock","alarm","timer","stopwatch"] | 可见页签顺序，可为空，拒绝重复。禁用项自动跳过 |
| time.clock.enabled | 无 | true | 独立开关，关闭后仍可切换毫秒 |
| time.alarm.enabled | 无 | true | 关闭时保留计划，重新启用跳过已错过的发生 |
| time.alarm.advance | 无 | "5m" | 预告提前量，1 秒至 1 小时的整秒时长，0s 关闭预告 |
| time.alarm.focus_duration | 无 | "15s" | 独占提醒，1 至 120 秒 |
| time.alarm.compact_duration | 无 | "60s" | 独占结束后的驻留，1 至 3600 秒 |
| time.alarm.snooze | 无 | "5m" | 稍后提醒，1 至 3600 秒 |
| time.alarm.shake_duration | 无 | "600ms" | 单次震动，200 至 1200 整毫秒 |
| time.alarm.repeat_shake | 无 | true | 独占期间允许一次补震 |
| time.alarm.shake_interval | 无 | "5s" | 补震延时，1 至 60 秒，达到独占时长时取消补震 |
| time.stopwatch.enabled | 无 | true | 禁用释放读数和计次 |
| appearance.progress | 无 | true | 统一控制任务外圈，关闭不影响业务 |
| time.timer.enabled | 无 | true | 关闭同时释放任务和临时读数 |
| time.timer.default | 无 | 5m | 1 至 359999 整秒 |
| time.timer.presets | 无 | 1m、5m、10m、25m | 最多六项，按秒去重 |
| time.timer.notification.enabled | 无 | true | 还需全局开启 |
| time.timer.notification.level | 无 | normal | silent、normal、important |
| time.timer.notification.duration | 无 | 5s | 1 至 60 整秒，按真实时间过期 |
| time.timer.notification.shake | 无 | { on = 2 } | off 或 1 到 5，取全局上限 |
| focus.enabled | 无 | true | 双击聚焦 |
| appearance.font.family | font.family | Maple Mono NF CN | 1 到 96 个字符，不全为空白且不含控制符。CLI、设置窗口 |
| system.time.timezone | tz | system | system 或有效 IANA 时区名。切换时区保持绝对时间点 |
| motion.mode | 无 | system | system、full、reduced、off。已供提醒策略读取 |
| notification.enabled | 无 | true | 全局静默通知权限 |
| notification.shake | 无 | { on = 2 } | "off" 或 { on = 1 } 至 { on = 5 } |
| preview.enabled | 无 | true | 倒计时摘要 |
| preview.delay | 无 | 260ms | 正时长，1ms 至 60s，毫秒精度 |
| preview.dismiss_delay | 无 | 180ms | 同上 |

isola config 与 isola cfg 等价。省略参数列出顶级组，给分组只显示直接子项，给叶键显示规范键、值和说明。--raw 只输出单一叶值的 JSON，附带值写入，--unset 删除显式值并恢复默认。布尔值采用 true 或 false。只读查询不会创建文件。check 校验实际文件，文件不存在时报错。mock time HH:mm:ss 为独立样例。实时 freeze、advance、resume 切换业务时钟并沿用当前精度，无需改动 config.toml。

外部文件允许省略字段。空文件、类型错误、未知字段和非法值不覆盖有效运行状态。编辑时使用模板中的分节表，避免内联表，当前写入器只增量修改标准表。锁等待约 500ms 后报错。无文件时首次启动或写入创建模板。外部删除后监听器会重建默认模板。损坏时可先备份原文件再修复。当前尚无自动合并设置窗口草稿或 keymap.toml。

## 文件与运行时状态

- config.lock 用于并发修改互斥，存在不代表有进程持锁。
- runtime/mock-owner.lock 由运行实例独占。runtime/mock-time.txt 保存模拟起点和推进毫秒数，旁路锁串行化并发推进。resume 删除快照，下一次启动也清除快照。不可用时真实时间仍可运行。
- mock time status 读取当前会话的目标时间。命名事件通知是异步的，CLI 成功表示已通知，不保证显示器已经呈现。模拟过程中无岛上标记。实时操作需要本机桌面实例；mock list 和离线读数不依赖桌面。

## 开发者示例

```powershell
isola cfg
isola cfg time
isola cfg time.ms
isola cfg time.ms --raw
isola cfg time.tabs timer clock
isola cfg time.timer.presets 30s 1m 5m
isola cfg time.timer.notification.shake off
isola cfg notification.shake --info
isola cfg notification.shake on 4
isola cfg notification.shake off
isola cfg motion.mode -i
isola cfg preview.delay 0.26s
isola cfg tz Asia/Shanghai
isola cfg tz --unset
```

交互模式使用终端编号或选项名，空行取消。标准输入或错误输出重定向时拒绝交互。未启用 CLI 权限的字段不出现在列表中。枚举按 serde lowercase 外部标记保存。SettingValue 只生成无参和单个 usize 载荷的选项，复杂对象需要单独的编辑器。列表以空格分隔，用 "[]" 清空。倒计时偏好使用整秒文本，预览时长使用透明 Delay 新类型，序列化规范值为整数毫秒加 ms。编辑器入口的值和 TOML 回读必须等价。

设置描述按规范键排序保存在单份 Vec 中。逗号分隔的 alias 只在入口匹配，冲突由注册检查和测试捕获。SettingId 由字段常量生成，例如 Time::MILLISECONDS，不能把任意外部字符串直接当作受信键。字段文档成为 --info 说明。新能力即使未装配，也必须在说明中标明当前生效范围。

## 字段归属

isola/src/settings/preferences.rs 是唯一根快照，isola/src/config/ 仅负责编解码、文件锁和事务。time/config.rs、isola-ui/src/config.rs、isola-runtime/src/config.rs、isola-core/src/services/config.rs 分别定义局部设置。时间组件只通过 AsRef<Time> 获得局部投影。配置持久化键保持不变。

带 usize 的枚举项用 #[setting(min=1,max=5,default=2)] 声明参数，默认值超界时派生失败。isola cfg notification.shake on 会选用默认强度 2，on 4 显式设置。交互式输入空行仍然取消。范围帮助来自 SettingValue::OPTIONS 对应的派生常量。当前只开放小写无参选项和单 usize 参数，未实现任意复合表单。

## 第三批交互参数

沿用 Setting 的 ui、cli、quick 和 internal 标记。TOML 使用原字段，不新增用户数据，不需要迁移。单击确认、控件反馈及过渡时长是内部设计参数。Preview 的全局 delay 和 dismiss_delay 为基准，默认 260ms 和 180ms。倒计时分别提前 40ms 和 80ms，缩短后最低 100ms。全局设置已短于 100ms 时沿用原值。关闭预览对所有来源生效。

## 托盘设置窗口

右键托盘选择「设置…」。再次选择激活已有窗口。设置窗口只展示允许 UI 编辑且非敏感的字段。开关和选项直接提交，文本点击后编辑，回车或保存提交，Esc 丢弃草稿。列表使用逗号分隔，重置恢复单个字段默认值。更新使用已有设置注册表、候选校验、写锁和原子替换。文件写入失败时不发布新快照。托盘关闭主程序才会停止所有任务。

## 日历、天气与诊断

- calendar 支持 enabled、style、week_start、lunar、solar_terms、festivals、holidays、preview。style 可选 english、chinese、date、weekday、lunar。week_start 可选 monday、sunday。旧 sunday_first 不再接受，移除该字段并按需设置 week_start，不删除数据库。
- weather 的 enabled 默认关闭，location 默认空。preview、alerts、rain、air 控制可选展示或数据源，demo 为离线演示。凭据与缓存边界见 [天气](WEATHER.md)。
- log.enabled 控制普通日志，log.level 默认 info，接受 error、warn、info、debug、trace。log.retention 是 1 至 90 的十进制文本，默认 "7"，按日轮转的份数在重启后生效。log.crash 和 log.backtrace 独立控制崩溃摘要与调用栈。
- `isola cfg log.level debug` 调整记录级别。用 `isola logs --level debug --follow` 跟踪，`isola logs --open` 打开目录。查看过滤不改变记录策略。普通日志读取最新文件末尾至多 100 行，另附最后一次 crash.log，请核对时间。
- 后台 panic 同步写入时间、源文件名和行号，可选调用栈，不保存异常正文。系统强制结束、原生故障及磁盘不可写不保证有记录。
