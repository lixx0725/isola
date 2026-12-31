//! 根配置与字段访问器的唯一装配点。
pub mod diagnostics;
mod preferences;
use garde::Validate;
use isola_core::settings::Code;
pub use isola_core::settings::{Edit, Editor, Issue, Source};
use isola_runtime::config::{Notification, Shake};
use isola_ui::config::{Font, Motion, Preview};
pub use preferences::Preferences;
use std::sync::LazyLock;
/// 宿主对强类型根配置的访问器。
pub type Setting = isola_core::settings::Setting<Preferences>;
/// 由根配置显式组合，首次查询时建立一次。
static REGISTRY: LazyLock<Vec<Setting>> = LazyLock::new(|| {
    let mut out = Vec::new();
    Preferences::collect_settings(&mut out, |p| p, |p| p);
    // 设计约定：小型静态清单只在初始化检查冲突，查询不维护第二份索引。
    let mut seen = std::collections::HashSet::new();
    for entry in &out {
        for key in std::iter::once(entry.key).chain(entry.aliases.iter().copied()) {
            assert!(seen.insert(key), "Duplicate setting key: {key}");
        }
    }
    out.sort_by_key(|s| s.key);
    out
});
/// 公开元数据，含内部配置，展示前必须检查入口权限。
pub fn registry() -> &'static [Setting] {
    &REGISTRY
}
/// 命令行不暴露内部项，拒绝前缀猜测。
pub fn resolve(key: &str) -> Option<&'static Setting> {
    registry()
        .iter()
        .find(|s| s.cli && !key.is_empty() && (key == s.key || s.aliases.contains(&key)))
}
/// TOML 和交互式编辑共用业务校验。
pub fn check(p: &Preferences) -> Result<(), Vec<Issue>> {
    let mut errors = p.time.issues();
    let q = &p.weather.location;
    if q.trim() != q
        || q.chars().count() > 64
        || q.chars().any(char::is_control)
        || (!q.is_empty() && q.split('/').any(|s| s.trim().is_empty()))
    {
        errors.push(Issue {
            id: isola_components::weather::WeatherSettings::LOCATION,
            code: Code::InvalidValue,
        });
    }
    if !matches!(p.log.retention.parse::<u8>(), Ok(1..=90)) {
        errors.push(Issue {
            id: diagnostics::Log::RETENTION,
            code: Code::Range,
        });
    }
    if p.system.time.zone().is_err() {
        errors.push(Issue {
            id: isola_core::services::config::ClockConfig::TIMEZONE,
            code: Code::InvalidValue,
        });
    }
    if let Err(report) = p.validate() {
        for (path, _) in report.iter() {
            let key = path.to_string();
            let field = registry()
                .iter()
                .find(|f| f.key == key)
                .expect("registered validation path");
            errors.push(Issue {
                id: field.id,
                code: Code::Range,
            });
        }
    }
    if let Shake::On(n) = p.notification.shake
        && !Shake::strength().accepts(n)
    {
        errors.push(Issue {
            id: Notification::SHAKE,
            code: Code::Range,
        });
    }
    let name = &p.appearance.font.family;
    if name.trim().is_empty() || name.chars().any(char::is_control) {
        errors.push(Issue {
            id: Font::FAMILY,
            code: Code::InvalidValue,
        });
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
/// 先合并再校验，出错时原快照不受影响。
pub fn candidate(
    base: &Preferences,
    source: Source,
    edits: &[Edit],
) -> Result<Preferences, Vec<Issue>> {
    let mut next = base.clone();
    let mut errors = Vec::new();
    for edit in edits {
        let Some(field) = registry().iter().find(|field| field.id == edit.id) else {
            errors.push(Issue {
                id: edit.id,
                code: Code::Denied,
            });
            continue;
        };
        let allowed = match source {
            Source::Cli => field.cli,
            Source::Settings => field.ui,
            Source::Quick => field.quick,
            Source::Internal => field.internal,
        };
        let result = if allowed {
            (field.assign)(&mut next, edit.value.clone())
        } else {
            Err(Code::Denied)
        };
        if let Err(code) = result {
            errors.push(Issue { id: edit.id, code });
        }
    }
    if let Err(issues) = check(&next) {
        errors.extend(issues);
    }
    if errors.is_empty() {
        Ok(next)
    } else {
        Err(errors)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use isola_components::time::Time;
    #[test]
    fn registration_is_unique() {
        let mut keys = std::collections::HashSet::new();
        let mut ids = std::collections::HashSet::new();
        for f in registry() {
            assert!(keys.insert(f.key) && ids.insert(f.id));
            for alias in f.aliases {
                assert!(keys.insert(alias));
            }
        }
        assert_eq!(resolve("time.ms").unwrap().id, Time::MILLISECONDS);
    }
    #[test]
    fn quick_cli_and_settings_agree() {
        let edit = Edit {
            id: Time::MILLISECONDS,
            value: Some(true.into()),
        };
        for src in [Source::Cli, Source::Quick, Source::Settings] {
            let next =
                candidate(&Preferences::default(), src, std::slice::from_ref(&edit)).unwrap();
            assert!(next.time.milliseconds);
        }
    }
    #[test]
    fn invalid_batch_is_atomic() {
        let p = Preferences::default();
        let bad = [
            Edit {
                id: Time::ENABLED,
                value: Some(false.into()),
            },
            Edit {
                id: Font::FAMILY,
                value: Some(" ".into()),
            },
            Edit {
                id: Time::MILLISECONDS,
                value: Some(42.into()),
            },
        ];
        assert_eq!(candidate(&p, Source::Settings, &bad).unwrap_err().len(), 2);
        assert!(p.time.enabled);
        assert_eq!(
            candidate(&p, Source::Quick, &bad[..1]).unwrap_err()[0].code,
            Code::Denied
        );
    }
    #[test]
    fn font_bound_has_stable_id() {
        let mut p = Preferences::default();
        p.appearance.font.family = "字".repeat(97);
        assert_eq!(check(&p).unwrap_err()[0].id, Font::FAMILY);
    }

    #[test]
    fn motion_policy_and_alias_share_the_registry() {
        use isola_runtime::notice::{Environment, Level, Motion};
        let mut p = Preferences::default();
        assert!(std::ptr::eq(
            resolve("time.ms").unwrap(),
            resolve("time.milliseconds").unwrap()
        ));
        assert_eq!(
            p.notice_policy(Level::Important)
                .motion(Environment::default()),
            Motion::Shake(2)
        );
        p.motion.mode = isola_ui::config::MotionMode::Off;
        assert_eq!(
            p.notice_policy(Level::Important)
                .motion(Environment::default()),
            Motion::None
        );
    }
}
