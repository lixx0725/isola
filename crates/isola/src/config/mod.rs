//! 最新格式配置文件。宿主负责互斥与原子写入，校验统一交给核心。
#[cfg(any(windows, test))]
pub(crate) mod monitor;
use isola_core::{
    Preferences,
    config::{self, Edit, Issue, Source},
};
use std::{
    fs,
    io::{self, ErrorKind, Write},
    path::Path,
};
use toml_edit::{DocumentMut, Item, Table};
/// 内置模板与类型默认值有独立一致性测试。
const TEMPLATE: &str = include_str!("../../../../assets/config/config.toml");

/// 错误不含用户输入值或路径。
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// 读取、锁或替换失败。
    #[error("Configuration I/O failed")]
    Io(#[from] io::Error),
    /// 无法按最新格式读取。
    #[error("Invalid config.toml structure or field type")]
    Format,
    /// 完整的字段校验结果。
    #[error("Invalid settings: {0:?}")]
    Invalid(Vec<Issue>),
}
/// 文件输入同样经过类型和业务校验。
fn decode(text: &str) -> Result<Preferences, Error> {
    // 编辑器原地保存可能先截断文件。空文件不是重置指令。
    if text.trim().is_empty() {
        return Err(Error::Format);
    }
    let prefs = toml::from_str(text).map_err(|_| Error::Format)?;
    config::check(&prefs).map_err(Error::Invalid)?;
    Ok(prefs)
}
/// 查询命令不产生文件。
pub fn load(path: &Path) -> Result<Preferences, Error> {
    match fs::read_to_string(path) {
        Ok(text) => decode(&text),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Preferences::default()),
        Err(e) => Err(e.into()),
    }
}
/// 同目录临时文件替换，首次创建不覆盖并发产生的文件。
fn write(path: &Path, text: &str, create_only: bool) -> io::Result<()> {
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
fn lock_file(path: &Path) -> io::Result<fs::File> {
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
/// 初次启动只创建缺失文件，损坏的配置保留给用户修复。
#[cfg(any(windows, test))]
pub fn initialize(path: &Path) -> Result<Preferences, Error> {
    let _lock = lock_file(path)?;
    if !path.try_exists()? {
        write(path, TEMPLATE, true)?;
    }
    load(path)
}
/// 逐层定位表，保留原文中与此次编辑无关的注释。
fn patch(doc: &mut DocumentMut, edit: &Edit) -> Result<(), Error> {
    let key = edit.id.setting().key;
    let mut table = doc.as_table_mut();
    let mut parts = key.split('.').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            let Some(value) = &edit.value else {
                table.remove(part);
                return Ok(());
            };
            let mut item = match value {
                serde_json::Value::Bool(v) => toml_edit::value(*v),
                serde_json::Value::String(s) => toml_edit::value(s.as_str()),
                _ => return Err(Error::Format),
            };
            if let (Some(old), Some(new)) = (
                table.get(part).and_then(Item::as_value),
                item.as_value_mut(),
            ) {
                *new.decor_mut() = old.decor().clone();
            }
            table.insert(part, item);
            return Ok(());
        }
        if !table.contains_key(part) {
            if edit.value.is_none() {
                return Ok(());
            }
            table.insert(part, Item::Table(Table::new()));
        }
        table = table
            .get_mut(part)
            .and_then(Item::as_table_mut)
            .ok_or(Error::Format)?;
    }
    Err(Error::Format)
}
/// 持锁读取、合并、整体验证和原子保存。托盘切换也在锁内读取最新值。
pub fn commit(
    path: &Path,
    source: Source,
    edits: impl FnOnce(&Preferences) -> Vec<Edit>,
) -> Result<Preferences, Error> {
    let _lock = lock_file(path)?;
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => TEMPLATE.to_owned(),
        Err(e) => return Err(e.into()),
    };
    let base = decode(&text)?;
    let edits = edits(&base);
    let next = config::candidate(&base, source, &edits).map_err(Error::Invalid)?;
    let mut doc = text.parse::<DocumentMut>().map_err(|_| Error::Format)?;
    for edit in &edits {
        patch(&mut doc, edit)?;
    }
    let updated = doc.to_string();
    if decode(&updated)? != next {
        return Err(Error::Format);
    }
    write(path, &updated, false)?;
    Ok(next)
}
#[cfg(test)]
mod tests;
