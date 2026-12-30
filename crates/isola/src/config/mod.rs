//! 最新格式配置文件。宿主负责互斥与原子写入，校验统一交给核心。
//! 设计约定：先在锁内读取最新快照，再检查候选和写回结果。校验失败不能覆盖最后有效的用户配置。
use crate::settings::{self, Edit, Issue, Preferences, Source};
use std::{
    fs,
    io::{self, ErrorKind},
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
    settings::check(&prefs).map_err(Error::Invalid)?;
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
use crate::files::{lock_file, write};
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
    let key = edit.id.0;
    let mut table = doc.as_table_mut();
    let mut parts = key.split('.').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            let Some(value) = &edit.value else {
                table.remove(part);
                return Ok(());
            };
            let mut item = match value {
                serde_json::Value::Array(values) => {
                    let mut list = toml_edit::Array::new();
                    for value in values {
                        list.push(value.as_str().ok_or(Error::Format)?);
                    }
                    toml_edit::value(list)
                }
                serde_json::Value::Bool(v) => toml_edit::value(*v),
                serde_json::Value::String(s) => toml_edit::value(s.as_str()),
                serde_json::Value::Object(map) if map.len() == 1 => {
                    let (name, param) = map.iter().next().ok_or(Error::Format)?;
                    let mut inline = toml_edit::InlineTable::new();
                    inline.insert(name, param.as_i64().ok_or(Error::Format)?.into());
                    toml_edit::value(inline)
                }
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
    let next = settings::candidate(&base, source, &edits).map_err(Error::Invalid)?;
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
