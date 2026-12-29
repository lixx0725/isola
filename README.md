# Isola

Windows 单屏桌面时间岛 · Rust 2024 / GPUI · 0.0.1 · P1.1.5

本版聚焦常驻本地时间。默认显示时分秒，托盘右键切换毫秒。左键托盘隐藏或显示，重复启动唤起原窗口。托盘退出或在已连接的控制台按 Ctrl+C。使用本机 Maple Mono NF CN，缺失时回退系统字体。

**这是重建版本。** 还没有时间详情、聚焦、闹钟、倒计时、秒表、天气、日历、Launcher 或设置窗口。旧功能仍在 [归档分支](https://github.com/lixx0725/isola/tree/archive/pre-rebuild)。先退出旧版再运行。程序不接管旧任务，不能用作旧版闹钟替代品。

## 构建和使用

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
& $exe cfg time.milliseconds true
& $exe cfg time.ms
& $exe cfg --unset time.ms
& $exe cfg appearance.font.family "Maple Mono NF CN"
& $exe check
& $exe mock time 23:59:59.999 --milliseconds
```

若命令行宿主不等待图形程序，可使用 `& $exe cfg | Out-Host` 查看输出。上述 mock time 命令仅打印格式化样例。

## 实时模拟

先启动桌面实例，再从第二个终端执行。以下操作只改变 Isola 业务时间，不修改系统时间。

```powershell
$exe = ".\target\release\isola.exe"
& $exe mock list
& $exe mock time freeze 2026-12-31T23:59:58
& $exe mock time advance 5s
& $exe mock time status
& $exe mock time resume
```

推进后读数应为 00:00:03。冻结期间不会自行走时，支持正整数 ms、s、m、h、d。用 resume 恢复，退出进程后下次启动也恢复真实时间。

## 配置与数据

首次运行创建 `~/.lixx/isola/config.toml`，保存后热更新。停用时间后可用 `isola cfg time.enabled true` 恢复。错误文件保留原文，运行时沿用最后有效快照，首次启动失败则使用内置默认值。日志位于 `~/.lixx/isola/logs/`。

运行目录已改回根目录。只接受最新结构，不迁移旧配置；如已有不兼容文件，请自行保管并移开后重启。当前不使用数据库，不读写 Windows 天气凭据。详见[配置说明](docs/CONFIGURATION.md)。

## 开发入口

先读 [AGENTS.md](AGENTS.md) 和[交接记录](docs/HANDOFF.md)。[工程导览](docs/ARCHITECTURE.md)说明模块边界，[开发流程](docs/ENGINEERING.md)说明新增设置和组件的步骤。[路线图](docs/ROADMAP.md)区分已交付和未来目标。
