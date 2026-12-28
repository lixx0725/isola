# Isola · Agent 接手约定

先阅读 [用户说明](README.md)、[交接记录](docs/HANDOFF.md) 和 [设计约定](docs/DESIGN.md)。以仓库实际代码和用户最近的明确决定为准。

## 授权与版本

- 默认只讨论。仅当用户明确要求输出代码、编写或修改实现时才开始写代码。方案认可、提问和评审本身不授权改代码。
- 工作区版本固定为 **0.0.1**。只有用户明确要求升级才改根 Cargo.toml 的 workspace.package.version，随后同步 Cargo.lock 和文档。功能完成、修复、提交、路线图进度均不触发自动升级。不要自行创建版本标签或发布 Release。
- 不把本次初始上传的授权延伸到后续推送。保护用户未提交的更改和本地数据。不要提交日志、真实配置、个人信息或构建目录。

- 源码包统一命名为 `Isola.zip`，解压后只有一层 `Isola/` 项目根目录，名称不带版本号。包含新增源码，排除 target、.git 和字体。交付前解压到空目录，从解压副本验证编译。

## 工程原则

- 字体使用本机 Maple Mono NF CN，禁止内嵌、下载或随包分发字体。常驻时间默认显示秒。
- Windows 单屏，Rust 2024、GPUI。保留五个 crate，isola-macros 只生成编译期配置描述和访问器。按功能组织模块，未发生的需求不创建占位代码。仅在有明确替换需求时引入 trait。避免通用 Repository、Service、Manager 层叠。
- 代码标识符英文，源码说明中文。模块用 //!，结构体及全部字段、枚举及变体、trait、公开接口和重要方法用 ///。复杂流程交代原因、单位、失效条件。unsafe 块前说明调用前提、句柄所有权和释放规则。
- 应用日志统一英文，使用 tracing。新增 target 要更新 logging.rs 的允许列表。禁止逐帧打印或记录用户内容、路径、账号、验证码和凭据。
- 用户目录固定为 ~/.lixx/isola/。自动化测试用临时目录。配置增加字段前考虑旧版本的拒绝未知字段行为。新增依赖使用最新兼容稳定版，提交锁文件，避免无关升级。
- 开发结束更新 docs/HANDOFF.md 的完成范围、验证结果、已知缺口与下一步。用户可见行为变化同步 README.md。设计变化同步 docs/DESIGN.md。

## 验证

在 Windows MSVC 上从仓库根目录运行下列命令。无 Windows 桌面时区分跨目标检查、实际链接和实机运行，不能互相替代。

```powershell
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked -p isola
```

非 Windows 主机可运行 `cargo test --locked -p isola-core -p isola -p isola-platform -p isola-macros` 验证纯逻辑。涉及原生窗口的改动需要执行交接记录中的实机检查。

## 工程约束

- 阅读 [工程边界与扩展流程](docs/ENGINEERING.md)。核心、宿主与界面禁止 unsafe。Windows 调用限定在平台包，解释安全前提。
- 静态注册表统一管理时间页标识、顺序、预览与聚焦资格。禁止按枚举整数值索引、在渲染函数里提交业务写入或依靠动画结束投递业务事件。
- 配置默认值只在核心定义，统一写入 config.toml。旧版迁移、未知字段、未来版本和写失败都要验证。不要改动已发布 SQL 迁移文件。
- 当前不提供独立设置窗口、不提供聚焦按钮和提示。提醒只做静默视觉反馈，禁止加入音频播放或系统提示音。
- Windows 检查流程位于 .github/workflows/windows.yml。工作流仅验证，不负责发布。

## 接手检查

先读 [工程导览](docs/ARCHITECTURE.md) 和 [配置指南](docs/CONFIGURATION.md)。新增设置同步中文模板、稳定 ID、字段校验、热更新和往返测试。默认模板与核心值必须一致。仅用户显式要求时升级版本或推送。年度数据由用户本地维护，禁止打入源码包。引入依赖前按 [性能复核](docs/PERFORMANCE.md) 区分编译期、测试期和运行期成本。
