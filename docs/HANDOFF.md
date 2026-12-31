# 接手记录 · P1.4 · 0.0.1

## 当前设计与天气

先读[仓库规范](../.agents/skills/isola-design/SKILL.md)。实况与七日趋势在 isola-components/src/weather/view/chart.rs，预警交互在同级 view.rs。测试顺序见 [WEATHER.md](WEATHER.md)。检查预警详情长文、首尾留白、Tab 动效、日历外点与 Esc。Windows 真机、真实天气凭据与各缩放比例仍需实测。本次没有配置格式、数据库或依赖变更。

**桌面设置与提醒**　基点 046810f。先读[组件接入](COMPONENTS.md)、[时间工具](TIME.md)和[交互验收](UI.md)。窗口隐藏创建后先提交位置与尺寸再裁剪，外圈按可见身份仲裁。宿主串行处理 SQLite 和时间任务。

Windows 桌面待验收。检查冷启动闪窗、托盘显隐、缩放、模拟切换、休眠和聚焦期间闹钟接管。Linux 交叉检查可用系统 SQLite 绑定检查 Rust 类型，原生 bundled SQLite 和链接由 Windows CI 验证。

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
| 时间 | 常驻时分秒、毫秒、分离详情、秒刻度、托盘和热更新 | 已接双击聚焦和过渡，待桌面实测 |
| 配置 | 强类型快照、字段派生、CLI 别名、--info、-i、校验和原子写入 | 设置页体验验收、快捷键映射、布局编辑 |
| 模拟 | 实时冻结、手动推进、恢复、跨时区查询、离线读数、倒计时隔离 | 非时间来源 |
| 调度 | 显式驱动的到期计算、事件、取消、代次、恢复策略 | 已接倒计时，仍缺平台恢复信号和网络执行器 |
| 提醒 | 分级和去重、阶段、过期、抖动请求、独立消息摘要 | 倒计时已接整岛抖动和来源偏好，待通用多来源容器 |
| [天气](WEATHER.md) | 独立请求线程、凭据、地点缓存、预警收起、三页与演示 | 真实凭据、断网和高 DPI 验收 |
| [日历](CALENDAR.md) | 日期、单行预览、月历、复制、调休 | 生日、日程、跨组件关联延期 |
| 诊断 | 动态级别、崩溃摘要、跟踪命令 | Windows 后台崩溃实测 |
| 网络 | HTTP、GraphQL 和 Task 类型契约 | 通用执行器、GitHub、微信、邮箱 |

本版未接管 Win11 通知。天气密钥沿用当前用户 Windows 凭据 Isola/QWeather/v1。数据根目录 ~/.lixx/isola。不迁移、不删旧数据。不打包字体、节假日、密钥和运行文件。

## 下个可运行里程碑

先读 [TIME.md](TIME.md)，按 INSTALL.md 检查 PowerShell 短命令、关闭终端后的后台实例以及前台 Ctrl+C。执行 TIME.md 中的冻结、切页、暂停、来源切换和过期验证。优先确认高 DPI、焦点和输入区域。下一步按产品计划评审 Launcher 和驻留。不要还原倒计时持久化。表名采用组件_功能或组件_功能_子资源。

## 验证边界

Linux 可验证工作区测试、临时目录文件协议、宏诊断、格式和 Clippy。Windows MSVC 目标 check 与 Clippy 不包含链接。CI 和实机结果单独记录，不能将本地交叉检查写成真实 Windows 运行验证。模拟的命名通知在本地测试里显式发送 Reload 替代。桌面外观、帧率、空闲 CPU 和内存尚待实测。

第一批本地验证基线为 Linux 工作区测试、两目标格式与静态检查（Windows MSVC 仅交叉检查）。安装与运行验收须区分 Linux CLI 和 Windows 桌面。重点实测见 COMPONENTS.md，静态检查不能证明单击延迟、Esc、动画与 DPI 手感。

## 本次验收

入口在 app/preferences_window.rs、app/reminder.rs、app/runtime.rs 和 isola-ui/src/controls/readout.rs。先检查关闭设置窗口仍可计时、打开第二次设置只激活原窗口，再测试闹钟在倒计时聚焦期间接管及恢复。检查动作禁用、主动收起、重复震动、超时和跳过撤销。Windows 视觉表现需实机核对，跨目标检查不替代链接与运行。
