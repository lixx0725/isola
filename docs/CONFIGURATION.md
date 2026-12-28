# 配置指南

首次启动在 `~/.lixx/isola/config.toml` 创建[中文模板](../assets/config/default.toml)。已有配置按缺省值补齐，不自动覆盖。只读命令不会创建配置。程序运行时删除配置文件，监听器确认缺失后会重新创建。损坏的文件会保留，正在运行的主岛继续使用上一份有效配置。

## 顺序与可见性

| 配置项 | 影响区域 | 默认顺序 |
|---|---|---|
| `island.order` | 整个主岛 | weather、time、calendar |
| `time.order` | 时间能力内的常驻和临时读数 | clock、timer、watch、alarm |
| `time.tabs` | 展开时间面板的底部导航 | clock、alarm、timer、watch |

这三个列表允许只写部分标识，省略项按默认顺序追加。重复或未知标识会被拒绝。可选的 `tabs` 写在 `[time]` 下。排序不会启动任务。倒计时运行时出现，结束后释放原来的位置。

```powershell
.\isola.exe cfg island.order "calendar,time"
.\isola.exe cfg time.order "timer,clock,watch,alarm"
.\isola.exe cfg time.tabs "clock,timer,alarm,watch"
.\isola.exe cfg --unset time.tabs
```

`enabled` 控制能力入口，`visible` 控制常驻读数，`preview` 控制悬停内容。已设闹钟继续触发，已有计时可以完成或取消。若需停止某个闹钟，请在闹钟页关闭它。所有读数都隐藏时，空岛会让出桌面，运行 `.\isola.exe cfg time.enabled true` 和 `.\isola.exe cfg time.clock.visible true` 可恢复时钟入口。

## 常用调整

```powershell
.\isola.exe cfg font.family "Maple Mono NF CN"
.\isola.exe cfg font.weight 500
.\isola.exe cfg font.scale 1.05
.\isola.exe cfg island.scale 1.1
.\isola.exe cfg island.top_percent 6
.\isola.exe cfg appearance.shadow true
.\isola.exe cfg hover.delay 320
.\isola.exe cfg hover.switch 100
.\isola.exe cfg hover.leave 140
.\isola.exe cfg anim.speed 1.2
.\isola.exe cfg focus.double true
.\isola.exe cfg timer.presets "30,90,300,900"
.\isola.exe cfg time.timer.completion_hold_ms 2500
.\isola.exe cfg calendar.holiday_countdown_days 5
.\isola.exe cfg cal.copy "%Y/%m/%d"
```

时间预设用秒，悬停延迟和完成停留用毫秒。动画速度只影响界面过渡。日期格式使用 Jiff 的公历格式指令。生日倒数和假期倒数分别设为 0 可以关闭提前提示。生日当天祝福另由 `calendar.birthday_reminder` 控制。

## 查看与恢复

| 命令参数 | 作用 |
|---|---|
| `cfg --help`、`cfg hover.delay --help` | 查看全部键和短名、单项范围 |
| `cfg --path`、`cfg --validate` | 查看路径和校验结果 |
| `cfg --default`、`cfg --init` | 输出模板、仅创建缺失文件 |
| `cfg --list`、`cfg --diff` | 查看有效值、仅查看非默认值，生日和地点自动遮盖 |
| `cfg --unset KEY` | 恢复单项默认 |
| `cfg --reset --yes` | 先在同目录备份为 config-随机串.toml.bak，再重置全部偏好 |

重置保留数据库、年度文件和运行记忆。备份可能含生日明文。旧版、未知字段和格式不兼容的文件请先检查，避免多种编辑器同时保存。

## 天气设置

地点用 `weather.location`，短名 `wea.loc`。使用方法见 [用户说明](../README.md#天气)。已有排序保持原样，未写入排序的天气追加到末尾。开启后可用 `isola cfg island.order "weather,time,calendar"` 调整。

| 键 | 默认 | 作用 |
| --- | --- | --- |
| weather.enabled | false | 启动后台查询 |
| weather.visible / weather.preview | true | 常驻显示与悬停摘要，隐藏不停止同步 |
| weather.current_minutes / hourly_minutes / daily_minutes | 15 / 30 / 180 | 实况、逐小时与逐日间隔 |
| weather.alert.enabled / interval_minutes | true / 5 | 预警 |
| weather.precipitation.enabled / interval_minutes | true / 5 | 分钟降水 |
| weather.monthly_limit | 30000 | 本机自然月上限，含地点解析、失败和手动请求 |
| weather.daily_limit | 1000 | 本机自然日上限 |
| weather.hourly.enabled / weather.daily.enabled | true / true | 独立控制小时与逐日数据 |
| weather.alert.notify / weather.precipitation.notify | true / true | 仅关闭主动提示，保留查询与预览 |
| weather.precipitation.advance_minutes | 30 | 提前 1 至 60 分钟提醒 |
| weather.air_quality.enabled / weather.indices.enabled | false | 预留键，尚未接入，启用时校验拒绝 |

凭据只通过 weather auth 和 weather forget 管理。重置 TOML 会停用天气，凭据和缓存独立保留。
