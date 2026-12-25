//! 读取和原子替换用户偏好。拒绝覆盖无法理解的配置。
use isola_core::Preferences;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

/// 仅文件不存在时使用缺省值。损坏或未来版本的配置保留原样。
pub fn load(path: &Path) -> io::Result<Preferences> {
    match fs::read_to_string(path) {
        Ok(text) => toml::from_str::<Preferences>(&text)
            .ok()
            .filter(|p| (1..=isola_core::countdown::MAX).contains(&p.timer_seconds))
            .ok_or(())
            .map_err(|_| io::ErrorKind::InvalidData.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Preferences::default()),
        Err(e) => Err(e),
    }
}

/// 在同一目录写入临时文件，完成同步后才替换原文件。
pub fn save(path: &Path, prefs: Preferences) -> io::Result<()> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(
        toml::to_string(&prefs)
            .map_err(io::Error::other)?
            .as_bytes(),
    )?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_replacement() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        assert!(!load(&path).unwrap().milliseconds);
        fs::write(&path, "milliseconds = true").unwrap();
        assert_eq!(load(&path).unwrap().timer_seconds, 300);
        for milliseconds in [true, false] {
            let prefs = Preferences {
                milliseconds,
                timer_seconds: 127,
            };
            save(&path, prefs).unwrap();
            assert_eq!(load(&path).unwrap(), prefs);
        }
    }

    #[test]
    fn invalid_or_future_settings_are_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        for text in [
            "[invalid",
            "unknown = true",
            "timer_seconds = 0",
            "timer_seconds = 360000",
        ] {
            fs::write(&path, text).unwrap();
            assert!(load(&path).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
    }
}
