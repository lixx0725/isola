//! 设置元数据和访问边界。CLI 别名仅在入口解析，持久化只使用规范路径。
use crate::Preferences;
use garde::Validate;
use serde_json::Value;
use std::sync::LazyLock;

/// 程序内部的稳定标识，不按枚举顺序序列化。
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum SettingId {
    /// 操作失败动画。
    FailureEffect,
    /// 闹钟预告动画。
    AdvanceEffect,
    /// 降水提醒动画。
    RainEffect,
    /// 预警提醒动画。
    AlertEffect,
    /// 生日提醒动画。
    CalendarEffect,
    /// 倒计时完成动画。
    TimerEffect,
    /// 闹钟到点动画。
    AlarmEffect,
    /// 标记秒数。
    AlarmMarkerSeconds,
    /// 接管秒数。
    AlarmTakeoverSeconds,
    /// 闹钟必须手动确认。
    AlarmRequireAck,
    /// 强调幅度百分比。
    MotionIntensity,
    /// 同级动效冷却毫秒。
    NoticeCooldownMs,
    /// 横幅停留毫秒。
    NoticeDurationMs,
    /// 手动免打扰。
    NoticeQuiet,
    /// 允许强调动效。
    NoticeMotion,
    /// 允许主动通知。
    NoticeEnabled,
    /// 本机每日请求上限。
    WeatherDailyLimit,
    /// 主动提示预警。
    WeatherAlertNotify,
    /// 主动提示降水。
    WeatherRainNotify,
    /// 降水提前提醒分钟数。
    WeatherRainAdvanceMinutes,
    /// 逐小时预报。
    WeatherHourlyEnabled,
    /// 每日预报。
    WeatherDailyEnabled,
    /// 空气质量。
    WeatherAirEnabled,
    /// 天气指数（预留）。
    WeatherIndicesEnabled,

    /// 启用天气。
    WeatherEnabled,
    /// 地区名称或和风地区编号。
    WeatherLocation,
    /// 常驻天气。
    WeatherVisible,
    /// 悬停预览。
    WeatherPreview,
    /// 本机每月请求上限。
    WeatherMonthlyLimit,
    /// 实况刷新间隔，分钟。
    WeatherCurrentMinutes,
    /// 逐小时预报刷新间隔，分钟。
    WeatherHourlyMinutes,
    /// 每日预报刷新间隔，分钟。
    WeatherDailyMinutes,
    /// 气象预警。
    WeatherAlertEnabled,
    /// 预警刷新间隔，分钟。
    WeatherAlertIntervalMinutes,
    /// 分钟降水。
    WeatherPrecipitationEnabled,
    /// 降水刷新间隔，分钟。
    WeatherPrecipitationIntervalMinutes,

    /// 隐私模式。
    Privacy,
    /// 动态效果。
    Motion,
    /// 本机字体。
    AppearanceFontFamily,
    /// 常规字重。
    AppearanceFontWeight,
    /// 文字缩放。
    AppearanceFontScale,
    /// 窗口阴影。
    AppearanceShadow,
    /// 距工作区顶部百分比。
    IslandTopPercent,
    /// 整体缩放。
    IslandScale,
    /// 主岛能力顺序。
    IslandOrder,
    /// 悬停预览。
    InteractionHoverEnabled,
    /// 悬停展开延迟，毫秒。
    InteractionHoverDelayMs,
    /// 移出收起延迟，毫秒。
    InteractionHoverLeaveMs,
    /// 跨组件切换延迟，毫秒。
    InteractionHoverSwitchMs,
    /// 双击切换聚焦。
    InteractionDoubleClickFocus,
    /// 动画速度倍率。
    AnimationSpeed,
    /// 启用时间。
    TimeEnabled,
    /// 时间组件上岛顺序。
    TimeOrder,
    /// 可选的面板页签顺序。
    TimeTabs,
    /// 常驻时钟。
    ClockVisible,
    /// 显示毫秒。
    ClockMilliseconds,
    /// 启用倒计时。
    TimerEnabled,
    /// 允许悬停预览。
    TimerPreview,
    /// 快捷时长，秒。
    TimerPresets,
    /// 完成停留毫秒数。
    TimerCompletionHoldMs,
    /// 兼容旧文件的上次倒计时。
    TimerLastSeconds,
    /// 启用闹钟。
    AlarmEnabled,
    /// 允许悬停预览。
    AlarmPreview,
    /// 提前显示分钟数。
    AlarmAdvanceMinutes,
    /// 稍后提醒分钟数。
    AlarmSnoozeMinutes,
    /// 启用秒表。
    WatchEnabled,
    /// 允许悬停预览。
    WatchPreview,
    /// 启用日历。
    CalendarEnabled,
    /// 显示日期。
    CalendarVisible,
    /// 允许悬停预览。
    CalendarPreview,
    /// 可选公历生日。
    CalendarBirthday,
    /// 生日当天提醒。
    CalendarBirthdayReminder,
    /// 生日倒计时天数。
    CalendarBirthdayCountdownDays,
    /// 假期倒计时天数。
    CalendarHolidayCountdownDays,
    /// 复制公历格式。
    CalendarCopyFormat,
}
/// 编辑器只描述输入类型和约束，渲染由各端自行决定。
#[derive(Clone, Copy)]
pub enum Editor {
    /// 布尔开关。
    Switch,
    /// 字体名或日期格式。
    Text,
    /// 比率范围。
    Float(f32, f32),
    /// 按顺序排列的稳定标识。
    Order,
    /// 快捷时长列表。
    Presets,
    /// 正整数范围及单位，允许下限为零。
    Number(u32, u32, &'static str),
    /// 固定选项。
    Choice(&'static [&'static str]),
    /// 可清除的公历日期。
    Date,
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
    /// 不是规范日期。
    InvalidDate,
    /// 尚未到达的出生日期。
    FutureDate,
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
    /// 仅供命令行使用，空串表示无别名。
    pub alias: &'static str,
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
        .find(|s| s.cli && !key.is_empty() && (key == s.key || key == s.alias))
}
impl Setting {
    /// 读取指定字段，用于配置持久化与展示。
    pub fn value(&self, p: &Preferences) -> Value {
        (self.read)(p)
    }
    /// 列表始终脱敏，只有显式单项查询能看到完整值。
    pub fn display(&self, p: &Preferences, list: bool) -> String {
        let value = self.value(p);
        if value.is_null() {
            return "unset".into();
        }
        if list && self.sensitive {
            return "****".into();
        }
        match value {
            Value::String(s) => s,
            Value::Number(n) if matches!(self.editor, Editor::Float(..)) => {
                (n.as_f64().unwrap_or_default() as f32).to_string()
            }
            v => v.to_string(),
        }
    }
    /// 校验描述与帮助共用编辑器元数据。
    pub fn format(&self) -> String {
        match self.editor {
            Editor::Text => "text".into(),
            Editor::Float(a, b) => format!("{a}..={b}"),
            Editor::Order => "comma-separated IDs".into(),
            Editor::Presets => "1..4 durations in seconds".into(),
            Editor::Switch => "true | false".into(),
            Editor::Date => "YYYY-MM-DD".into(),
            Editor::Choice(v) => v.join(" | "),
            Editor::Number(min, max, unit) => format!("{min}..={max} {unit}"),
        }
    }
    /// 单项解析不放宽文件格式，最终仍校验完整配置。
    fn parse(&self, input: &str) -> Result<Value, Code> {
        Ok(match self.editor {
            Editor::Text => Value::from(input),
            Editor::Float(_, _) => {
                Value::from(input.parse::<f32>().map_err(|_| Code::InvalidValue)?)
            }
            Editor::Order => Value::from(input.split(',').map(str::trim).collect::<Vec<_>>()),
            Editor::Presets => Value::from(
                input
                    .split(',')
                    .map(|s| s.trim().parse::<u32>())
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| Code::InvalidValue)?,
            ),
            Editor::Switch => Value::Bool(input.parse().map_err(|_| Code::InvalidValue)?),
            Editor::Number(min, max, _) => {
                let n = input.parse::<i64>().map_err(|_| Code::InvalidValue)?;
                if !(i64::from(min)..=i64::from(max)).contains(&n) {
                    return Err(Code::Range);
                }
                Value::from(n)
            }
            Editor::Date => {
                crate::calendar::Birthday::parse_at(input, jiff::ZonedDateTime::now().date())?;
                Value::from(input)
            }
            Editor::Choice(choices) => {
                if !choices.contains(&input) {
                    return Err(Code::InvalidValue);
                }
                Value::from(input)
            }
        })
    }
    /// 权限及完整校验全部通过后返回候选快照，不改动调用方。
    pub fn candidate(
        &self,
        mut prefs: Preferences,
        source: Source,
        input: Option<&str>,
    ) -> Result<Preferences, Issue> {
        let issue = |code| Issue { id: self.id, code };
        let allowed = match source {
            Source::Cli => self.cli,
            Source::Settings => self.ui,
            Source::Quick => self.quick,
            Source::Internal => self.internal,
        };
        if !allowed {
            return Err(issue(Code::Denied));
        }
        let value = input.map(|s| self.parse(s)).transpose().map_err(issue)?;
        (self.assign)(&mut prefs, value).map_err(issue)?;
        check(&prefs).map_err(|errors| errors[0])?;
        Ok(prefs)
    }
}
/// 收集嵌套结构中全部范围错误，保留字段路径对应的稳定 ID。
pub fn check(p: &Preferences) -> Result<(), Vec<Issue>> {
    let mut errors = Vec::new();
    if let Err(report) = p.validate() {
        errors.extend(report.iter().map(|(path, _)| {
            let key = path.to_string();
            let field = registry()
                .iter()
                .find(|s| s.key == key)
                .expect("registered validation path");
            Issue {
                id: field.id,
                code: Code::Range,
            }
        }));
    }
    use SettingId::*;
    let mut validate = |id, ok: bool| {
        if !ok {
            errors.push(Issue {
                id,
                code: Code::InvalidValue,
            })
        }
    };
    for (id, v) in [
        (IslandScale, p.island.scale),
        (AppearanceFontScale, p.appearance.font_scale),
        (AnimationSpeed, p.animation.speed),
    ] {
        validate(id, v.is_finite());
    }
    // 尚未接入的来源不能误报为可用。

    validate(WeatherIndicesEnabled, !p.weather.indices.enabled);
    let location = &p.weather.location;
    validate(
        WeatherLocation,
        location.trim() == location
            && location.chars().count() <= 64
            && !location.chars().any(char::is_control),
    );
    let font = &p.appearance.font_family;
    validate(
        AppearanceFontFamily,
        !font.trim().is_empty() && font.len() <= 128 && !font.chars().any(char::is_control),
    );
    let fmt = &p.calendar.copy_format;
    validate(
        CalendarCopyFormat,
        !fmt.is_empty()
            && fmt.len() <= 64
            && !fmt.chars().any(char::is_control)
            && jiff::fmt::strtime::format(fmt, jiff::civil::date(2026, 1, 1))
                .is_ok_and(|s| s.len() <= 128 && !s.chars().any(char::is_control)),
    );
    let presets = &p.time.timer.presets;
    validate(
        TimerPresets,
        (1..=4).contains(&presets.len())
            && unique(presets)
            && presets
                .iter()
                .all(|n| (1..=crate::countdown::MAX).contains(n)),
    );
    let defaults = Preferences::default();
    for (id, list, valid) in [
        (IslandOrder, &p.island.order, &defaults.island.order),
        (TimeOrder, &p.time.order, &defaults.time.order),
        (TimeTabs, &p.time.tabs, &defaults.time.tabs),
    ] {
        validate(id, unique(list) && list.iter().all(|s| valid.contains(s)));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
/// 短列表无需额外分配哈希表。
fn unique<T: PartialEq>(list: &[T]) -> bool {
    list.iter().enumerate().all(|(i, x)| !list[..i].contains(x))
}
/// 变更集只保存标识，不复制敏感值。
pub struct ChangeSet(Vec<SettingId>);
impl ChangeSet {
    /// 对比两份已校验的快照。
    pub fn between(a: &Preferences, b: &Preferences) -> Self {
        Self(
            registry()
                .iter()
                .filter(|s| (s.changed)(a, b))
                .map(|s| s.id)
                .collect(),
        )
    }
    /// 指定字段是否发生变化。
    pub fn contains(&self, id: SettingId) -> bool {
        self.0.contains(&id)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unique_keys_and_ids() {
        let mut keys = std::collections::HashSet::new();
        let mut ids = std::collections::HashSet::new();
        for s in registry() {
            assert!(ids.insert(s.id) && keys.insert(s.key));
            assert!(s.alias.is_empty() || keys.insert(s.alias));
            assert!(
                s.candidate(
                    Preferences::default(),
                    if s.internal {
                        Source::Internal
                    } else {
                        Source::Settings
                    },
                    None
                )
                .is_ok()
            );
        }
        assert!(resolve("time.timer.last_seconds").is_none());
        assert!(
            resolve("cal.birth")
                .unwrap()
                .candidate(Preferences::default(), Source::Quick, None)
                .is_err()
        );
    }
    #[test]
    fn metadata_agrees_with_field_rules() {
        for field in registry() {
            let Editor::Number(min, max, _) = field.editor else {
                continue;
            };
            for n in [
                i64::from(min) - 1,
                min.into(),
                max.into(),
                i64::from(max) + 1,
            ] {
                let mut p = Preferences::default();
                let accepted =
                    (field.assign)(&mut p, Some(Value::from(n))).is_ok() && check(&p).is_ok();
                assert_eq!(
                    accepted,
                    (i64::from(min)..=i64::from(max)).contains(&n),
                    "{}",
                    field.key
                );
            }
        }
    }
    #[test]
    fn collects_nested_errors_and_changes() {
        let p = Preferences::default();
        let mut q = p.clone();
        q.time.alarm.snooze_minutes = 0;
        q.time.timer.last_seconds = 0;
        let errors = check(&q).unwrap_err();
        assert_eq!(errors.len(), 2);
        let diff = ChangeSet::between(&p, &q);
        for e in errors {
            assert!(diff.contains(e.id));
        }
        assert!(!diff.contains(SettingId::CalendarBirthday));
    }
}

pub mod preferences;
pub mod weather;
