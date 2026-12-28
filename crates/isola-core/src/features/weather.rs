//! 天气视图快照与提醒规则，时间统一使用 UTC 秒，界面不持有供应商响应。
use serde::{Deserialize, Serialize};
/// 单个地区的最近有效数据。
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Forecast {
    /// 对应的地区配置，用于拒绝旧请求。
    pub location: String,
    /// 展示用地名。
    pub name: String,
    /// 实况温度。
    pub temperature: Option<i16>,
    /// 实况描述。
    pub condition: String,
    /// 体感温度。
    pub feels: Option<i16>,
    /// 相对湿度百分比。
    pub humidity: Option<u8>,
    /// 观测时间，单位秒。
    pub observed: i64,
    /// 本地逐小时简报。
    pub hours: Vec<String>,
    /// 未来每日简报。
    pub days: Vec<String>,
    /// 预警按严重程度降序。
    pub alerts: Vec<Warning>,
    /// 降水开始和类型。
    pub rain: Option<(i64, String)>,
    /// 各数据集的来源声明。
    pub credits: [Vec<String>; 5],
    /// 最近一次更新未完全成功。
    pub stale: bool,
}
/// 官方预警。变更链复用首次事件的身份。
#[derive(Clone, Serialize, Deserialize)]
pub struct Warning {
    /// 供应商本次发布编号。
    pub id: String,
    /// 原始预警编号。
    pub origin: String,
    /// 短标题。
    pub title: String,
    /// 发布机构和详情。
    pub detail: String,
    /// 严重程度，仅用于排序与升级提示。
    pub rank: u8,
    /// 三角图标的 RGB 颜色。
    pub color: u32,
    /// 预警失效时间，缺失时按客户端缓存上限计算。
    pub expires: i64,
}
impl Forecast {
    /// 未过期的最高等级预警。
    pub fn primary(&self, now: i64) -> Option<&Warning> {
        self.alerts.iter().find(|a| a.expires > now)
    }
    /// 最多提前半小时提示一次，预警优先。
    pub fn summary(&self, now: i64) -> String {
        if let Some(w) = self.primary(now) {
            return w.title.clone();
        }
        if let Some((at, kind)) = &self.rain
            && (1..=1800).contains(&(at - now))
        {
            return format!("约 {} 分钟后有{kind}", (at - now + 59) / 60);
        }
        if self.temperature.is_none() {
            return "天气暂不可用".into();
        }
        match self.feels {
            Some(n) => format!("{}　体感 {n}°", self.condition),
            None => self.condition.clone(),
        }
    }
}
