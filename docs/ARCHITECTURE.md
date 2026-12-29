# 工程导览

P1.1 的业务仅为时间主体。没有全局插件注册器。配置注册表只描述设置，组件标识不再借用页签序号。

| 包 | 起点（相对 crates/） | 所有权与约束 |
|---|---|---|
| isola | isola/src/main.rs、cli.rs | CLI 解析、用户目录、进程退出码。无参数才装配桌面 |
| isola | isola/src/desktop/mod.rs、config/monitor.rs | 主线程持有托盘和 GPUI 句柄，配置线程串行处理文件和托盘动作 |
| isola-core | isola-core/src/time.rs、config/ | 外部注入 civil::Time。格式化、刷新策略和候选配置不访问文件系统或桌面 |
| isola-macros | isola-macros/src/settings/ | darling 解析属性、model 校验、expand 生成静态描述和访问闭包 |
| isola-ui | isola-ui/src/island.rs、surface.rs | 读数测量、每帧渲染、唯一唤醒任务、裁剪回调。无平台句柄所有权 |
| isola-platform | isola-platform/src/desktop.rs、console.rs、windows.rs | 单实例命名事件、托盘回调、中断信号、原生窗口裁剪 |

## 生命周期

主进程启动时取得 Windows 会话事件。第二实例只唤醒首实例。控制台中断和托盘回调只入队。应用退出时丢弃 Monitor，发送 Stop 并回收配置线程。Desktop 通过事件唤醒等待线程后 join。托盘析构解除菜单及图标回调。没有后台轮询时钟线程。

时间读数属于 time，独立于将来的 time.clock 详情。每次 render 取一个本地时刻，读数和调度共用。托盘隐藏仅影响 presented，time.enabled 控制组件。关闭唯一组件时命中区为空，保留托盘与配置监听以便重新启用。精度、显隐或启停改变即释放旧计时任务。

## 配置链路

CLI → resolve → Edit → commit。托盘 → Signal::Toggle → 锁内读取最新值 → 同一 commit。commit 在旁路锁内合并并校验，使用 toml_edit 更新目标键，写前回读比较，同目录临时文件同步后原子替换。CLI 命名事件唤醒运行实例，外部文件变化由 notify 监听目录，150ms 防抖。等价快照去重。错误不下发。UI 只接收有效 Preferences。

Source::Settings 用于测试预留入口，目前无设置窗口。将来窗口要在锁内判断草稿基线冲突。新增业务先选清楚所有者，不能将调度、通知和悬停揉进同一个 Page。
