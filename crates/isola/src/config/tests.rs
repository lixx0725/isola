//! 所有文件测试在临时目录执行。
use super::*;
use isola_core::config::SettingId;

#[test]
fn template_covers_registry() {
    let doc = TEMPLATE.parse::<toml::Table>().unwrap();
    assert_eq!(decode(TEMPLATE).unwrap(), Preferences::default());
    for field in config::registry() {
        let mut item = &toml::Value::Table(doc.clone());
        for part in field.key.split('.') {
            item = &item[part];
        }
        assert_eq!(
            serde_json::to_value(item).unwrap(),
            field.value(&Preferences::default())
        );
    }
}
#[test]
fn malformed_file_remains_intact() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    for bad in [
        "",
        " \r\n",
        "[time",
        "[time]\nunknown=true",
        "[appearance.font]\nfamily=' '",
    ] {
        fs::write(&path, bad).unwrap();
        assert!(initialize(&path).is_err());
        assert!(commit(&path, Source::Settings, |_| vec![]).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), bad);
    }
}
#[test]
fn concurrent_edits_preserve_comments() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    initialize(&path).unwrap();
    std::thread::scope(|s| {
        for (id, value) in [
            (SettingId::TimeEnabled, false),
            (SettingId::Milliseconds, true),
        ] {
            let path = &path;
            s.spawn(move || {
                commit(path, Source::Settings, |_| {
                    vec![Edit {
                        id,
                        value: Some(value.into()),
                    }]
                })
                .unwrap()
            });
        }
    });
    let p = load(&path).unwrap();
    assert!(p.time.milliseconds && !p.time.enabled);
    assert!(fs::read_to_string(&path).unwrap().contains("# 本地字体"));
}
