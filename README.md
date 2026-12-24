# Isola

Windows 桌面顶部的一枚小巧时钟。当前版本 **0.0.1**，仅提供源码。

## 使用

启动后，时钟出现在主屏幕工作区顶部中央。默认显示本地 24 小时时间。

| 操作 | 效果 |
| --- | --- |
| 点击时间 | 打开或收起时钟面板 |
| 切换「毫秒」 | 在 `18:48` 和 `18:48:32.527` 两种常驻显示之间切换 |
| 按 Esc 或切换到其他窗口 | 收起面板 |
| 点击面板中的「退出」 | 关闭 Isola |

毫秒数来自系统时钟，画面按显示帧率采样。软件不校准系统时间。普通模式按分钟刷新，系统改时后可能要等到下一次刷新。

## 在 Windows 上运行

需要 64 位 Windows、[Rust 稳定版](https://rustup.rs/) 和 Visual Studio Build Tools 的「使用 C++ 的桌面开发」工作负载，包含 MSVC、Windows SDK 与资源编译器。首次构建需要联网下载依赖。

解压源码，在含有 Cargo.toml 的目录中打开 PowerShell，执行以下命令。

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
cargo +stable-x86_64-pc-windows-msvc run --locked --release -p isola
```

以后可以直接打开 `target\release\isola.exe`。当前版本尚未经过 Windows 实机试用。请避免同时启动多个实例。

## 数据与故障排查

- 显示偏好保存在 `%USERPROFILE%\.lixx\isle\config.toml`，第一次切换时写入。开发和正式构建共用同一位置。
- 如果显示「设置未保存」，请先退出，检查目录权限并备份原配置。将配置改名后重启即可使用默认设置。
- 英文运行日志在 `%USERPROFILE%\.lixx\isle\logs\`，按日轮换，最多保留七个文件。
- 当前只有时钟和毫秒开关。倒计时、闹钟、消息、音乐、日历与天气仍在规划中。
