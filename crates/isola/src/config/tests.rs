//! 所有文件测试在临时目录执行。
use super::*;
use isola_components::time::Time;

#[test]
fn template_covers_registry() {
    let doc = TEMPLATE.parse::<toml::Table>().unwrap();
    assert_eq!(decode(TEMPLATE).unwrap(), Preferences::default());
    for field in settings::registry() {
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
        for (id, value) in [(Time::ENABLED, false), (Time::MILLISECONDS, true)] {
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

#[test]
fn reminder_settings_round_trip_and_reject_invalid_values() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    initialize(&path).unwrap();
    for (key, value, bad) in [
        ("focus_duration", "20s", "0s"),
        ("shake_duration", "450ms", "1ms"),
        ("shake_interval", "8s", "61s"),
        ("compact_duration", "2m", "2h"),
        ("snooze", "3m", "0s"),
    ] {
        let f = settings::resolve(&format!("time.alarm.{key}")).unwrap();
        let write = |s: &str| {
            commit(&path, Source::Settings, |_| {
                vec![Edit {
                    id: f.id,
                    value: Some(s.into()),
                }]
            })
        };
        write(value).unwrap();
        assert!(write(bad).is_err());
        assert_eq!(f.value(&load(&path).unwrap()), value);
        commit(&path, Source::Settings, |_| {
            vec![Edit {
                id: f.id,
                value: None,
            }]
        })
        .unwrap();
        assert_eq!(load(&path).unwrap(), Preferences::default());
    }
}

#[test]
fn calendar_weather_and_diagnostics_roundtrip() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("config.toml");
    initialize(&path).unwrap();
    for (key, good, bad) in [
        ("calendar.week_start", "sunday", "friday"),
        ("weather.location", "陕西/西安", "陕西//西安"),
        ("log.level", "debug", "silent"),
        ("log.retention", "15", "0"),
    ] {
        let field = settings::resolve(key).unwrap();
        let save = |value: &str| {
            commit(&path, Source::Settings, |_| {
                vec![Edit {
                    id: field.id,
                    value: Some(value.into()),
                }]
            })
        };
        save(good).unwrap();
        assert!(save(bad).is_err());
        assert_eq!(field.value(&load(&path).unwrap()), good);
    }
}
