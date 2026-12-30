# 接手记录 · P1.2 · 0.0.1

**第一批**　基点 b2938e2。先读[组件接入指南](COMPONENTS.md)。[架构审查](ARCHITECTURE-REVIEW.md) 保留变更前证据。R2 已拆出 Focus 和延迟单击，R3 已分开面板与原入口。R9 的计时取消按具体提醒处理。已接手势与分段输入，接管、驻留、消息入口仍是独立契约。

下一批优先处理 R1、R4，复核 R10 和高 DPI。当前常驻读数仍有局部环，聚焦先用独立大读数，整岛进度和最终过渡未实现。单击跟随系统双击间隔，须在 Windows 复核延迟和焦点。

当前版本以 git log -1 为准。重建前完整代码在 archive/pre-rebuild 的 d400a7924db1b20ead6a177312b2762352dc9d97，仅用于对照。请勿将旧分支直接合并或重置当前主线。

## 五分钟接手

1. 读 AGENTS.md 和 README.md，确认用户最新指示、当前分支、未提交差异、Cargo.lock 和 Windows 目标。先保存他人修改。
2. ARCHITECTURE.md 定位入口和数据流。CONFIGURATION.md 对照模板。RUNTIME.md 区分可执行策略和待接线部分。UI.md、PERFORMANCE.md、ENGINEERING.md 规定实测与交付。REBUILD.md 是长期验收清单，历史决策见 DESIGN.md，新增决策和文档维护要求见 DECISIONS.md，安装见 INSTALL.md。
3. 先跑 cargo test --workspace --locked。改设置先看 config/tests.rs 中的模板一致性和 CLI 往返，再改源码。改时间先看 mock/time.rs 和 app/runtime_tests.rs，改任务先看 isola-runtime/src/schedule.rs。
4. 查看源码中“设计约定”标记，保留这些边界或更新相应测试及文档。Linux 测试不会编译所有 GPUI 分支，必须补 Windows 目标检查。

## 当前完成度

| 能力 | 可用部分 | 尚待完成 |
|---|---|---|
| 进程 | start、stop、restart、status 和正常唤起 | Windows 桌面验证、自启动延期 |
| 时间 | 常驻时分秒、毫秒、分离详情、秒刻度、托盘和热更新 | 已接双击聚焦和过渡，秒表与闹钟待做 |
| 配置 | 强类型快照、字段派生、CLI 别名、--info、-i、校验和原子写入 | 设置窗口、快捷键映射、布局编辑 |
| 模拟 | 实时冻结、手动推进、恢复、跨时区查询、离线读数、倒计时隔离 | 非时间来源 |
| 调度 | 显式驱动的到期计算、事件、取消、代次、恢复策略 | 已接倒计时，仍缺平台恢复信号和网络执行器 |
| 提醒 | 分级和去重、阶段、过期、抖动请求、独立消息摘要 | 倒计时已接整岛抖动和来源偏好，待通用多来源容器 |
| 网络 | HTTP、GraphQL 和 Task 类型契约 | 客户端、网络请求、天气、GitHub、微信、邮箱 |

本版没有 SQLite、天气凭据访问、Win11 全量通知接管。未来天气密钥沿用当前用户 Windows 凭据 Isola/QWeather/v1。数据根目录 ~/.lixx/isola。不迁移、不删旧数据。不打包字体、节假日、密钥和运行文件。

## 下个可运行里程碑

先读 [TIME.md](TIME.md)，按 INSTALL.md 检查 PowerShell 短命令、关闭终端后的后台实例以及前台 Ctrl+C。执行 TIME.md 中的冻结、切页、暂停、来源切换和过期验证。优先确认高 DPI、焦点和输入区域。P1.3 增加内存秒表，P1.4 再引入闹钟存储。不要还原倒计时持久化。表名采用组件_功能或组件_功能_子资源。

## 验证边界

Linux 可验证工作区测试、临时目录文件协议、宏诊断、格式和 Clippy。Windows MSVC 目标 check 与 Clippy 不包含链接。CI 和实机结果单独记录，不能将本地交叉检查写成真实 Windows 运行验证。模拟的命名通知在本地测试里显式发送 Reload 替代。桌面外观、帧率、空闲 CPU 和内存尚待实测。

第一批本地验证基线为 Linux 工作区测试、两目标格式与静态检查（Windows MSVC 仅交叉检查）。安装与运行验收须区分 Linux CLI 和 Windows 桌面。重点实测见 COMPONENTS.md，静态检查不能证明单击延迟、Esc、动画与 DPI 手感。
