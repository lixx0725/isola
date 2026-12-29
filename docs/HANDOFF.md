# 接手记录 · P1.1.5 · 0.0.1

基线 main 4f82981026a746e4c9fe497bc123d951d1277d6e，完整旧版 archive/pre-rebuild d400a7924db1b20ead6a177312b2762352dc9d97。最新提交以 git log -1 为准。先读 AGENTS.md、README.md、ARCHITECTURE.md、ENGINEERING.md。REBUILD.md 保留后续功能与验收设计。

## 本次变更

- 时间服务、配置类型、读数模型与组件视图分离。Island 只装配注册表、统一布局与调度。新增生命周期和激活测试。
- 配置恢复 ~/.lixx/isola/config.toml，锁跟随到同级。只接受最新结构，用户自行处理旧文件。没有数据库或迁移。不读写 Windows 凭据。以后天气仍使用 Isola/QWeather/v1。
- mock list 和离线样例可独立运行。实时 time freeze、advance、status、resume 要求已启动桌面实例，主窗口无模拟标记，排查时间不动时先检查 status。模拟快照只用于当前进程会话。
- 没有时间详情、倒计时、闹钟、日历、天气、设置页、Launcher、通知或插件。本次未改变发布版本，未增加依赖。

## 验证与风险

Linux Rust 1.100.1 工作区 24 项测试通过，含宏诊断、注册探针、时间边界、布局、文件协议和配置监听。格式、主机与 Windows MSVC 目标 Clippy、目标 check 见 ENGINEERING.md。当前宿主没有 Windows 桌面，不声明 Windows 链接、跨进程窗口通知或性能实测通过。文件协议测试在本地临时目录显式发送 Reload。实机需验证原生事件、重复启动、隐藏恢复、禁用时空区域、Ctrl+C、DPI 与实际帧间隔。配置增量写入使用分节表。无历史兼容要求。

## 下一个工作项

先核验 README 的实时模拟命令。P1.2 从 isola-core/src/features/ 的倒计时状态机与测试开始。分开暂停、取消、完成、禁用与隐藏。按业务 elapsed 推进，切换时钟不污染真实状态。按需加入最新 SQLite 结构，不引入迁移。倒计时属于 time 的附加内容，不向一级组件注册表塞入 time.timer。先参照 ENGINEERING.md 的新增步骤。待验证实际共用逻辑后再接秒表与闹钟。
