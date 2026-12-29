//! 统一偏好文件。首次写入新版格式前保留原文，不在启动阶段改写用户文件。
use isola_core::config::{Issue, SettingId, Source};
use isola_core::{
    Preferences,
    policy::{MotionMode, Privacy},
};
use serde::Deserialize;
use std::{
    fs,
    io::{self, ErrorKind, Write},
    path::Path,
};

/// 文件结构版本，与应用和数据库独立。
const VERSION: i64 = 1;

/// 旧版没有版本号，使用可选字段以复用当前默认值。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Legacy {
    /// 旧版常驻精度。
    milliseconds: Option<bool>,
    /// 旧版最近时长，单位秒。
    timer_seconds: Option<u32>,
    /// 全局隐私。
    privacy: Option<Privacy>,
    /// 全局动效。
    motion: Option<MotionMode>,
}

/// 返回有效偏好和是否需要备份旧文件。未知字段和未来版本禁止写回。
fn decode(text: &str) -> io::Result<(Preferences, bool)> {
    let mut table: toml::Table = toml::from_str(text).map_err(|_| ErrorKind::InvalidData)?;
    let (prefs, legacy) = match table.remove("schema_version") {
        Some(toml::Value::Integer(VERSION)) => {
            (table.try_into().map_err(|_| ErrorKind::InvalidData)?, false)
        }
        Some(_) => return Err(ErrorKind::InvalidData.into()),
        None => {
            let old: Legacy = table.try_into().map_err(|_| ErrorKind::InvalidData)?;
            let mut p = Preferences::default();
            if let Some(value) = old.milliseconds {
                p.time.clock.milliseconds = value
            }
            if let Some(value) = old.timer_seconds {
                p.time.timer.last_seconds = value
            }
            if let Some(value) = old.privacy {
                p.privacy = value
            }
            if let Some(value) = old.motion {
                p.motion = value
            }
            (p, true)
        }
    };
    if let Err(issues) = isola_core::config::check(&prefs) {
        let message = issues
            .into_iter()
            .map(|issue| {
                let field = issue.id.setting();
                format!("{}  Expected {}", field.key, field.format())
            })
            .collect::<Vec<_>>()
            .join("\n");
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            InvalidFields(message),
        ));
    }
    Ok((prefs, legacy))
}

/// 仅公开可安全输出的错误，不将 TOML 内容或系统路径送到 CLI。
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct InvalidFields(pub String);

/// 只有文件缺失时静默使用默认值。
pub fn load(path: &Path) -> io::Result<Preferences> {
    match fs::read_to_string(path) {
        Ok(text) => decode(&text).map(|(p, _)| p),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Preferences::default()),
        Err(e) => Err(e),
    }
}

/// 同目录临时写入并同步。备份使用不覆盖模式，防止误删已有副本。
pub(crate) fn write(path: &Path, text: &str, backup: bool) -> io::Result<()> {
    let dir = path.parent().ok_or(ErrorKind::InvalidInput)?;
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    if backup {
        file.persist_noclobber(path)
    } else {
        file.persist(path)
    }
    .map_err(|e| e.error)?;
    Ok(())
}

/// 只有校验失败带有字段标识，磁盘错误不携带配置原文。
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// 读写失败或已有文件损坏。
    #[error("Cannot update preferences. Check the file and permissions")]
    Storage(#[from] io::Error),
    /// 候选值未通过校验。
    #[error("Invalid preference")]
    Invalid(Issue),
}
impl From<ErrorKind> for SaveError {
    fn from(value: ErrorKind) -> Self {
        Self::Storage(value.into())
    }
}
/// 带中文注释的安装模板，测试保证与核心默认值一致。
pub const TEMPLATE: &str = include_str!("../../../../assets/config/default.toml");
/// 原子替换前串行化不同进程的写入。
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
    lock.lock()?;
    Ok(lock)
}
/// 文件缺失时排他创建。显式重置前验证并保存独立副本。
pub fn initialize(path: &Path, reset: bool) -> io::Result<bool> {
    if !reset && path.try_exists()? {
        return Ok(false);
    }
    let _lock = lock_file(path)?;
    if path.try_exists()? {
        if !reset {
            return Ok(false);
        }
        let text = fs::read_to_string(path)?;
        decode(&text)?;
        let mut copy = tempfile::Builder::new()
            .prefix("config-")
            .suffix(".toml.bak")
            .tempfile_in(path.parent().ok_or(ErrorKind::InvalidInput)?)?;
        copy.write_all(text.as_bytes())?;
        copy.as_file().sync_all()?;
        copy.keep().map_err(|e| e.error)?;
        write(path, TEMPLATE, false)?;
    } else {
        write(path, TEMPLATE, true)?;
    }
    Ok(true)
}
/// 测试用规范命令入口。
#[cfg(test)]
pub fn update(path: &Path, key: &str, value: Option<&str>) -> Result<(), SaveError> {
    let id = isola_core::config::resolve(key)
        .ok_or(ErrorKind::InvalidInput)?
        .id;
    commit(path, id, Source::Cli, value)
}
/// 在同一个锁内读取最新文件、只修改一个键、完整校验并原子替换。
pub fn commit(
    path: &Path,
    id: SettingId,
    source: Source,
    value: Option<&str>,
) -> Result<(), SaveError> {
    use toml_edit::{DocumentMut, Item, Table};
    let field = id.setting();
    let key = field.key;
    let _lock = lock_file(path)?;
    let original = match fs::read_to_string(path) {
        Ok(s) => Some(s),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let (prefs, legacy) = match &original {
        Some(text) => decode(text)?,
        None => (Preferences::default(), false),
    };
    let candidate = field
        .candidate(prefs.clone(), source, value)
        .map_err(SaveError::Invalid)?;
    let text = if original.is_none() {
        TEMPLATE.to_owned()
    } else if legacy {
        format!(
            "schema_version = {VERSION}\n{}",
            toml::to_string(&prefs).map_err(io::Error::other)?
        )
    } else {
        original.clone().unwrap_or_default()
    };
    let mut doc = text
        .parse::<DocumentMut>()
        .map_err(|_| ErrorKind::InvalidData)?;
    let mut table: &mut dyn toml_edit::TableLike = doc.as_table_mut();
    let mut parts = key.split('.').peekable();
    let name = loop {
        let part = parts.next().ok_or(ErrorKind::InvalidInput)?;
        if parts.peek().is_none() {
            break part;
        }
        if !table.contains_key(part) {
            if value.is_none() {
                return Ok(());
            }
            table.insert(part, Item::Table(Table::new()));
        }
        table = table
            .get_mut(part)
            .and_then(Item::as_table_like_mut)
            .ok_or(ErrorKind::InvalidData)?;
    };
    if value.is_some() {
        let mut next = match toml::Value::try_from(field.value(&candidate))
            .map_err(|_| ErrorKind::InvalidInput)?
        {
            toml::Value::Float(v) => toml_edit::value(
                (v as f32)
                    .to_string()
                    .parse::<f64>()
                    .map_err(|_| ErrorKind::InvalidInput)?,
            ),
            toml::Value::Array(values) => {
                let mut array = toml_edit::Array::new();
                for v in values {
                    match v {
                        toml::Value::String(s) => array.push(s),
                        toml::Value::Integer(n) => array.push(n),
                        _ => return Err(ErrorKind::InvalidInput.into()),
                    }
                }
                toml_edit::value(array)
            }
            toml::Value::Boolean(v) => toml_edit::value(v),
            toml::Value::Integer(v) => toml_edit::value(v),
            toml::Value::String(v) => toml_edit::value(v),
            _ => return Err(ErrorKind::InvalidInput.into()),
        };
        if let Some(old) = table.get(name).and_then(Item::as_value) {
            *next.as_value_mut().unwrap().decor_mut() = old.decor().clone();
        }
        table.insert(name, next);
    } else {
        table.remove(name);
    }
    let data = doc.to_string();
    if decode(&data)?.0 != candidate {
        return Err(ErrorKind::InvalidInput.into());
    }
    if legacy && let Some(text) = &original {
        let backup = path.with_extension("toml.v0.bak");
        if !backup.try_exists()? {
            write(&backup, text, true)?
        } else if fs::read_to_string(&backup)? != *text {
            return Err(ErrorKind::AlreadyExists.into());
        }
        tracing::info!(target:"config",schema_version=VERSION,"Legacy preferences backed up");
    }
    if original.as_ref() != Some(&data) {
        write(path, &data, false)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concurrent_edits_preserve_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(
            &path,
            "schema_version=1\n# keep this\n[calendar]\nvisible = true # keep too\n",
        )
        .unwrap();
        std::thread::scope(|scope| {
            scope.spawn(|| update(&path, "calendar.visible", Some("false")).unwrap());
            scope.spawn(|| update(&path, "time.clock.milliseconds", Some("true")).unwrap());
        });
        let prefs = load(&path).unwrap();
        assert!(prefs.time.clock.milliseconds && !prefs.calendar.visible);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("# keep this") && text.contains("# keep too"));
    }
    #[test]
    fn migrates_on_first_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let defaults = load(&path).unwrap();
        assert_eq!(defaults.time.timer.last_seconds, 300);
        assert_eq!(defaults.time.alarm.lead_seconds(), 300);
        assert!(!path.exists());
        let text = "milliseconds=true\ntimer_seconds=127\nprivacy='strict'\nmotion='reduced'";
        fs::write(&path, text).unwrap();
        let mut prefs = load(&path).unwrap();
        assert!(prefs.time.clock.milliseconds);
        assert_eq!(prefs.time.timer.last_seconds, 127);
        assert_eq!(prefs.privacy, Privacy::Strict);
        assert_eq!(prefs.motion, MotionMode::Reduced);
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        for value in [false, true] {
            prefs.time.clock.milliseconds = value;
            update(&path, "time.clock.milliseconds", Some(&value.to_string())).unwrap();
            assert_eq!(load(&path).unwrap(), prefs);
            assert_eq!(
                fs::read_to_string(path.with_extension("toml.v0.bak")).unwrap(),
                text
            );
        }
    }
    #[test]
    fn invalid_or_future_settings_are_protected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        for text in [
            "[invalid",
            "unknown=true",
            "timer_seconds=0",
            "schema_version=1\n[island]\nscale=nan",
            "schema_version=1\n[appearance]\nfont_scale=inf",
            "timer_seconds=360000",
            "schema_version=2",
            "schema_version=1\n[time.clock]\nunknown=true",
            "schema_version=1\n[time.alarm]\nadvance_minutes=1441",
        ] {
            fs::write(&path, text).unwrap();
            assert!(load(&path).is_err());
            assert!(initialize(&path, true).is_err());
            assert!(update(&path, "privacy", Some("standard")).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
    }
}

#[test]
fn template_and_reset() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    assert!(initialize(&path, false).unwrap());
    assert_eq!(load(&path).unwrap(), Preferences::default());
    let doc = TEMPLATE.parse::<toml::Table>().unwrap();
    for field in isola_core::config::registry()
        .iter()
        .filter(|f| f.cli && !matches!(f.id, SettingId::TimeTabs | SettingId::CalendarBirthday))
    {
        let mut parts = field.key.split('.');
        let mut v = &doc[parts.next().unwrap()];
        for key in parts {
            v = &v[key];
        }
        assert_eq!(
            v,
            &toml::Value::try_from(field.value(&Preferences::default())).unwrap()
        );
    }
    update(&path, "font.scale", Some("1.1")).unwrap();
    update(&path, "time.tabs", Some("alarm,clock")).unwrap();
    assert!(update(&path, "island.order", Some("time.clock")).is_err());
    assert!(update(&path, "time.order", Some("clock,clock")).is_err());
    assert!(update(&path, "timer.presets", Some("0")).is_err());
    assert!(update(&path, "cal.copy", Some("%H")).is_err());
    assert!(!initialize(&path, false).unwrap());
    assert_eq!(load(&path).unwrap().appearance.font_scale, 1.1);
    assert!(initialize(&path, true).unwrap());
    assert_eq!(fs::read_to_string(&path).unwrap(), TEMPLATE);
    assert!(
        dir.path()
            .read_dir()
            .unwrap()
            .flatten()
            .any(|e| e.path().extension().is_some_and(|v| v == "bak"))
    );
}

/// 使用稳定标识写入，旧模板只追加缺失表，不重排既有组件。
#[test]
fn weather_preferences_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let template = TEMPLATE
        .split("[weather]")
        .next()
        .unwrap()
        .replace("\"weather\", ", "");
    fs::write(&path, template).unwrap();
    let key = isola_core::config::resolve("wea.loc").unwrap();
    assert_eq!(key.key, "weather.location");
    commit(&path, key.id, Source::Cli, Some("杭州")).unwrap();
    let prefs = load(&path).unwrap();
    assert_eq!(prefs.weather.location, "杭州");
    assert!(!key.display(&prefs, true).contains("杭州"));
    assert_eq!(prefs.island.order, ["time", "calendar"]);
    assert!(
        commit(
            &path,
            SettingId::WeatherMonthlyLimit,
            Source::Cli,
            Some("0")
        )
        .is_err()
    );
    commit(&path, key.id, Source::Cli, None).unwrap();
    assert!(load(&path).unwrap().weather.location.is_empty());
}

#[test]
fn notification_config_roundtrip() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("config.toml");
    initialize(&path, false).unwrap();
    let set = |key: &str, value: &str| {
        commit(
            &path,
            isola_core::config::resolve(key).unwrap().id,
            Source::Cli,
            Some(value),
        )
    };
    for (key, value) in [
        ("notification.motion", "false"),
        ("animation.intensity", "75"),
        ("time.alarm.require_ack", "true"),
        ("weather.alert.motion", "pulse"),
        ("weather.air_quality.enabled", "true"),
    ] {
        set(key, value).unwrap();
    }
    let p = load(&path).unwrap();
    assert!(!p.notification.motion && p.time.alarm.require_ack && p.weather.air_quality.enabled);
    assert_eq!(p.animation.intensity, 75);
    assert_eq!(p.weather.alert.motion, isola_core::reminder::Effect::Pulse);
    assert!(set("time.alarm.takeover_seconds", "0").is_err());
    assert!(set("weather.alert.motion", "bogus").is_err());
    assert_eq!(load(&path).unwrap(), p);
}
