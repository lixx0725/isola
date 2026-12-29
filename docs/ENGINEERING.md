# 开发与验证流程

## 增加配置

1. 在 isola-core/src/config/preferences.rs 维护默认值、serde 属性、garde 规则与 setting 元数据。在 config/mod.rs 加入 SettingId，必要时扩展 Editor 和跨字段检查。标识用规范路径，短名只在 CLI 解析。
2. 新字段类型同步检查 CLI 解析、宿主 config::patch 序列化和 Issue 错误映射。窗口应直接提交类型化 Edit，禁止通过拼接 shell 命令复用 CLI。
3. 更新 assets/config/config.toml 与 CONFIGURATION.md。补充权限、字段唯一性、非法组合、并发写入、未修改注释和回读一致性测试。不要给用户数据写迁移脚本。

## 增加组件或操作

先在核心写纯状态转换和固定输入测试。明确启用、停用、隐藏、重新启用和迟到事件处理。宿主拥有副作用和取消句柄，UI 消费快照并投递意图。原生调用只放平台层。新增帧源时明确失效条件，禁用后不得再唤醒。第二个实际实现出现时再评估是否提取共用接口。动作 ID 不依赖枚举顺序。改动宏时同步 tests/ui 负例并检验诊断。

## 验证矩阵

Windows MSVC 仓库根目录运行以下命令，CI 见 .github/workflows/windows.yml。

```powershell
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked -p isola
```

非 Windows 可运行工作区测试和 CLI，Windows 专用视图受 cfg 保护。另执行 cargo check 和 cargo clippy 时增加 --target x86_64-pc-windows-msvc。它们只检查代码，不代表完成链接或桌面验证。测试数据只能写临时目录。

Windows 桌面实测依次检查首次启动、重复启动、100%/150%/200% DPI、缺失字体、托盘隐藏恢复、切换毫秒、手动损坏与修复 TOML、禁用再启用、睡眠唤醒、Ctrl+C 和托盘退出。按 PERFORMANCE.md 留存环境及测量。更新 HANDOFF.md 后从干净源码树生成 Isola.zip，在空目录解压重跑验证。

## 以时间为样例接入第二个组件

1. 先区分共享服务与组件。能供多个业务使用的数据计算放 isola-core/src/services。展示规则放 features；纯计算不接收 GPUI 上下文。
2. 在 isola-ui/src/components/新名称/mod.rs 实现 Component。描述包含稳定 ComponentId、标题与 enabled 函数。activate 和 update 读取所需设置。deactivate 必须释放自身持有的任务。隐藏不经过停用。
3. 在同目录 compact.rs 实现 Compact。measure 返回内容宽度，不含两端留白；render_compact 返回内部元素；refresh 声明下一次唤醒。不要自己读取当前系统时间或为每个组件启动计时线程。
4. 在 components/mod.rs 声明模块，向 register_components 加一行注册。无需修改岛的 render。若新增配置，执行本文件开头的注册和校验步骤。扩展 Mock 时实现 mock/mod.rs 中的 MockProvider 并加入 PROVIDERS，避免在 CLI 枚举业务命令。
5. 使用测试组件检查身份冲突、启停边沿、回收和刷新合并。模拟只测试临时目录与受控时钟。Windows 实测在冻结时切换精度、隐藏再恢复、禁用再启用、推进跨年及 resume。确认模拟不改变配置。
