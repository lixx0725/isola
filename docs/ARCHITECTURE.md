# P1.4 工程导览

时钟服务始终独立于时间组件。时钟与倒计时分工见 [TIME.md](TIME.md)。窗口按 View 按需借用 Compact、Focus、Panel 和 Preview，不知道读数如何构成。目录均相对 crates/。

| 位置 | 责任 |
|---|---|
| isola/src/main.rs、cli/ | 主目录、日志、CLI 文本解析和进程入口 |
| isola/src/app/desktop.rs | 单实例、GPUI、托盘和真实 AppServices 的所有者 |
| isola/src/app/action.rs、runtime.rs | 修改意图、后台配置监听、快照事件 |
| isola/src/config/、files.rs | 配置校验落盘、原子替换和旁路锁 |
| isola/src/mock/ | 提供者注册、场景语法、临时会话文件 |
| isola-core/src/services/ | AppServices、FrameSnapshot、Clock、SystemClock、MockClock |
| isola-core/src/component/ | 身份、描述、生命周期、泛型注册表、刷新需求合并 |
| isola-components/src/time/readout.rs | Readout 负责格式化和时间组件刷新策略，不属于持久设置 |
| isola/src/settings/、isola-core/src/settings.rs、isola-macros/src/settings/ | 配置类型、入口权限、校验、派生注册表 |
| isola-ui/src/view.rs | View、Compact、Panel、Preview 与 RenderContext 展示契约 |
| isola-ui/src/island/、layout.rs、theme.rs | 可见行、外壳、命中区、统一唤醒与字体解析 |
| isola-ui/src/controls/、templates.rs | 通用控件、导航和插槽。功能专属样式在 isola-components |
| isola-ui/src/arbitration.rs、island/outline.rs | 外圈唯一归属、过渡和路径 |
| isola/src/app/alarms.rs | SQLite 连接、事务、计划恢复。规则与页面在 time/features/alarm |
| isola-platform/src/ | 会话命名事件、控制台、托盘、Win32 区域与句柄 |
| isola-components/src/lib.rs、time/ | 显式装配、时间配置、视图生命周期、紧凑内容和面板 |
| isola-runtime/src/ | schedule、notice、message 与 Task 契约 |
| isola-core/src/event.rs、services/network.rs | 公共事件、驻留原因、网络接口 |

## 第一批展示契约

[组件接入指南](COMPONENTS.md) 给出输入、聚焦、面板和任务的实际调用链。isola-core 的 presentation 保留展示身份、聚焦状态和区域策略，event 保存驻留语义，input 实现无平台依赖的分段编辑。isola-ui 适配 GPUI 事件，向组件借用当前形态。聚焦切换只重新布局，业务快照变化才需要重新协调组件。

## 组件路径

1. desktop 装配真实时钟与窗口。宿主将 register_components 的结果传给 Island::new。ComponentRegistry 保存每个组件一次，拒绝重复或空身份。当前只注册 time。
2. reconcile 对比已激活状态与 descriptor.enabled。首次启用调用 activate，持续启用调用 update，停用调用 deactivate。销毁时逆序释放剩余活动项。ComponentContext 仅借用已校验配置和共享服务。托盘显隐不改变启用状态。
3. rebuild 从活动实例中提取可选 Compact 和连续的 accessory 附属项，按顺序调用 measure，Row 计算完整前缀和宽度。空行不留边距。超出原生宽度时后续项暂不展示，Launcher 在 P3 接入。UI 负责维护原生裁剪缓存。
4. 每帧只采样一次。RenderContext 借用 FrameSnapshot 和 Theme。组件构建内部元素并返回 Refresh。外壳只组合容器，取最早唤醒，合并可见读数的下一次刷新，另有独立可撤销的悬停延迟。隐藏、禁用、换源会撤销旧任务。只读 UI 时刻始终使用 Instant。

## 写入与事件路径

CLI resolve → Action::Apply → config::commit。托盘 Precision → Signal::Toggle → Action::ToggleMilliseconds → 同一 commit。旁路锁内读最新快照，校验候选，toml_edit 修改目标字段，回读比较后原子替换。Windows 命名事件唤醒配置线程。手动保存由 notify 监听父目录，150ms 防抖。重复快照不下发，错误保留最后有效状态。Event::Preferences 到 UI 后统一刷新托盘和组件。Source::Settings 已有测试，但尚无设置窗口。

独立的模拟通路为 CLI → MockProvider → Session → 命名 Reload → Sources → Event::Services → set_services。快照保存完整起点与累计推进量，合并通知不会丢步。恢复复用原始真实时钟。elapsed 只在同一时间源内可比较。当前倒计时和未来计时任务必须区分时间线，不能把模拟任务写回真实数据。

## 资源回收

应用退出时 Monitor 发送 Stop 并回收后台线程。桌面单实例事件唤醒等待线程，托盘析构解除回调，操作系统释放会话文件锁。无后台秒轮询。业务时间使用 ZonedDateTime。跨区比较用 Timestamp，规则见 RUNTIME.md。

## 日期与天气

日历与天气独立注册，视图和局部状态归 isola-components，公共控件归 isola-ui。班休索引在 isola-core，宿主验证并热更新。天气的网络等待与时钟线程隔离。未来若有日历查询预报的真实需求，先区分只读查询、变更事件与用户动作，保持展示启用状态和数据可用性独立。当前没有组件间直接调用或新的跨组件 Trait。
