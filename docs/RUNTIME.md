# 运行时接线指南

## 边界与生命周期

isola/src/app/runtime.rs 是已运行的配置线程，负责文件监听、快捷写入、模拟来源切换和快照投递。isola-runtime 是独立、无桌面依赖的策略库。它没有创建执行器、网络连接或轮询线程。当前时钟按 GPUI 帧或下一秒边界唤醒，不经后台队列。

组件通过明确的注册入口声明自身业务。UI 和核心均不引用具体组件。业务事件留在各组件内，SystemEvent 只描述稳定的系统输入。宿主接收平台回调后，应将相应事件和同一次业务时间快照传给 Scheduler。每个任务使用 Key(所属组件, 任务名, 实例号)。实例号需要在业务作用域内保持唯一，不用数组下标。Task 的 Output 由所属组件处理，系统不广播完整业务数据。

## 时间与调度

- AppServices::time 产生带区的 TimeSnapshot。now 用于日历规则，now.timestamp() 用于跨时区比较。elapsed 只在同一来源内比较。UI 和网络超时使用真实 Instant。
- 默认跟随系统时区。设置 tz 后对同一绝对时间进行转换。freeze 将本地时间按有效时区解析，拒绝不存在或重复的本地时间。模拟状态以带区起点和推进毫秒保存。恢复真实时间使用原始服务基准。
- Plan 支持多次 on 和一种时间规则，连续设置时间规则时最后一次生效。every 按实际派发点重新计时。after 使用单调经过量。at 使用绝对时刻。schedule 接受 Schedule 或闭包。next 必须严格推进或返回 None。
- 工作日闹钟未来应持有只读日历服务，按地区和调休表找下一次本地时间。不要把周一到周五硬编码成法定工作日。提前上岛和到点提醒以同一次发生为基准，修改、跳过、删除时同时取消。自定义规则禁止联网或读盘。
- 恢复休眠显式传入 Resumed。MissedPolicy 支持 RunOnce、Skip 和 Within。显式订阅恢复事件的任务仍会执行。最早到期前只等待一次。冻结状态下 wait 返回 None，advance 后必须由宿主主动 dispatch。切换时间线或调整时区后应按语义重建相应计划。
- register 相同 Key 原子替换旧计划。非法间隔或非未来的自定义规则返回错误。派发后再次计算失败时报告错误并停用该时间规则。接受结果前调用 accepts。取消和替换令旧票据失效。票据只在原调度器实例内有效，不能跨进程保存。同一代次内的并发请求仍需执行器提供互斥或序列号。

## 已接入的倒计时与未来网络任务

1. 宿主 app/countdown.rs 在每条时间线上各持有一个 Scheduler。启动时提供 Plan，停用子功能时逐项 cancel。单次任务交付结果后清理 Key。配置变更只替换受影响的计划。
2. 倒计时已接入 after、暂停、取消和后台等待。宿主收到到期、手动刷新或外部系统事件后 dispatch，按最短 wait 安排下一次唤醒。避免每帧扫描，也不能从 GPUI render 发送业务写入。
3. 具体任务用 Task 实现，后续网络执行器接收 Ticket，异步执行后在主线程检查代次和组件活跃状态。取消还需关闭在途请求。当前取消仅阻止队列继续派发和旧结果提交。
4. 引入天气时先注入假的 Http，再实现真实传输。GraphQl 在同一 HTTP 实现上扩展。不要给每个组件创建连接池。首个真实请求落地时再选择执行器、TLS 和库版本。限制并发、响应大小和重试，认证失败不盲目重试。Mock 不向真实来源发送请求。
5. 验证改城市后旧天气响应被丢弃，网络恢复与到期同时发生只派发一次，关闭预警任务不影响实况。日志仅记录英文的动作、耗时、结果类别，不记录用户输入、URL 查询、认证参数和响应正文。

## 提醒与消息

使用 Preferences::notice_policy 合成等级、开关与动效强度。宿主通过平台层在到期时读取免打扰、全屏和减少动态效果，传入 Environment。Center 接收已脱敏的 Notice<T>，使用来源和实例身份更新，按等级优先、同级最新展示。Upcoming、Active、Completed 分开提交。相同身份同一阶段更新不重复请求抖动。普通关闭使用 dismiss，功能停用使用 release。过期时间使用真实 Instant，宿主必须安排清理或在读取时调用 current。

Motion::Shake 只是一条渲染指令。当前移动整座岛的背景、边框及内容，保持命中区域与下方面板稳定。不能等动画完成才触发下一业务动作。独立交互也可通过 Policy::motion 申请视觉反馈。当前倒计时接入 Completed，普通和重要级别均可请求抖动。来源限制与实机验收见 TIME.md。

Inbox 只保存内存摘要，最多 64 条，账号与来源隔离。重复投递更新，撤回使用 revoke。展示统一走 summaries 的隐私参数。来源适配、未读、验证码动作、跨来源策略和过期定时清理仍需实现。关闭提醒不改变外部应用已读状态。不要把闹钟、降雨或文件驻留塞进消息列表。

## 可复现测试

```sh
cargo test --locked -p isola-runtime
cargo test --locked -p isola freeze
cargo test --locked -p isola-components
cargo test --locked -p isola-macros
```

重点检查 coalesce_replace_cancel、skipped_alarm_never_replays、update_is_quiet_and_expiry_is_independent、isolation、freeze_uses_configured_zone。新增业务必须补充真实输入与模拟输入共用的策略测试。

## 第四批

运行时共用一个等待点处理配置、倒计时和闹钟。秒表操作附带按下时刻，避免后台排队被计入暂停。SQLite 与 GPUI 不共享连接。闹钟只发快照和一次性动效强度，系统偏好约束抖动，关闭全局提醒时只在闹钟页待处理。暂未接入外部消息列表。恢复、时区与模拟约定见 TIME.md。
