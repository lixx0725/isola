# Isola 接手约定

## 设计入口

涉及界面设计、评审或交互实现时，先读 [.agents/skills/isola-design/SKILL.md](.agents/skills/isola-design/SKILL.md)，按任务读取其 references。支持仓库 Skill 的客户端可直接调用 $isola-design。用户提到旧版时按其中流程只读对照 archive/pre-rebuild。纯讨论保持只读。

开工前读 README.md、docs/HANDOFF.md、docs/ARCHITECTURE.md 和 docs/ENGINEERING.md，再按任务查阅配置、UI、性能和计划。以工作区源码和用户最新决定为准，区分已实现与愿景。检查分支、提交和本地差异，不重置别人的改动。

## 按任务定位

- 产品范围看 docs/PRODUCT.md。新增组件、输入、Focus、Launcher 与通知先看 docs/COMPONENTS.md。ARCHITECTURE-REVIEW.md 是变更前的基点审查。
- 修改交互时核对 UI.md、TIME.md 和相应 A 编号场景。时间线、调度和通知看 RUNTIME.md。验证方法看 ENGINEERING.md、PERFORMANCE.md。
- 中文注释区分“设计约定”“预留设计”“实现限制”“性能约定”。预留处写明用途、未接入部分与验证条件。保留已确定但暂时没有消费者的契约，避免空实现和全局屏蔽警告。

## 产品与交付

- 当前版本 0.0.1。用户明确升级前不改包版本、不打标签。Windows 单屏、Rust 2024、GPUI、静默视觉提示。本机 Maple Mono NF CN，不分发字体和节假日数据。
- 讨论或评审不自动授权修改。代码交付默认同步 GitHub，每次推送后附 Isola.zip 并在对话给出安装命令，不提供补丁，交付前核对远端最新提交，保留并发改动，不强推。归档 archive/pre-rebuild 保持不变。仅源码、单层 Isola/，从解压副本验证并核对 Git 树。排除编译产物、个人配置、数据库、密钥与日志。
- 配置与 SQLite 只支持最新结构，不写 migrate、旧格式解析和静默删库。若遇不兼容数据应保留并说明。天气接回后沿用当前用户的 Windows 普通凭据 Isola/QWeather/v1，不把秘密放入配置、日志或 ZIP。

## 工程要求

- 当前七个 crate。isola-components 拥有组件局部配置、业务和展示，isola/src/settings 组合根配置，isola-runtime 负责调度、消息和提醒策略。类型和纯策略放核心，I/O 在宿主，GPUI 只负责视图与输入，unsafe 限定在平台层并解释调用前提、句柄所有权与释放。过程宏仅生成配置元数据和访问器。
- 关键约束用 // 设计约定： 记录原因、失败后果和适用边界。原生安全前提仍用 // SAFETY: 。不要记录个人数据、对话或临时推演。模块用中文 //!，公开接口、类型、字段、枚举变体与关键方法用中文 ///。日志使用英文 tracing 并维护目标允许列表。不得逐帧输出或记录用户内容、路径、凭据。
- 静态内置能力，先有真实用途再引入 trait。后台任务要有释放路径，热路径避免锁、磁盘、网络和不必要分配。禁止在 render 提交业务写入。新增依赖核对运行与编译成本。
- 配置注册、默认值、类型化校验和候选快照共用，禁止给设置窗口复制 CLI 业务规则。新增项同步中文模板、入口权限、别名和往返测试。
- 每次设计或实现变化必须在 docs/ 记录决策背景、候选方案、选择理由、代价、边界、验证和后续条件。先更新 DECISIONS.md 索引，按需更新专题文档和 HANDOFF.md。禁止写入对话原文、内部推演或敏感数据。交付时同步 README、相关设计与交接记录。执行 ENGINEERING.md 验证矩阵，分列本机、跨目标、Windows 链接和桌面实测，未执行的检查不可报通过。
