# Isola

Windows 单屏桌面时间岛 · Rust 2024 / GPUI · 0.0.1 · P1.1.7

本版聚焦常驻本地时间。默认显示时分秒，点击时间打开详情，再点时间、按 Esc 或窗口失焦收起。面板和托盘均可切换毫秒。左键托盘隐藏或显示，重复启动唤起原窗口。托盘退出或在已连接的控制台按 Ctrl+C。使用本机 Maple Mono NF CN，缺失时回退系统字体。

**这是重建版本。** 还没有双击聚焦、闹钟、倒计时、秒表、天气、日历、Launcher 或设置窗口。旧功能仍在 [归档分支](https://github.com/lixx0725/isola/tree/archive/pre-rebuild)。先退出旧版再运行。程序不接管旧任务，不能用作旧版闹钟替代品。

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

若命令行宿主不等待图形程序，可使用 `& $exe cfg | Out-Host` 查看输出。上述 mock time 命令仅打印格式化样例。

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

## 已预留能力

通知、消息和调度可在 isola-runtime 中独立测试。通知与预览设置目前只保存和校验，时间没有悬停预览。没有外部账号连接、实际桌面提醒、动画播放或联网任务。参阅 [运行时接线指南](docs/RUNTIME.md)。

## 配置与数据

首次运行创建 `~/.lixx/isola/config.toml`，保存后热更新。停用时间后可用 `isola cfg time.enabled true` 恢复。错误文件保留原文，运行时沿用最后有效快照，首次启动失败则使用内置默认值。日志位于 `~/.lixx/isola/logs/`。

运行目录已改回根目录。只接受最新结构，不迁移旧配置；如已有不兼容文件，请自行保管并移开后重启。当前不使用数据库，不读写 Windows 天气凭据。详见[配置说明](docs/CONFIGURATION.md)。

## 开发入口

先读 [AGENTS.md](AGENTS.md) 和[交接记录](docs/HANDOFF.md)。[工程导览](docs/ARCHITECTURE.md)说明模块边界，[开发流程](docs/ENGINEERING.md)说明新增设置和组件的步骤。[路线图](docs/ROADMAP.md)区分已交付和未来目标。
