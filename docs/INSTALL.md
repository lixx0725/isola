# 安装与进程管理

## Windows 首次安装

准备稳定版 Rust MSVC、Visual Studio C++ 桌面生成工具及 Windows SDK。解压到可写目录，不要只复制 crates/isola 子目录。编译需要完整 workspace 和 assets/config/config.toml。在项目根目录运行以下命令。

```powershell
cargo install --path crates/isola --locked --force
Get-Command isola
isola --version
isola start
isola status
```

Cargo 默认把可执行文件放在用户目录的 .cargo/bin 下。自定义过 CARGO_HOME、安装根目录或 PATH 时以 cargo install 的实际输出为准。安装后可以离开源码目录。程序不会修改 PATH、创建桌面快捷方式或设置开机自启动。仅支持 Windows 桌面，其他平台可以做配置、离线读数和测试。

也可直接从已授权访问的仓库安装。此方式需要 Cargo 可以获取仓库和依赖。

```powershell
cargo install --git https://github.com/lixx0725/isola.git --branch main --locked --force isola
```

## 运行行为

| 命令 | 行为 |
|---|---|
| isola | 正常启动，重复运行显示已有窗口。在已连接的前台控制台可按 Ctrl+C |
| isola start | 从当前可执行文件启动独立实例，窗口就绪后返回。已经就绪时不改变显隐 |
| isola status | 打印 Running、Starting or stopping 或 Stopped。查询成功返回 0，不能只凭退出码判断是否正在运行 |
| isola stop | 发送正常退出请求，等待会话标记释放。已停止时仍成功 |
| isola restart | 先正常停止，再执行当前路径对应的版本。停止超时不会重复启动 |
| isola config-path | 打印配置路径。进程控制不依赖配置有效性 |

P1.2 使用控制台子系统。短命令不再附加终端或安装退出回调。start 在独立进程组启动脱离控制台的子进程，等待 Ready 后结束。直接调用 isola start，避免用等待整个后代进程树的启动封装。资源管理器双击时可能短暂出现控制台。下例只对 stop 显式等待。后台启动不会继承命令管道，也不依赖终端保持打开。正常情况下可直接从托盘退出。

```powershell
$exe = (Get-Command isola -CommandType Application).Source
$stop = Start-Process -FilePath $exe -ArgumentList stop -NoNewWindow -Wait -PassThru
if ($stop.ExitCode -ne 0) { throw "Isola stop failed" }
cargo install --path crates/isola --locked --force
if ($LASTEXITCODE -ne 0) { throw "Cargo install failed" }
isola start
```

从没有 stop 命令的旧版本升级时先从托盘退出。卸载前同样先停止，再运行 cargo uninstall isola。用户配置、日志和凭据不由卸载命令清理。

## 故障定位与验收

- 找不到命令时检查 Get-Command isola -All 和安装目录，避免旧副本排在 PATH 前面。
- 看不到窗口时先执行 isola 唤起，再检查 isola cfg time.enabled、isola mock time status 和日志。隐藏或停用组件不等于进程退出。
- 状态处于过渡中超过 10 秒时检查日志和托盘。旧实例可能没有就绪或退出事件。命令超时不会强杀进程，也不保证加载较慢的进程随后不会就绪。
- 在同一登录会话中分别验证首次 start、重复 start、隐藏后 status、无参唤起、restart、连续两次 stop。检查只有一个托盘图标，控制终端关闭后后台进程仍可运行。还应验证已连接终端的前台 Ctrl+C。
- Windows CI 使用临时安装根目录进行 Release 安装、版本及状态调用。此步骤不执行桌面交互。Linux 的安装测试只验证打包与 CLI。
