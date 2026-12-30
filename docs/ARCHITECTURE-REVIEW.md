# Isola 架构审查 · 第二阶段

基于 [P1.2 / b2938e2](https://github.com/lixx0725/isola/tree/b2938e2a55095a30505193c4e8b472d54b07a2a6) 与第一阶段 PRODUCT.md 的 A01～A14。2026-12-30。本文记录审查意见，未修改运行行为。

**保留七个 crate。先做三项局部调整**：把聚焦内容与外壳进度分开，把面板会话与打开它的临时读数分开，让绘制和裁剪共用一份几何数据。既有注册、时间采样、任务调度和配置提交路径足以支撑下一步。Launcher 的位置、Focus 的最终尺寸及真实消息来源仍待产品验证。

## 1. 影响当前体验的路径

### R1　倒计时进度在多数帧之间没有主动刷新

[计时视图](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/features/timer/view.rs#L237-L295) 用剩余时长除以总时长计算比例，但 refresh 只申请到下一个秒边界的延迟刷新。[运行页](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/features/timer/view.rs#L311-L336) 又绘制一条横线。[面板](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/view/panel.rs#L7-L21) 在切页动画后沿用计时读数的刷新请求。[外壳](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/render.rs#L84-L114) 合并这些请求，其他动画或毫秒时钟可能掩盖离散更新。由此可以解释阶梯感，无法推导全局 FPS。

**最小调整**　数字保留秒级唤醒。组件提供剩余比例、状态色及是否在推进，主岛沿实际外轮廓绘制一次。仅当前可见、正在推进且允许连续动效的外圈申请 Frame。冻结模拟、暂停、完成和隐藏后撤销这份请求，其他可见动画仍独立申请。复用 [Refresh 合并](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-core/src/component/mod.rs#L38-L55) 和 [现有调度](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/mod.rs#L263-L284)。禁用动效仍应准确表达当前比例。背景截止点不依赖绘制。

**验证**　关闭毫秒显示，分别观察 30 秒与 5 分钟，等待进入动画结束再采样。对照开启毫秒、切换聚焦、暂停、隐藏和恢复。记录屏幕刷新率、帧间隔分布、最大间隔及空闲负载，区分实际呈现和请求次数。关联 A09。

### R2　聚焦资格由颜色决定，双击先发生一次单击

[Compact 接口](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/components/mod.rs#L77-L87) 暴露 focus_color。[按下处理](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/input.rs#L14-L33) 用颜色有无判断聚焦资格。首次按下就可能选择页签并激活窗口，第二次按下再清掉 opened。[绘制循环](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/render.rs#L90-L137) 仍调用 render_compact 并叠加固定边框。截图中的内圈来自 R1，外圈来自这条路径。单击副作用可从代码确认，闪现程度须实测。

**最小调整**　沿用 [主体和附属项入口](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/components/mod.rs#L48-L75)，按目标查询可选 Focus，分别提供测量、内容和刷新。系统统一检查开关、目标是否存在及是否可聚焦。移除以颜色作为资格和边框的约定。倒计时复用同一份状态，独立排版。时钟可复用数字格式化。无需为每个组件补空视图。

**手势取舍**　只对同时支持单击和双击的目标做互斥判定。候选方案是首击立即给按压反馈，确认单击后才激活窗口，第二击同目标则取消待执行动作。代价是单击可能变慢。优先复用平台双击判定，实测慢双击、跨项点击、目标消失和快速反向后再定。关联 A04、A14。

### R3　同一张倒计时面板因打开入口不同而有不同寿命

[附属项](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/view/mod.rs#L73-L103) 仅在计时可见时存在。[完成提示到期](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola/src/app/countdown.rs#L103-L115) 后状态回到 Idle，[可见性](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/features/timer/view.rs#L87-L90) 变为假。[重建](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/mod.rs#L120-L146) 要求 opened 仍在可见行且能打开面板，失效就清空。即使放宽校验，[弹层绘制](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/render.rs#L138-L169) 仍在可见项循环内。

| 对照步骤 | 代码推导结果 |
|---|---|
| 保持倒计时页签启用，从计时附属项单击打开，等待完成提示过期 | 计时附属项消失，当前面板被关闭 |
| 从常驻时间打开，切到同一倒计时页，等待同一条件 | 时间主体仍在且有面板，面板可继续显示 |

**最小调整**　记录“哪个组件的哪张面板仍可操作”，另保留用于定位的来源。共享面板在循环外只绘制一次。来源消失时，仍启用的倒计时页回到可编辑状态；仅临时任务提供的入口且已无有效页时关闭。Preview 继续跟随目标，失效即收起。禁用组件始终释放相关交互。目标是同页同结果，无需保存整棵界面快照。关联 A02、A14。

### R4　阴影、面板和裁剪各自计算边界

[投影](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/surface.rs#L35-L46) 第二层下移 7、模糊半径 9 个逻辑像素。[主岛尺寸](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/mod.rs#L19-L29) 顶距 14、高 38，[收起裁剪](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/mod.rs#L219-L260) 下边界在 58，岛底在 52，仅余 6。投影偏移本身已超过余量。面板进入时 [绘制位置](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/render.rs#L149-L166) 还会下移最多 3，裁剪位置固定。[平台层](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-platform/src/windows.rs#L9-L48) 使用原生窗口区域。截图与裁剪风险吻合，是否还叠加系统投影尚未实测。

**最小调整**　用同一份几何结果描述主体、弹层和过渡包络。区分可绘制范围和可交互范围，保留区域缓存。先在浅色背景关掉一层投影做对照，逐档验证 DPI 和透明区点击穿透。单纯增大窗口区域可能拦截桌面点击。关联 A10。

## 2. 后续功能会遇到的边界

| 编号 | 证据与影响 | 建议介入时机 |
|---|---|---|
| R5 空布局 | [空行提前返回](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/render.rs#L12-L19) 且 [裁剪传入空区域](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/mod.rs#L249-L259)。若沿用此路径，空岛无法在该窗口显示 Launcher，零命中区域也接不到岛上的中键 | P3 前让系统调用入口独立于组件行。先保证全局快捷键或托盘能恢复。空布局中键若也要可用，须明确接收位置，不默认全局拦截桌面中键 |
| R6 身份与排序 | [Target](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/mod.rs#L7-L8) 已含组件和附属名，业务点击不依赖序号。但 [行测量](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/layout.rs#L14-L32) 只保留连续前缀，[元素 ID](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/render.rs#L84-L101) 用序号，附属项枚举 [首个空项即停止](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/mod.rs#L148-L159) | 秒表接入前测“无计时、有秒表”。枚举当前可见项，避免中间空洞。重排时保持稳定标识，按标识消费一次布局结果。多实例出现时再补实例号 |
| R7 迟到操作 | [操作信号](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola/src/app/runtime.rs#L24-L28) 只有动作和 frozen；[宿主](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola/src/app/countdown.rs#L134-L175) 区分真实与模拟，并按模拟起点重置，但两个不同模拟会话都可能为 frozen。现有 [调度票据](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-runtime/src/schedule.rs#L195-L226) 只保护调度路径 | 先用连续切换模拟起点和旧按钮回调做反例。需要时给异步操作带会话或轮次校验，不扩展到所有同步事件。不要把风险写成已复现的串线 |
| R8 设置窗口关闭 | [桌面入口](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola/src/app/desktop.rs#L53-L69) 注册任意窗口关闭即退出。单窗口下成立。若直接新增可关闭设置窗口，可能连主岛一并退出 | P2.2 新窗口前限定退出条件，分别测试关闭设置、关闭主岛与托盘退出 |
| R9 通知与接管 | [收件箱](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-runtime/src/message.rs#L13-L55) 已有身份、去重、过期与脱敏，但摘要迭代仅给文本。[提醒中心](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-runtime/src/notice.rs#L107-L155) 的 release 按整个组件清除。[倒计时](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola/src/app/countdown.rs#L45-L58) 目前在独立时间线内这样调用 | P1.4 若与闹钟共用中心，单次取消改为按具体提醒撤回，组件停用才整组释放。P5 让操作保留消息身份和更新代次，验证码延迟关闭不能匹配后来同 ID 的更新 |
| R10 多路唤醒 | [调度器](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/mod.rs#L263-L284) 有待执行唤醒时忽略新的 After。多条需求在同帧能正确合并，但跨帧出现更早截止时间时需确认旧请求是否已撤销。重建等路径已清空 wake | 增加确定性用例，先排 900ms、再请求 50ms。仅在确认存在不重建的提前唤醒需求时记录截止点并替换旧任务 |

## 3. 七个 crate 的取舍

| crate | 保留的资产 | 建议调整与边界 |
|---|---|---|
| isola | [等待与事件循环](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola/src/app/runtime.rs#L98-L159) 同时处理到期和配置防抖，[桌面桥接](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola/src/app/desktop.rs#L118-L156) 更新快照 | 保留单个等待点。秒表读数由时间差计算，无需每帧从后台发事件。处理 R7、R8 |
| isola-core | [注册与逆序释放](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-core/src/component/registry.rs#L27-L70)、[时间快照](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-core/src/services/time.rs#L15-L27)、[驻留原因](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-core/src/event.rs#L18-L29) | 重用 ComponentId 与 Presence。现有枚举不代表已实现多原因驻留。常驻由布局推导，交互由现存面板推导，最后一个原因消失才退场 |
| isola-runtime | [截止点与冻结等待](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-runtime/src/schedule.rs#L218-L238)、消息与提醒分开 | 保留纯策略和票据。普通消息不占主体，强提醒结束后按当下有效目标恢复。避免新增统一抢占引擎 |
| isola-components | [倒计时状态转换](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/features/timer/mod.rs#L44-L89)、[编辑草稿](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/features/timer/draft.rs#L33-L76)、[时间测量](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/view/compact.rs#L13-L36) | [键盘](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/features/timer/view.rs#L96-L134) 与 [滚轮](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/features/timer/view.rs#L171-L179) 共用步进意图。UI 统一翻译，时长范围和撤销留在草稿。加一分钟需新增业务动作并重排截止点，不能只改按钮 |
| isola-ui | [局部按键优先与 Esc](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/input.rs#L61-L80)、[隐藏清理](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/mod.rs#L190-L203)、[现有强调色](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/theme.rs#L3-L29) | 处理 R1～R6。先复用 accent 并补完成色，按透明度派生状态。把几何、交互和每帧绘制分清，无需通用主题编辑器 |
| isola-platform | [平台窗口区域](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-platform/src/windows.rs#L9-L48)、[进程与托盘](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-platform/src/desktop.rs#L125-L181) | 保留原生句柄边界。仅接收坐标和平台动作，组件无需知道 Windows 消息编号。先验 R4 与空布局入口 |
| isola-macros | [派生配置访问与元数据](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-macros/src/settings/expand.rs#L8-L112) | 维持现状。设置草稿复用 [候选校验](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola/src/settings/mod.rs#L80-L115) 与 [加锁提交](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola/src/config/mod.rs#L105-L128)，窗口处理编辑冲突，不把界面编排和业务规则塞入宏 |

**可简化的热路径**　[内容变化与聚焦重建](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-ui/src/island/mod.rs#L120-L170) 会再次执行注册表协调；[时间组件更新](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/view/mod.rs#L51-L65) 再次收集页签和 [预设](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-components/src/time/features/timer/view.rs#L55-L86)，时钟测量会排版十组数字。这发生在重建时，不能据此归因每帧卡顿。先统计一次切换的调用次数，再考虑只在配置、字体、时间源或内容尺寸变化时重新计算。拆分前保留草稿同步与隐藏页回退行为。

## 4. 第一阶段验收映射

“已有基础”仅指有相关逻辑或测试源码。“缺口”涉及未接入的功能。“冲突”表示现有路径与目标有明确差异。以下均非运行通过记录。

| 场景 | 评估 | 最小验证或下一步 |
|---|---|---|
| A01 空岛调用 | 缺口 R5 | 零项也能用快捷键恢复。若中键必须可用，先决定空岛的命中入口 |
| A02 临时驻留 | 冲突 R3，完整机制待 P4 | 先对比两个入口在提示过期后的面板，再补最后一项驻留释放 |
| A03 重排聚焦 | 已有基础 R6 | 移除前项，确认新索引不会继承旧项悬停、按压或聚焦 |
| A04 禁用与拒绝 | 已有基础 R2 | 全局关、组件停用、目标消失分别验证，重新启用不自动恢复旧聚焦 |
| A05 聚焦收消息 | 缺口 R1、R9 | 主体宽度和进度不变，右灯可达，下方卡片单独切换 |
| A06 编辑中连发 | 缺口 R3、R9 | 合成 30 条，检查草稿、选段、阅读位置和最新有效摘要 |
| A07 复制竞态 | 已有基础 R9 | A 复制成功后更新同 ID 或到达 B，旧延时任务只能收起原版本 |
| A08 接管中到期 | 缺口 R7、R9 | 闹钟接管时倒计时结束或重开，退出后不恢复旧目标 |
| A09 进度与隐藏 | 冲突 R1 | 先跑刷新需求组合，再在实机区分呈现间隔与业务到期误差 |
| A10 投影与穿透 | 待实测 R4 | 三档缩放、开合与反向、非激活状态、透明区点击 |
| A11 输入消费 | 已有基础 R2 | 编辑、Launcher、系统快捷键依次验证；一次 Esc 只消费一层 |
| A12 设置草稿 | 已有基础 R8 | 并发修改同字段、取消禁用、提交重排、关闭设置后主岛存活 |
| A13 来源与隐私 | 已有基础 R7、R9 | 真→模拟甲→模拟乙→真，穿插隐私和免打扰，旧操作失效 |
| A14 双击与页签 | 冲突 R2、R3 | 双击不打开面板，快速反向不中断计时，清空页签仍显示主时间 |

## 5. 建议的实施次序

1. **先固化反例。** 给 R3 两种入口、R2 手势互斥、R1 刷新合并写回归用例。保留现有 [生命周期和刷新测试](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola-core/src/component/registry.rs#L103-L134)、[无窗口模拟计时测试](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola/src/app/runtime_tests.rs#L113-L130)、[配置原子性测试](https://github.com/lixx0725/isola/blob/b2938e2a55095a30505193c4e8b472d54b07a2a6/crates/isola/src/settings/mod.rs#L124-L172)。优先覆盖原有测试没覆盖的边界。
2. **一次只改一个可观察行为。** 先修面板归属，再独立聚焦和手势，再统一外圈、读数与刷新。阴影按 R4 单独对照，避免同时调整模糊和裁剪后无法定位。最后恢复倒计时布局、重置和加时。加时前明确暂停、最大时长和「再来一次」采用的总时长。
3. **到对应阶段再扩展。** 秒表验证附属项顺序，闹钟验证提醒隔离，设置窗口验证退出边界，Launcher 验证空岛，通知验证同身份更新。先把现有壳层中可见项、弹层和裁剪的依赖拆开，无需为未来组件预建管理器、消息总线或新 crate。

**审查边界**　按固定提交选读七个 crate 的关键实现和测试源码，逐项对照第一阶段验收条件。没有提交源码变更，没有运行 Rust 测试、Windows 链接、桌面交互或性能采样。本文保留实现建议，具体界面尺寸、Launcher 位置和实机参数仍待验证。
