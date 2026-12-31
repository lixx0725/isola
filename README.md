# Isola

[Isola 设计规范](.agents/skills/isola-design/SKILL.md)随源码提供。开发或评审界面时可直接引用 `$isola-design`，也可从 AGENTS.md 进入。天气实况按短时降水切换趋势，预报为七日温度区间，演示模式点击刷新轮换多云、降雨和降雪。

**[日历](docs/CALENDAR.md)与[天气](docs/WEATHER.md)**　悬停日期查看农历与近期事项，点击可编辑年月并复制日期。天气默认关闭，可在托盘设置的「天气」中先打开离线演示，再启用天气。实况、预报、预警共用底部导航。预警摘要的 × 同时收起岛上警告图标和摘要，详情仍可在预警页查看。

**升级提示**　如果配置中有 calendar.sunday_first，请删除该行，并在 [calendar] 下使用 week_start = "monday" 或 "sunday"。执行 `isola check` 检查配置。无需删除 isola.db。

**托盘设置与时间提醒**　右键托盘选择「设置…」，可调整通用、外观、动效、提醒、时间、日历、天气和诊断选项。关闭设置窗口后主岛继续运行。　闹钟支持标签、提前预告和跳过本次，秒表分列显示每段和累计时间。新配置按时钟、闹钟、倒计时、秒表排列。已有配置保留原顺序，执行 `isola cfg time.tabs clock alarm timer stopwatch` 可显示四页。闹钟计划保存在配置旁的 isola.db。旧 alarms.sqlite3 保留且不导入，请重新添加闹钟。详见[时间工具](docs/TIME.md)。

[产品设计基线](docs/PRODUCT.md) 汇总目标体验、待定问题和跨功能验收场景。当前可运行范围见下文。

Windows 单屏桌面时间岛 · Rust 2024 / GPUI · 0.0.1 · P1.4

本版支持常驻时间、时钟详情、内存倒计时、秒表和持久化闹钟。双击读数切换聚焦，结束提示默认停留 5 秒。默认显示时分秒，点击时间打开详情，再点时间、按 Esc 或窗口失焦收起。面板和托盘均可切换毫秒。左键托盘隐藏或显示，重复启动唤起原窗口。托盘退出或在已连接的控制台按 Ctrl+C。使用本机 Maple Mono NF CN，缺失时回退系统字体。

**这是重建版本。** Launcher 尚未接入。旧功能仍在 [归档分支](https://github.com/lixx0725/isola/tree/archive/pre-rebuild)。先退出旧版再运行。程序不接管旧任务，退出期间不触发闹钟。

## 安装与启动

Windows MSVC 环境下，解压后在包含 Cargo.toml 的 Isola 目录执行。首次安装前确认 PATH 中有 Cargo 的 bin 目录。

```powershell
cargo install --path crates/isola --locked --force
isola start
isola status
```

命令名是 isola。安装后在任意目录直接运行 isola 可显示已有窗口。isola start 在后台启动，已运行时保持显隐状态。isola stop 请求正常退出，isola restart 等待旧实例释放后重新启动。安装、更新、卸载和故障排查见 [安装指南](docs/INSTALL.md)。

## 开发构建和使用

安装 Rust stable MSVC、Visual Studio C++ 桌面生成工具及 Windows SDK。在项目根目录使用 PowerShell。源码包不含可执行文件、字体、密钥或节假日数据。

```powershell
cargo build --release --locked -p isola
.\target\release\isola.exe
```

另开一个终端执行下列命令。

```powershell
$exe = ".\target\release\isola.exe"
& $exe --version
& $exe config-path
& $exe cfg
& $exe cfg time
& $exe cfg time.timer
& $exe cfg time.ms --raw
& $exe cfg time.milliseconds true
& $exe cfg time.ms
& $exe cfg --unset time.ms
& $exe cfg appearance.font.family "Maple Mono NF CN"
& $exe cfg tz --info
& $exe cfg notification.shake on 2
& $exe cfg motion.mode -i
& $exe check
& $exe mock time 23:59:59.999 --milliseconds
```

查询单个配置会显示值和说明，脚本请加 --raw。上述 mock time 命令仅打印格式化样例。

## 实时模拟

先启动桌面实例，再从第二个终端执行。以下操作只改变 Isola 业务时间，不修改系统时间。

```powershell
$exe = ".\target\release\isola.exe"
& $exe mock list
& $exe mock time freeze 2026-12-31 23:59:58
& $exe mock time advance 5s
& $exe mock time status
& $exe mock time resume
```

也接受带引号的日期时间及原先的 T 分隔格式。推进后读数应为 00:00:03。冻结期间不会自行走时，支持正整数 ms、s、m、h、d。用 resume 恢复，退出进程后下次启动也恢复真实时间。

## 倒计时与提醒

点击时间，进入倒计时页。支持预设、分段输入、暂停、继续和取消。悬停临时读数可快捷操作。切换页签和隐藏窗口继续计时，禁用或退出立即释放，重启不恢复。到期静默提示，整岛抖动受全局偏好与系统环境约束。参阅[时间开发与验收指南](docs/TIME.md)。参阅 [运行时接线指南](docs/RUNTIME.md)。

## 配置与数据

首次运行创建 `~/.lixx/isola/config.toml`，保存后热更新。停用时间后可用 `isola cfg time.enabled true` 恢复。错误文件保留原文，运行时沿用最后有效快照，首次启动失败则使用内置默认值。日志位于 `~/.lixx/isola/logs/`。

运行目录已改回根目录。只接受最新结构，不迁移旧配置；如已有不兼容文件，请自行保管并移开后重启。当前不使用数据库，不读写 Windows 天气凭据。详见[配置说明](docs/CONFIGURATION.md)。

## 开发入口

先读 [AGENTS.md](AGENTS.md) 和[交接记录](docs/HANDOFF.md)。[工程导览](docs/ARCHITECTURE.md)说明模块边界，[开发流程](docs/ENGINEERING.md)说明新增设置和组件的步骤。[路线图](docs/ROADMAP.md)区分已交付和未来目标。
