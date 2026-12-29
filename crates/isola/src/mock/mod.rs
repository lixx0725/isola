//! 按名称注册模拟来源。离线样例不访问桌面，实时场景仅作用于当前进程会话。
pub(crate) mod session;
mod time;
use session::Session;
use std::path::Path;

/// 每个提供者声明自己的语法，CLI 不解析业务参数。
trait MockProvider {
    /// 稳定的场景分组名。
    fn name(&self) -> &'static str;
    /// 可供 list 枚举的命令。
    fn scenarios(&self) -> &'static [&'static str];
    /// 参数已移除提供者名称。
    fn execute(
        &self,
        session: &Session,
        args: &[String],
    ) -> Result<String, Box<dyn std::error::Error>>;
}
/// 唯一装配入口，新增来源不修改 CLI 的命令分发。
const PROVIDERS: &[&dyn MockProvider] = &[&time::TimeProvider];

/// 解析统一入口，将命令转给已注册提供者。
pub(crate) fn dispatch(
    path: &Path,
    provider: &str,
    args: &[String],
) -> Result<String, Box<dyn std::error::Error>> {
    if provider == "list" && args.is_empty() {
        return Ok(PROVIDERS
            .iter()
            .flat_map(|p| p.scenarios().iter().map(|s| format!("{} {s}", p.name())))
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let source = PROVIDERS
        .iter()
        .find(|p| p.name() == provider)
        .ok_or("Unknown mock provider. Try mock list")?;
    source.execute(&Session::new(path), args)
}

/// 设计约定：真实时钟持有进程内基准。恢复时复用同一实例，不重置经过时长。
#[cfg(any(windows, test))]
#[derive(Default)]
pub(crate) struct Sources {
    /// 真实时间基准与宿主首次显示时共享。
    pub(crate) real: isola_core::services::AppServices,
    /// 上次接受的模拟快照，避免重复触发换源。
    frozen: Option<isola_core::services::time::MockClock>,
}
#[cfg(any(windows, test))]
impl Sources {
    /// 配置改变时复用当前时钟，禁止重置模拟进度。
    pub(crate) fn current(&self) -> isola_core::services::AppServices {
        self.frozen
            .clone()
            .map_or_else(|| self.real.clone(), isola_core::services::AppServices::new)
    }
    /// 只有来源实际改变才通知视图，读取错误保留当前快照。
    pub(crate) fn reload(
        &mut self,
        session: &Session,
    ) -> std::io::Result<Option<isola_core::services::AppServices>> {
        let next = session.read()?;
        if next == self.frozen {
            return Ok(None);
        }
        self.frozen = next.clone();
        Ok(Some(next.map_or_else(
            || self.real.clone(),
            isola_core::services::AppServices::new,
        )))
    }
}
