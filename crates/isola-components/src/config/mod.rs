//! 设置元数据和访问边界。CLI 别名仅在入口解析，持久化只使用规范路径。
use garde::Validate;
use serde_json::Value;
use std::sync::LazyLock;

/// 程序内部的稳定标识，不按枚举顺序序列化。
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct SettingId(pub(crate) &'static str);
mod behavior;
pub use behavior::{Delay, Motion, MotionMode, Notification, Preview, Shake};
mod preferences;
pub use preferences::{Appearance, Font, Preferences};
/// CLI 与窗口共用的输入类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editor {
    /// 布尔值。
    Toggle,
    /// UTF-8 文本。
    Text,
    /// 正时长，文本形式如 260ms。
    Duration,
    /// 枚举及可选的整数参数。
    Choice(&'static [Variant]),
}
/// 区分用户操作与程序状态写入。
#[derive(Clone, Copy)]
pub enum Source {
    /// 命令行。
    Cli,
    /// 设置页。
    Settings,
    /// 岛内开关。
    Quick,
    /// 计时等内部记忆。
    Internal,
}
/// 不包含输入原文的错误类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// 类型或选项不合法。
    InvalidValue,
    /// 数值越界。
    Range,
    /// 未开放此入口。
    Denied,
}
/// 通过 ID 定位错误，调用端可自行翻译。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Issue {
    /// 出错字段。
    pub id: SettingId,
    /// 校验失败的原因。
    pub code: Code,
}
/// 只读注册项。访问函数由 Settings 派生，避免反射和手写路径赋值。
pub struct Setting {
    /// 稳定标识。
    pub id: SettingId,
    /// TOML 规范键。
    pub key: &'static str,
    /// 仅供命令行使用，多个别名指向同一描述。
    pub aliases: &'static [&'static str],
    /// 从字段文档生成 CLI 与窗口共用的帮助。
    pub description: &'static str,
    /// 展示用标题。
    pub title: &'static str,
    /// 输入类型及范围。
    pub editor: Editor,
    /// 列表和日志隐藏值。
    pub sensitive: bool,
    /// 允许命令行读取与写入。
    pub cli: bool,
    /// 在设置页展示。
    pub ui: bool,
    /// 岛上有直接入口。
    pub quick: bool,
    /// 仅内部状态可写。
    pub internal: bool,
    /// 单字段序列化，空值保留为 null。
    pub(crate) read: fn(&Preferences) -> Value,
    /// 用具体 Rust 类型比较两个快照。
    pub(crate) changed: fn(&Preferences, &Preferences) -> bool,
    /// 赋给临时快照，None 表示重置为默认值。
    pub(crate) assign: fn(&mut Preferences, Option<Value>) -> Result<(), Code>,
}
/// 由根配置显式组合，首次查询时建立一次。
static REGISTRY: LazyLock<Vec<Setting>> = LazyLock::new(|| {
    let mut out = Vec::new();
    Preferences::collect_settings(&mut out);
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
impl SettingId {
    /// 程序内引用的 ID 都必须在注册表中存在。
    pub fn setting(self) -> &'static Setting {
        registry()
            .iter()
            .find(|s| s.id == self)
            .expect("registered setting")
    }
}
/// 命令行不暴露内部项，拒绝前缀猜测。
pub fn resolve(key: &str) -> Option<&'static Setting> {
    registry()
        .iter()
        .find(|s| s.cli && !key.is_empty() && (key == s.key || s.aliases.contains(&key)))
}
impl Setting {
    /// 单项读取，不序列化整个配置。
    pub fn value(&self, p: &Preferences) -> Value {
        (self.read)(p)
    }
    /// 判断当前设置的有效值是否变化。
    pub fn changed(&self, a: &Preferences, b: &Preferences) -> bool {
        (self.changed)(a, b)
    }
}
/// UI 草稿和 CLI 均使用强类型目标，None 表示恢复默认。
#[derive(Debug, Clone)]
pub struct Edit {
    /// 规范字段。
    pub id: SettingId,
    /// 候选值。
    pub value: Option<Value>,
}
/// TOML 和交互式编辑共用业务校验。
pub fn check(p: &Preferences) -> Result<(), Vec<Issue>> {
    let mut errors = Vec::new();
    if p.system.time.zone().is_err() {
        errors.push(Issue {
            id: preferences::ClockConfig::TIMEZONE,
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
        && !(1..=5).contains(&n)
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
        let field = edit.id.setting();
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
    use crate::time::Time;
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
}

/// 一个可选值。首版只支持无参或单个 usize 参数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Variant {
    /// 与 serde 的小写持久化名称一致。
    pub name: &'static str,
    /// 用户可读提示。
    pub label: &'static str,
    /// 需要额外提供整数。
    pub number: bool,
}
