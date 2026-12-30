//! 进程间传递完整模拟快照。合并多次唤醒时，接收者仍能读到最终时间。
//! 设计约定：模拟仅属于当前运行会话。会话更换后旧通知不能跨时间线作用于真实任务。
use crate::files::{lock_file, write};
use isola_core::services::time::{Clock, MockClock};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

/// 进程生存期由独占文件锁确定。旧快照不跨启动恢复。
pub(crate) struct Session {
    /// 与配置、日志和真实数据隔离。
    state: PathBuf,
    /// 解析 freeze 时使用与宿主一致的有效时区。
    pub(super) config: PathBuf,
    /// 活跃宿主独占的文件。
    owner: PathBuf,
}
/// 桌面进程持有锁直至关闭，异常退出由系统释放。
#[cfg(any(windows, test))]
pub(crate) struct Owner {
    /// 保持操作系统文件锁。
    _file: fs::File,
}
impl Session {
    /// 只解析路径，不创建目录。
    pub(crate) fn new(config: &Path) -> Self {
        let dir = config.with_file_name("runtime");
        Self {
            config: config.to_owned(),
            state: dir.join("mock-time.txt"),
            owner: dir.join("mock-owner.lock"),
        }
    }
    /// 先清除历史时钟，避免异常退出后重放。
    #[cfg(any(windows, test))]
    pub(crate) fn open(&self) -> io::Result<Owner> {
        let _guard = lock_file(&self.state)?;
        let file = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&self.owner)?;
        file.try_lock()?;
        self.clear()?;
        Ok(Owner { _file: file })
    }
    /// 文件缺失即恢复真实来源。
    fn clear(&self) -> io::Result<()> {
        match fs::remove_file(&self.state) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
    /// 没有活跃宿主时拒绝模拟，不能在下一次启动时意外生效。
    fn ensure_active(&self) -> Result<(), &'static str> {
        let file = fs::File::options()
            .read(true)
            .write(true)
            .open(&self.owner)
            .map_err(|_| "Start Isola first")?;
        match file.try_lock() {
            Err(fs::TryLockError::WouldBlock) => Ok(()),
            Ok(()) => Err("Start Isola first"),
            Err(_) => Err("Cannot check mock session"),
        }
    }
    /// 主进程和 CLI 均读取完整的原子文件。
    pub(crate) fn read(&self) -> io::Result<Option<MockClock>> {
        let text = match fs::read_to_string(&self.state) {
            Ok(value) => value,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let invalid = || io::Error::from(io::ErrorKind::InvalidData);
        let (start, ms) = text.split_once(' ').ok_or_else(invalid)?;
        let mut clock = MockClock::freeze(start.parse().map_err(|_| invalid())?);
        clock
            .advance(Duration::from_millis(ms.parse().map_err(|_| invalid())?))
            .map_err(|_| invalid())?;
        Ok(Some(clock))
    }
    /// 查询不唤醒桌面。
    pub(crate) fn current(&self) -> Result<Option<MockClock>, Box<dyn std::error::Error>> {
        self.ensure_active()?;
        Ok(self.read()?)
    }
    /// 锁内读改写，跨 CLI 进程连续推进不丢步。
    pub(crate) fn edit(
        &self,
        change: impl FnOnce(Option<MockClock>) -> Result<Option<MockClock>, &'static str>,
    ) -> Result<Option<MockClock>, Box<dyn std::error::Error>> {
        let _lock = lock_file(&self.state)?;
        self.ensure_active()?;
        let previous = match self.read() {
            Ok(value) => value,
            // 损坏的临时文件不应阻止恢复真实时钟。
            Err(e) if e.kind() == io::ErrorKind::InvalidData => None,
            Err(e) => return Err(e.into()),
        };
        let next = change(previous)?;
        if let Some(c) = &next {
            write(
                &self.state,
                &format!("{} {}", c.start(), c.sample().elapsed.as_millis()),
                false,
            )?;
        } else {
            self.clear()?
        }
        #[cfg(all(windows, not(test)))]
        if !isola_platform::notify_running() {
            return Err("Desktop instance unavailable".into());
        }
        Ok(next)
    }
}
