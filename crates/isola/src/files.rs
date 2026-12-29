//! 配置和模拟快照复用的原子保存与旁路锁。
use std::{
    fs,
    io::{self, ErrorKind, Write},
    path::Path,
};
/// 同目录临时文件替换，首次创建不覆盖并发产生的文件。
pub(crate) fn write(path: &Path, text: &str, create_only: bool) -> io::Result<()> {
    let dir = path.parent().ok_or(ErrorKind::InvalidInput)?;
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    if create_only {
        file.persist_noclobber(path)
    } else {
        file.persist(path)
    }
    .map_err(|e| e.error)?;
    Ok(())
}
/// 使用独立锁文件，保证写入进程基于最新内容修改。
pub(crate) fn lock_file(path: &Path) -> io::Result<fs::File> {
    let dir = path.parent().ok_or(ErrorKind::InvalidInput)?;
    fs::create_dir_all(dir)?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path.with_extension("lock"))?;
    // 只锁定旁路文件，原子替换后其他进程仍然争用同一把锁。
    // 有界等待，防止外部进程长期持锁阻塞退出。
    for _ in 0..50 {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(fs::TryLockError::WouldBlock) => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            Err(fs::TryLockError::Error(e)) => return Err(e),
        }
    }
    Err(ErrorKind::TimedOut.into())
}
