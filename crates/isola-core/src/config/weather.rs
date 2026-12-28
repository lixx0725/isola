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
            enabled: false,
            location: String::new(),
            visible: true,
            preview: true,
            monthly_limit: 20000,
            current_minutes: 20,
            hourly_minutes: 60,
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
            enabled: true,
            interval_minutes: 15,
        }
    }
}
