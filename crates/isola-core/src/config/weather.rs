//! 天气设置仅保存可读地区名，认证信息由系统凭据管理器保管。
use crate::config::Editor;
use serde::{Deserialize, Serialize};
/// weather 的配置与缺省值。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Serialize, Deserialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "weather")]
pub struct WeatherSettings {
    /// 天气指数（预留）偏好。
    #[setting(group)]
    #[garde(dive)]
    pub indices: IndicesSettings,
    /// 空气质量偏好。
    #[setting(group)]
    #[garde(dive)]
    pub air_quality: AirSettings,
    /// 每日预报偏好。
    #[setting(group)]
    #[garde(dive)]
    pub daily: DailySettings,
    /// 逐小时预报偏好。
    #[setting(group)]
    #[garde(dive)]
    pub hourly: HourlySettings,
    /// 本机每日请求上限。
    #[setting(id=WeatherDailyLimit,title="本机每日请求上限",editor=Editor::Number(1,50000,"requests"),alias="")]
    #[garde(range(min = 1, max = 50000))]
    pub daily_limit: u32,
    /// 启用天气。
    #[setting(id=WeatherEnabled,title="启用天气",editor=Editor::Switch,alias="wea.enabled")]
    #[garde(skip)]
    pub enabled: bool,
    /// 地区名称或和风地区编号。
    #[setting(id=WeatherLocation,title="地区名称或和风地区编号",editor=Editor::Text,alias="wea.loc",sensitive)]
    #[garde(skip)]
    pub location: String,
    /// 常驻天气。
    #[setting(id=WeatherVisible,title="常驻天气",editor=Editor::Switch,alias="wea.visible")]
    #[garde(skip)]
    pub visible: bool,
    /// 悬停预览。
    #[setting(id=WeatherPreview,title="悬停预览",editor=Editor::Switch,alias="wea.preview")]
    #[garde(skip)]
    pub preview: bool,
    /// 本机每月请求上限。
    #[setting(id=WeatherMonthlyLimit,title="本机每月请求上限",editor=Editor::Number(1,50000,"requests"),alias="wea.limit")]
    #[garde(range(min = 1, max = 50000))]
    pub monthly_limit: u32,
    /// 实况刷新间隔，分钟。
    #[setting(id=WeatherCurrentMinutes,title="实况刷新间隔，分钟",editor=Editor::Number(10,180,"minutes"),alias="")]
    #[garde(range(min = 10, max = 180))]
    pub current_minutes: u32,
    /// 逐小时预报刷新间隔，分钟。
    #[setting(id=WeatherHourlyMinutes,title="逐小时预报刷新间隔，分钟",editor=Editor::Number(30,360,"minutes"),alias="")]
    #[garde(range(min = 30, max = 360))]
    pub hourly_minutes: u32,
    /// 每日预报刷新间隔，分钟。
    #[setting(id=WeatherDailyMinutes,title="每日预报刷新间隔，分钟",editor=Editor::Number(60,720,"minutes"),alias="")]
    #[garde(range(min = 60, max = 720))]
    pub daily_minutes: u32,
    /// 预警查询策略。
    #[setting(group)]
    #[garde(dive)]
    pub alert: AlertSettings,
    /// 分钟降水查询策略。
    #[setting(group)]
    #[garde(dive)]
    pub precipitation: RainSettings,
}
impl Default for WeatherSettings {
    fn default() -> Self {
        Self {
            indices: Default::default(),
            air_quality: Default::default(),
            daily: Default::default(),
            hourly: Default::default(),
            daily_limit: 1000,
            enabled: false,
            location: String::new(),
            visible: true,
            preview: true,
            monthly_limit: 30000,
            current_minutes: 15,
            hourly_minutes: 30,
            daily_minutes: 180,
            alert: Default::default(),
            precipitation: Default::default(),
        }
    }
}
/// weather.alert 的配置与缺省值。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Serialize, Deserialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "weather.alert")]
pub struct AlertSettings {
    /// 预警提醒动画。
    #[setting(id=AlertEffect,title="预警提醒动画",editor=Editor::Choice(&["off","wiggle","ring","shake","pop","pulse"]))]
    #[garde(skip)]
    pub motion: crate::reminder::Effect,
    /// 主动提示预警。
    #[setting(id=WeatherAlertNotify,title="主动提示预警",editor=Editor::Switch,alias="")]
    #[garde(skip)]
    pub notify: bool,
    /// 气象预警。
    #[setting(id=WeatherAlertEnabled,title="气象预警",editor=Editor::Switch,alias="wea.alert")]
    #[garde(skip)]
    pub enabled: bool,
    /// 预警刷新间隔，分钟。
    #[setting(id=WeatherAlertIntervalMinutes,title="预警刷新间隔，分钟",editor=Editor::Number(5,60,"minutes"),alias="")]
    #[garde(range(min = 5, max = 60))]
    pub interval_minutes: u32,
}
impl Default for AlertSettings {
    fn default() -> Self {
        Self {
            motion: crate::reminder::Effect::Shake,
            notify: true,
            enabled: true,
            interval_minutes: 5,
        }
    }
}
/// weather.precipitation 的配置与缺省值。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Serialize, Deserialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "weather.precipitation")]
pub struct RainSettings {
    /// 降水提醒动画。
    #[setting(id=RainEffect,title="降水提醒动画",editor=Editor::Choice(&["off","wiggle","ring","shake","pop","pulse"]))]
    #[garde(skip)]
    pub motion: crate::reminder::Effect,
    /// 降水提前提醒分钟数。
    #[setting(id=WeatherRainAdvanceMinutes,title="降水提前提醒分钟数",editor=Editor::Number(1,60,"minutes"),alias="")]
    #[garde(range(min = 1, max = 60))]
    pub advance_minutes: u32,
    /// 主动提示降水。
    #[setting(id=WeatherRainNotify,title="主动提示降水",editor=Editor::Switch,alias="")]
    #[garde(skip)]
    pub notify: bool,
    /// 分钟降水。
    #[setting(id=WeatherPrecipitationEnabled,title="分钟降水",editor=Editor::Switch,alias="wea.rain")]
    #[garde(skip)]
    pub enabled: bool,
    /// 降水刷新间隔，分钟。
    #[setting(id=WeatherPrecipitationIntervalMinutes,title="降水刷新间隔，分钟",editor=Editor::Number(5,60,"minutes"),alias="")]
    #[garde(range(min = 5, max = 60))]
    pub interval_minutes: u32,
}
impl Default for RainSettings {
    fn default() -> Self {
        Self {
            motion: crate::reminder::Effect::Wiggle,
            advance_minutes: 30,
            notify: true,
            enabled: true,
            interval_minutes: 5,
        }
    }
}

/// 逐小时预报设置。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Serialize, Deserialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "weather.hourly")]
pub struct HourlySettings {
    /// 逐小时预报。
    #[setting(id=WeatherHourlyEnabled,title="逐小时预报",editor=Editor::Switch,alias="")]
    #[garde(skip)]
    pub enabled: bool,
}
impl Default for HourlySettings {
    fn default() -> Self {
        Self { enabled: true }
    }
}
/// 每日预报设置。
#[derive(
    isola_macros::Settings, garde::Validate, Clone, Debug, Serialize, Deserialize, PartialEq,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "weather.daily")]
pub struct DailySettings {
    /// 每日预报。
    #[setting(id=WeatherDailyEnabled,title="每日预报",editor=Editor::Switch,alias="")]
    #[garde(skip)]
    pub enabled: bool,
}
impl Default for DailySettings {
    fn default() -> Self {
        Self { enabled: true }
    }
}
/// 空气质量设置。
#[derive(
    isola_macros::Settings,
    garde::Validate,
    Clone,
    Debug,
    Serialize,
    Deserialize,
    PartialEq,
    Default,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "weather.air_quality")]
pub struct AirSettings {
    /// 空气质量。
    #[setting(id=WeatherAirEnabled,title="空气质量",editor=Editor::Switch,alias="")]
    #[garde(skip)]
    pub enabled: bool,
}

/// 天气指数（预留）设置。
#[derive(
    isola_macros::Settings,
    garde::Validate,
    Clone,
    Debug,
    Serialize,
    Deserialize,
    PartialEq,
    Default,
)]
#[serde(default, deny_unknown_fields)]
#[settings(path = "weather.indices")]
pub struct IndicesSettings {
    /// 天气指数（预留）。
    #[setting(id=WeatherIndicesEnabled,title="天气指数（预留）",editor=Editor::Switch,alias="")]
    #[garde(skip)]
    pub enabled: bool,
}
