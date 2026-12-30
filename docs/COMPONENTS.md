# 组件接入与交互边界

从能运行的时间组件入手。先读 [产品基线](PRODUCT.md) 了解场景，下面只记录源码入口、失效条件和扩展步骤。审查编号对应 [基点审查](ARCHITECTURE-REVIEW.md)，当前进度见 [交接](HANDOFF.md)。

## 从一个操作追踪到画面

| 场景 | 从哪里开始 | 检查什么 |
|---|---|---|
| 新增内置组件 | isola-components/src/lib.rs 的 register_components → isola-core/src/component/registry.rs | 注册一次，描述符 ID 唯一。activate、update 和 deactivate 只按启停边沿分配或释放资源 |
| 常驻与临时读数 | time/view/mod.rs → isola-ui/src/island/mod.rs 的 items、relayout | 主体 source 为空，附属名稳定。顺序变化不改变身份。当前 accessory 从零连续枚举，首个 None 结束，新增第二项前覆盖第一项隐藏的场景 |
| 双击 | island/input.rs 的 press → View::focus → FocusState → relayout → island/render.rs | 只有同一 ItemId 的双击才能切换。按系统阈值延后有冲突的单击。隐藏、失焦、换源和配置重建都会取消待确认操作 |
| 聚焦内容 | time/view/compact.rs 与 time/features/timer/view.rs 的 Focus 实现 | 各自实现宽度、内容和刷新。系统约束高度。只读同一帧快照，禁止通过渲染启动或修改任务 |
| 面板 | open_panel → View::select → keep_panel → time/view/panel.rs | PanelSession 记住点击来源，页面由组件保存。Preview 必须有可见目标，Panel 只要求组件和当前页有效。仅由活动任务提供的页失效就关闭 |
| 键盘与滚轮 | isola-ui/src/input.rs → controls::time_segments → isola-core/src/input.rs | 分段动作由 Segments 消费。回车交给业务。编辑中 Esc 撤销，下一次才关闭面板。修饰快捷键留给后续路由 |
| 到期 | isola/src/app/runtime.rs → countdown.rs → desktop.rs → Island::content_changed | 操作异步提交。时间线独立。结束只撤回本任务的提醒，不清除同组件其他来源 |

## 最小扩展步骤

1. 定义业务状态、设置和稳定身份。仅需常驻读数时提供 Compact 即可，保留默认的可选能力。
2. 需要独占视图时按来源在 View::focus 返回 Some。单独测量、绘制并声明刷新，禁用或失效返回 None。字体测量与绘制使用相同字号。
3. 若多个入口共享面板，分别定义 has_panel 和 keep_panel。前者检查能否从这里进入，后者只关心当前页是否能继续操作。切换标签不重启任务。
4. 需要分段时间输入时给出各段上限、控件独立前缀与换算函数。滚轮与方向键共享步进。勿在业务视图重复匹配平台键名。
5. 先写无窗口测试，再验证桌面焦点、失焦、取消、禁用、快速反向、托盘显隐与模拟时间。新配置走 [工程流程](ENGINEERING.md)。

## 保留的设计与接入条件

| 契约 | 当前边界 | 后续接入时必须满足 |
|---|---|---|
| Activation、Presence、Residency | 纯类型和独立释放逻辑，尚未接入完整布局 | P3 单行 Launcher 由中键或快捷键打开。零命中区域需额外恢复入口。P4 逐项释放临时调用、活动、交互、聚焦与常驻原因 |
| FocusState::suspend / resume | 有状态测试，尚无闹钟 UI | 接管结束重新验证目标。普通消息不挂起 Focus。多实例前给同名项增加任务轮次，防止旧回调指向重开任务 |
| Detached、MessageIndicator | 有分离层优先顺序及入口状态，未接真实消息 | P5 最右侧白色呼吸灯独立命中。编辑、阅读优先，分离卡片只展示仍有效的最新消息。先合成消息，再验证真实来源能力 |
| Outline、View::outline | 已能查询计时进度，外壳尚未消费 | 第二批统一绘制和刷新。聚焦无进度时禁止继承后台任务，普通布局可让其他可见任务表达进度。移除重复绘制需与外圈同批完成 |
| 输入映射与设置 | 已接时间编辑与点击判定 | P2.1 接局部、全局快捷键冲突和 keymap.toml。P2.2 先限定主窗口关闭条件再加入设置窗口 |

## 桌面验收

- A02 从常驻时间和附属读数分别进入同一计时页，等完成反馈过期。保留已启用的计时页，若仅有临时入口则关闭。
- A04 在聚焦期间取消任务、禁用组件、关闭全局聚焦，确认恢复常驻布局。普通窗口失焦只关闭面板。
- A11 测数字替换、两位自动选段、边界、Shift 步进、清空和连续 Esc。界面聚焦与系统键盘焦点分别验证。
- A14 在不同系统双击时限下快速切换，观察首击是否误开面板、单击延迟是否可接受。检查 38 与 44 逻辑像素高度下的分离卡片位置和缩放。
