# 接手记录 · 2026-12-29 · 0.0.1

交付阶段 P1.0 / P1.1，目标分支 main。旧版完整源码在 archive/pre-rebuild（d400a7924db1b20ead6a177312b2762352dc9d97）。交付提交以 git log -1 为准。先看 AGENTS.md、README.md、ARCHITECTURE.md 和 ENGINEERING.md。设计决定和依赖取舍见 DESIGN.md，后续详细验收见 REBUILD.md。

## 当前范围

单个 time 组件、秒/毫秒、时间样例、字体、配置增量写入与热更新、托盘、重复启动、Ctrl+C、英文日志。核心不再依赖旧 Page。模板进入 assets/config/config.toml，运行时使用 ~/.lixx/isola/settings/config.toml，根目录旧版文件不动。不使用 SQLite。后续天气必须保留 Windows 凭据目标。旧版功能未自动迁入，尤其不会调度任何闹钟。

## 验证证据和风险

Linux Rust 1.100.1，工作区测试 18 项通过（含 trybuild 套件中的 4 个错误样例）。已执行格式、Clippy 与 MSVC 目标检查。Windows 专有测试仅编译检查。实际链接、DPI、点击穿透、托盘退出、Ctrl+C、Windows 文件事件和功耗仍需实测。非 Windows 测试过滤桌面视图；命令见 ENGINEERING.md。配置仅支持标准分节表的增量写入，错误原文不会被覆盖。若无时间读数，检查进程是否被隐藏、time.enabled 和旧实例，随后检查日志。退出后可回到归档版，两个版本不能同时运行。

## 下一次从哪里开始

1. 用 Windows Release 按 UI.md 和 PERFORMANCE.md 核验已有功能。记录实际结果。
2. P1.2 先在 crates/isola-core/src 添加倒计时状态与可控时间测试。复查归档的 crates/isola-core/src/features/time/countdown.rs 和宿主 runtime 逻辑，不复制旧 Page。区分运行、暂停、结束、取消，禁用应清除恢复状态；隐藏不应终止任务。
3. 接入第二种组件行为后再归纳实际共用接口。SQLite 仅在确需持久化时加入，不引入 migrate。所有功能设置经 config::candidate 和 config::commit，保存成功再执行停用副作用。
4. 维护文档、测试和归档交付。禁止将路线图里的设置窗口、天气、消息通道、整岛抖动等写成已有能力。
