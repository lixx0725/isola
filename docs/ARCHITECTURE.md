# 工程导览

五个 crate 分别承担宿主、业务规则、桌面渲染、系统调用和编译期派生。业务规则不依赖 GPUI。日历只读取已验证的年度数据，独立于时钟。入口装配见 `crates/isola/src/main.rs`。

| 修改目标 | 从哪里开始 |
|---|---|
| 配置类型、默认值、字段访问 | isola-core/src/config 和 isola-macros/src/settings |
| CLI、文件保存、目录监听 | isola/src/cli 和 isola/src/config |
| 时间与日历 | isola-core/src/features 与 isola-ui/src/features 下的同名目录 |
| 驻留、手势、隐私、顺序 | isola-core/src/island |
| 计划、到期、稍后、取消 | isola-core/src/event 与 isola/src/runtime |
| 迁移、事务、运行记忆 | isola/migrations 与 isola/src/storage |
| 渲染、面板切换、预览、外部点击 | isola-ui/src/island |
| 字体、尺寸、表面、过渡 | isola-ui/src/theme 和 motion |
| 控件与单行编辑 | isola-ui/src/components |
| 系统窗口、托盘、终端 | isola-platform/src |

## 配置路径

Settings 派生读取字段属性，生成按稳定 ID 访问的描述表。编译期拒绝属性冲突，注册表测试检查跨组重名。命令行和快捷操作都经过来源权限、类型解析和整体校验。文件写入先锁再读，修改对应 TOML 键后重新解码，验证一致才替换。监听线程合并外部变更，命名事件加速 CLI 写入后的刷新。窗口只消费有效快照。设置窗口尚未实现。

## 任务路径

运行时接收 Action，SQLite 保存闹钟、发生记录和倒计时恢复点。调度线程按墙上时间与单调时钟分别处理闹钟和计时。完成和释放携带同一任务标识与截止点。切换配置仅改变后续展示和等待时间。主岛依据驻留理由、聚焦和静默提醒决定本帧可见项。

迁移 003 增加 runtime_state。初次读取旧倒计时秒数用于初始化，后续以数据库为准。旧生日年份标记仍可识别。常规写入不会刷新这些旧文件。启动和生日去重使用短连接，调度线程的连接只在本线程持有。

## 天气边界

宿主 weather/client 管理认证与网络，weather/data 转换响应，weather/worker 串行轮询。CLI 和后台共用带文件锁的本机计数。更新通过通道进入 GPUI，视图按地点过滤旧结果。缓存为 data/weather 下的本地文件，SQLite 仅新增闹钟班休迁移。平台 vault 只管理当前用户的 Isola/QWeather/v1 凭据。日志禁止输出 URL、身份、坐标、响应正文或私钥路径。

计数与锁位于 weather/budget，旧计数文件保留月累计。Windows availability 只读当前会话和网络连接提示，天气启用时后台每 15 秒检查一次。常驻线程以最新偏好调整间隔。网络限流 HTTP 429 后暂停后台天气数据请求 15 分钟。UI 的 weather/icon 和 weather/chart 单独负责图形绘制，时效与降水判定放在核心快照。
