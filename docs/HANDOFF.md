# 交接记录 · 0.0.1

## 当前实现

当前为 M2 倒计时版。时钟、悬停高亮、聚焦、毫秒偏好、托盘和单实例已接线。独立设置窗口推迟到第二个可配置能力或全局偏好出现时。已提供单任务倒计时，尚无秒表、数据库和外部应用接入。

| 从哪里读 | 重点 |
| --- | --- |
| crates/isola/src/main.rs | 唯一程序入口。AppContext 持有偏好路径及写保护标识，创建窗口并注入保存与裁剪回调 |
| crates/isola-core/src/lib.rs | Preferences、clock_text、until_next_second。纯函数接受同一帧的本地时间 |
| crates/isola-ui/src/lib.rs | Island 持有焦点、可取消唤醒任务和 Motion。动画反向从当前值继续，普通模式只保留一个唤醒任务 |
| crates/isola-core/src/interaction.rs | 切页、固定展开与互斥聚焦。状态不依赖动画结束回调 |
| crates/isola-core/src/countdown.rs | 分段输入、TimerId、截止点、暂停、追加、刷新间隔 |
| crates/isola-ui/src/bar.rs | 主岛布局和环形进度、完成退场。保留退场快照 |
| crates/isola-ui/src/timer.rs | 自定义时长、活动操作、快捷条与两页共用的底栏 |
| crates/isola-ui/src/clock.rs | 日期、时钟、60 格秒刻度和聚焦入口，仅读取本地时间 |
| crates/isola-ui/src/components.rs | 可复用的容器、按钮、开关和选项标签 |
| crates/isola-ui/src/motion.rs | 统一单调时钟采样与可反向过渡。diagnostics.rs 仅在过渡中出现至少 50ms 帧间隔时汇总告警 |
| crates/isola-platform/src/desktop.rs | 会话命名事件、等待线程、托盘和原生窗口显隐。第二实例在配置读写前退出 |
| crates/isola-ui/src/surface.rs | V21 双层阴影、分段渐变和按物理像素对齐的高光。只从系统字体列表选择 Maple Mono NF CN，不分发字体 |
| crates/isola-platform/src/lib.rs 内的 console 模块 | 附加父控制台并转发 Ctrl+C，GPUI 接收后退出。不要在控制台线程直接关闭窗口 |
| crates/isola-platform/src/windows.rs | 将逻辑区域按 DPI 转为 Win32 HRGN。合并岛和面板，移交或释放句柄 |
| crates/isola/src/settings.rs | 同目录临时文件同步后替换。无效或含未知字段的配置禁止覆盖 |
| crates/isola/src/logging.rs | 统一格式和允许列表，非阻塞写入，WorkerGuard 存活到程序退出 |

画布 368 × 305 逻辑像素，主体高 38，聚焦高 43，仅时钟时宽 112 或 148。尺寸规则见 motion.rs。主体上边距取主屏工作区高度的 7%，限 24 到 80。完整面板 320 × 202，间距 6。投影预留区域可能截获紧邻主岛的桌面点击。单实例名在同一会话的开发与发布构建间共享。应用退出放在系统托盘，终端启动支持 Ctrl+C。原生裁剪按离散状态预留空间，过渡中不逐帧重建。仅详情展开时用 32ms 间隔检查其他窗口左键，作为失焦事件补充，不记录坐标。

## 验证状态

Linux 主机使用 Rust 1.100.1，对 x86_64-pc-windows-msvc 运行全工作区全目标检查及严格 Clippy。主机执行 13 项 Cargo 测试，另用 rustc --edition 2024 --test crates/isola-ui/src/motion.rs 独立运行 4 项动画测试。Windows 单实例信号与句柄释放测试只完成交叉编译检查，尚未实际执行。未进行 Windows 链接及桌面测试。

## 下一步实机检查

1. Windows 执行 AGENTS.md 的命令，包括 cargo test --workspace --locked。用 100%、125%、150% 缩放检查顶部位置、字体和时间精度切换。
2. 悬停只高亮，点击展开。快速反向开合、外部点击、失焦、Esc、双击聚焦与取消、四角图标、慢速双击时是否短暂开合和毫秒偏好均需实测。检查高刷屏非激活帧率、掉帧告警、边缘阴影和跨日日期。
3. 托盘点击显隐，右键菜单切换，隐藏后重复启动恢复原进程，检查图标唯一。确认资源管理器重启、Ctrl+C、托盘退出、正常重启和隐藏时负载。
4. 验证 1 秒、跨小时、99:59:59、键盘和滚轮。检查从快捷条移到主岛、暂停后加时、休眠及隐藏后恢复、聚焦完成悬停、退场宽高、旧配置升级和无效配置保护。旧程序拒绝 timer_seconds 字段，回退前备份配置。
5. 下一项候选为秒表。仅在用户明确要求实现后开始。不要自动升级版本或推送。
