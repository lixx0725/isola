# 时间开发指南 · P1.2 第三批

## 新功能先确定归属

判断关闭子功能后用户还希望保留什么。必须继续存在的读数和跨页面共享的偏好交给父组件。只在某项任务活跃时出现的内容由功能提供。设置跟随它控制的对象，快捷入口只投递意图。

| 位置（相对 crates） | 职责与边界 |
|---|---|
| isola-core/src/services/time.rs | 系统与模拟时钟。民用时间显示日期，单调耗时计算时长 |
| isola-components/src/time/config.rs | Time、Clock、Timer、Completion 的配置描述、时长和顺序校验 |
| isola-components/src/time/view/ | TimeComponent 注册、精度、常驻读数、详情路由与子页装配 |
| isola-components/src/time/features/clock/ | 根据同一帧绘制时钟详情和秒刻度。毫秒开关调用父级快捷操作 |
| isola-components/src/time/features/timer/ | mod.rs 纯状态转换，draft.rs 分段编辑，view.rs 附属读数、摘要与操作页 |
| isola/src/app/countdown.rs | 真实和模拟两条时间线，调度登记、取消、到期以及策略合成 |
| isola/src/app/runtime.rs、desktop.rs | 消息等待、有效偏好、时间来源、业务快照和 GPUI 桥接 |
| isola-ui/src/island/ | input.rs 路由输入，render.rs 排版与过渡，mod.rs 管理注册、裁剪和唤醒 |

Component 可以没有 Compact，Feature 可以没有 Panel。当前 Feature 是模块约定。按需实现 Compact、Preview、Panel，通过父组件声明入口。聚焦按入口由 View::focus 返回独立 Focus，外壳校验资格、测量与互斥。任务可以没有视图。不要为了满足接口而返回空白占位。

## 注册与页面

1. 启动时构造 TimeComponent、TimerView 和宿主 Countdown。Clock 是无状态渲染函数。切页只切换显示内容，不启动后台任务。
2. time.tabs 过滤并排序已启用页签。点击主读数优先打开可见的 Clock，否则回落到唯一的 Timer。只有一页时隐藏底栏。无页时保留读数和双击聚焦。点击临时倒计时直接进入其操作页，即使已从 tabs 移除。
3. 功能附属身份为父组件和局部名称组成的二元组。accessory 以连续索引枚举，遇到 None 终止。不得用数组位置当作持久身份。Time 控制页签，岛控制槽位和命中区域。
4. 增加秒表时先写纯状态测试，再增加局部配置、模板、Tab 变体和路由。点击主读数的回退应选首个有效页。若只需显示已用时，可直接按经过量计算，不需要模拟定时事件。不把秒表挂在 Timer 的调度键上。

## 生命周期与时间来源

| 操作 | 计时和提示 |
|---|---|
| 开始 | 验证 1 至 359999 整秒，保存本轮总长和同源单调截止点，登记 Plan::after |
| 暂停、继续 | 撤销计划，保留精确余量。恢复时重新登记余量。界面向上取整 |
| 加一分钟 | 同时增加总时长和余量，上限 359999 秒。运行时重新登记截止点，暂停时维持暂停。再来一次沿用原时长 |
| 重置 | 设置页清零，重新输入正时长才可启动 |
| 关面板、切页、托盘隐藏、移除页签 | 任务继续，隐藏后不申请绘制帧 |
| 取消、停用 Time 或 Timer | 释放计划和提示。禁用再启用回到默认草稿 |
| 完成 | 取消计划，提交 Completed。默认真实 5 秒内可确认或再来一次，超时自动撤下。关闭通知、静默或环境抑制时直接回空闲 |
| 退出或重启 | 所有任务和时长草稿释放，只读取 TOML 偏好 |
| freeze、advance、resume | 真实任务在后台继续，模拟有独立状态。模拟期间结束的真实任务不会在返回后补播。切换来源会收起旧页面。模拟起点改变后丢弃旧模拟任务 |

用户动作经 Signal::Timer 进入后台；到期和取消也在同一线程结算。后台只发送状态变化，显示读秒由 RenderContext 采样。进度、页面和摘要共用状态。真实通知过期使用 Instant，冻结时也能退场。提醒中心目前每条时间线一份，未接多来源竞争。全屏检测限于 Windows Shell 返回的忙碌、演示、独占全屏及安静状态，不保证识别全部无边框游戏。

## 数据边界

倒计时和秒表不建表，不记录运行状态或上次使用时长。配置文件只保存偏好。未来 SQLite 由宿主管理连接与事务，组件定义查询和最新表结构。采用小写 snake_case，基本形式为 组件_功能，子表为 组件_功能_子资源，例如 time_alarm、time_alarm_exception。仅真正跨组件的表使用 system_ 前缀。停用闹钟释放运行任务，保留计划。禁止迁移、自动删库和将天气凭据写入表。天气仍预留 Windows 凭据 Isola/QWeather/v1。

## Windows 验收

先执行 isola start。确认 PowerShell 打印 Running 后可直接输入下一条命令。打开时间，进入倒计时。点击时、分、秒任一段输入两位，左右键切段，Tab 和 Shift+Tab 循环切段，上下键或滚轮调整，Shift 步进五，删除键清空当前段，Esc 撤销，Enter 开始。检查零秒不能启动。再按下列步骤验证模拟，操作之间等待界面更新。

```powershell
isola mock time freeze 2027-01-01 07:59:50
# 在岛上选择 10 分钟并开始，切回时钟或关闭面板
isola mock time advance 9m
isola mock time advance 59s
# 此时显示 00:01。暂停，推进 1s，余量应保持不变
isola mock time advance 1s
# 继续，再推进 1s。完成后等待真实 5 秒
isola mock time advance 1s
isola mock time resume
```

- 双击主时间和计时项分别验证进入与退出聚焦。计时项撤下后恢复正常布局。双击无额外提示或按钮。
- 关闭 Clock 后切换 time.ms。移除所有页签时仍能读取时间。关闭 Timer 后再启用，不能恢复旧任务。
- 检查 100%、150%、200% DPI，快速往返悬停，点击摘要的暂停或继续。托盘隐藏后重开。验证全屏、减少动效、关闭全局通知和来源抖动。
- 真实休眠恢复仍需实机验证。当前按进程单调耗时结算，未接 Windows 电源恢复信号，不保证计算休眠期间的全部时间。
