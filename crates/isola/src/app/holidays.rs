//! 年度数据只从用户目录读取。按文件保留最近一次有效版本，删除文件则撤销该年。
use isola_core::calendar::Holidays;
use std::{collections::BTreeMap, fs, path::Path};

/// 保存原文用于比较，文件不写回磁盘。
#[derive(Default)]
pub struct AnnualFiles(BTreeMap<i16, String>, std::collections::BTreeSet<i16>);

impl AnnualFiles {
    /// 先撤下已删除的年度，再单独验证变动文件。格式错误不影响其他年份。
    pub fn refresh(&mut self, dir: &Path) -> Option<Holidays> {
        let entries = match fs::read_dir(dir) {
            Ok(files) => files,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return if self.0.is_empty() && self.1.is_empty() {
                    None
                } else {
                    self.0.clear();
                    self.1.clear();
                    Some(Holidays::default())
                };
            }
            Err(_) => {
                tracing::warn!(target:"calendar","Holiday directory unavailable");
                return None;
            }
        };
        let mut paths = BTreeMap::new();
        for entry in entries {
            let path = entry.ok()?.path();
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                && stem.len() == 4
                && path.extension().is_some_and(|ext| ext == "json")
                && let Ok(year) = stem.parse::<i16>()
            {
                paths.insert(year, path);
            }
        }
        let old = self.0.len();
        self.0.retain(|year, _| paths.contains_key(year));
        let mut changed = self.0.len() != old;
        let mut data = Holidays::default();
        for (&year, text) in &self.0 {
            data.install(year, text).ok()?;
        }
        for (year, path) in paths {
            let Ok(text) = fs::read_to_string(path) else {
                data.invalid.insert(year);
                tracing::warn!(target:"calendar",year,"Holiday file unavailable");
                continue;
            };
            if self.0.get(&year) == Some(&text) {
                continue;
            }
            match data.install(year, &text) {
                Ok(true) => {
                    self.0.insert(year, text);
                    changed = true;
                    tracing::info!(target:"calendar",year,"Holiday schedule updated");
                }
                Ok(false) => {
                    data.invalid.insert(year);
                    tracing::warn!(target:"calendar",year,"Holiday revision must increase")
                }
                Err(code) => {
                    data.invalid.insert(year);
                    tracing::warn!(target:"calendar",year,error_code=code,"Holiday update rejected")
                }
            }
        }
        changed |= data.invalid != self.1;
        self.1.clone_from(&data.invalid);
        changed.then_some(data)
    }
}
#[test]
fn keeps_valid_year_until_removed() {
    use isola_core::calendar::DayKind;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("2030.json");
    let mut files = AnnualFiles::default();
    let text = r#"{"schema_version":1,"year":2030,"revision":1,
    "source":{"title":"例","document":"例","published_at":"2029-11-10"},
    "holidays":[{"id":"test","name":"测试","start":"2030-01-01","end":"2030-01-02","workdays":["2030-01-05"]}]}"#;
    fs::write(&path, text).unwrap();
    let d = "2030-01-05".parse().unwrap();
    assert_eq!(files.refresh(dir.path()).unwrap().kind(d), DayKind::Makeup);
    fs::write(&path, "{}").unwrap();
    let retained = files.refresh(dir.path()).unwrap();
    assert_eq!(retained.kind(d), DayKind::Makeup);
    assert!(retained.invalid.contains(&2030));
    fs::write(
        &path,
        text.replace("01-05", "01-06")
            .replace("revision\":1", "revision\":2"),
    )
    .unwrap();
    assert_eq!(files.refresh(dir.path()).unwrap().kind(d), DayKind::Weekend);
    fs::remove_file(path).unwrap();
    assert_eq!(files.refresh(dir.path()).unwrap().kind(d), DayKind::Unknown);
}
