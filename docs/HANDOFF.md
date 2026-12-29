# 接手记录 · P1.1.7 · 0.0.1

本次基于 main 的 af32105f2b186fc22f74f3bb68624105330c58e1。当前版本以 git log -1 为准。重建前完整代码在 archive/pre-rebuild 的 d400a7924db1b20ead6a177312b2762352dc9d97，仅用于对照。请勿将旧分支直接合并或重置当前主线。

## 五分钟接手

1. 读 AGENTS.md 和 README.md，确认用户最新指示、当前分支、未提交差异、Cargo.lock 和 Windows 目标。先保存他人修改。
2. ARCHITECTURE.md 定位入口和数据流。CONFIGURATION.md 对照模板。RUNTIME.md 区分可执行策略和待接线部分。UI.md、PERFORMANCE.md、ENGINEERING.md 规定实测与交付。REBUILD.md 是长期验收清单，历史决策见 DESIGN.md，新增决策和文档维护要求见 DECISIONS.md，安装见 INSTALL.md。
3. 先跑 cargo test --workspace --locked。改设置先看 config/tests.rs 中的模板一致性和 CLI 往返，再改源码。改时间先看 mock/time.rs 和 app/runtime_tests.rs，改任务先看 isola-runtime/src/schedule.rs。
4. 查看源码中“设计约定”标记，保留这些边界或更新相应测试及文档。Linux 测试不会编译所有 GPUI 分支，必须补 Windows 目标检查。

## 当前完成度

| 能力 | 可用部分 | 尚待完成 |
|---|---|---|
| 进程 | start、stop、restart、status 和正常唤起 | Windows 桌面验证、自启动延期 |
| 时间 | 常驻时分秒、毫秒、分离详情、秒刻度、托盘和热更新 | 双击聚焦、过渡动画、其他时间页签 |
| 配置 | 强类型快照、字段派生、CLI 别名、--info、-i、校验和原子写入 | 设置窗口、快捷键映射、布局编辑 |
| 模拟 | 实时冻结、手动推进、恢复、跨时区查询、离线读数 | 非时间来源、跨来源任务隔离 |
| 调度 | 显式驱动的到期计算、事件、取消、代次、恢复策略 | 常驻执行器、平台恢复信号、实际业务任务 |
| 提醒 | 分级和去重、阶段、过期、抖动请求、独立消息摘要 | GPUI 容器、真实抖动、交互、来源覆盖配置 |
| 网络 | HTTP、GraphQL 和 Task 类型契约 | 客户端、网络请求、天气、GitHub、微信、邮箱 |

本版没有 SQLite、天气凭据访问、Win11 全量通知接管。未来天气密钥沿用当前用户 Windows 凭据 Isola/QWeather/v1。数据根目录 ~/.lixx/isola。不迁移、不删旧数据。不打包字体、节假日、密钥和运行文件。

## 下个可运行里程碑

先按 INSTALL.md 验证安装、命令行退出、并发启动和升级。再在 Windows 实测打开、失焦、Esc、托盘隐藏、跨年、IANA 时区、冻结后切精度和重复启动。确认点击面板的开关不关闭面板，收起后下方区域可正常点击，检查高 DPI 下文字及投影。随后做 P1.2 的 time/timer，放在 isola-components/src/time 内，不作为一级岛组件。

先写暂停、恢复、取消、完成、禁用与隐藏测试。用业务 elapsed 或截止时间计算剩余量，避免按帧减一。接入单次唤醒并在完成时释放注册项。切换真实和模拟时钟不能混用经过时长。完成提醒先用通用 Center 模型，接线后再实现视觉效果。闹钟保存计划，禁用取消调度。倒计时禁用清理当前任务，保留上次设定时长。

## 验证边界

Linux 可验证工作区测试、临时目录文件协议、宏诊断、格式和 Clippy。Windows MSVC 目标 check 与 Clippy 不包含链接。CI 和实机结果单独记录，不能将本地交叉检查写成真实 Windows 运行验证。模拟的命名通知在本地测试里显式发送 Reload 替代。桌面外观、帧率、空闲 CPU 和内存尚待实测。
