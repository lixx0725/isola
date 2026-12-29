//! 天气视图快照与提醒规则，时间统一使用 UTC 秒，界面不持有供应商响应。
use serde::{Deserialize, Serialize};
/// 单个地区的最近有效数据。
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Forecast {
    /// 仅内存中使用，不能由缓存伪装成模拟会话。
    #[serde(skip)]
    pub simulated: bool,
    /// 有明确标准的空气质量读数。
    pub air: Option<String>,
    /// 过去一小时累计降水量（毫米）。
    pub amount: Option<f64>,
    /// 当前降水强度（毫米每小时）。
    pub intensity: Option<f64>,
    /// 实况报告中的降水类型。
    pub wet: bool,
    /// 当地观测是否在夜间。
    pub night: bool,
    /// 当前风力。
    pub wind: String,
    /// 最近一次分钟预报的发布时间。
    pub issued: i64,
    /// 预报过期后停止推送和展示趋势。
    pub rain_until: i64,
    /// 未来两小时，每五分钟一项。
    pub samples: Vec<Sample>,
    /// 各分组开始显示缓存标记的时刻。
    pub expiry: [i64; 6],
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
    pub hours: Vec<Hour>,
    /// 未来每日简报。
    pub days: Vec<Day>,
    /// 预警按严重程度降序。
    pub alerts: Vec<Warning>,

    /// 各数据集的来源声明。
    pub credits: [Vec<String>; 6],
    /// 最近一次更新未完全成功。
    pub stale: bool,
}
/// 官方预警。变更链复用首次事件的身份。
#[derive(Clone, Serialize, Deserialize)]
pub struct Warning {
    /// 发布时刻，原始数据未给出时不显示。
    #[serde(default)]
    pub issued: Option<i64>,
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
    /// 当前观测时间和本机获取时间各自参与过期判断。
    pub fn cached(&self, now: i64) -> bool {
        self.stale || self.expiry.iter().any(|&end| end > 0 && end <= now)
    }
    /// 删除所有已关闭来源的数据，防止配置切换后旧响应重新出现。
    pub fn restrict(&mut self, p: &crate::config::weather::WeatherSettings) {
        if !p.air_quality.enabled {
            self.air = None;
        }
        if !p.hourly.enabled {
            self.hours.clear()
        }
        if !p.daily.enabled {
            self.days.clear()
        }
        if !p.alert.enabled {
            self.alerts.clear()
        }
        if !p.precipitation.enabled {
            self.samples.clear();
            self.rain_until = 0
        }
    }
    /// 只保留仍有预测意义的时间片，小时累计量不能用于判定此刻是否下雨。
    pub fn remaining(&self, now: i64) -> &[Sample] {
        if now >= self.rain_until || self.issued > now + 300 {
            return &[];
        }
        &self.samples[self.samples.partition_point(|s| s.at <= now - 300)..]
    }
    /// 实况过旧时不据此断言降水仍在持续。
    fn raining(&self, now: i64) -> bool {
        self.wet && (0..1800).contains(&(now - self.observed))
    }
    /// 连续两个时间片均有降水才预告，已开始的过程不补发。
    pub fn upcoming(&self, now: i64, minutes: u32) -> Option<&Sample> {
        if self.raining(now) {
            return None;
        }
        let first = &self
            .remaining(now)
            .windows(2)
            .find(|a| a[0].mm > 0. && a[1].mm > 0.)?[0];
        (1..=i64::from(minutes) * 60)
            .contains(&(first.at - now))
            .then_some(first)
    }
    /// 已确认正在降水时用连续两个干燥片段估计停止时间。
    pub fn summary(&self, now: i64) -> String {
        if let Some(w) = self.primary(now) {
            return w.title.clone();
        }
        if self.raining(now) {
            let points = self.remaining(now);
            if let Some(pair) = points.windows(2).find(|a| a[0].mm == 0. && a[1].mm == 0.) {
                let left = (pair[0].at - now + 59) / 60;
                return if left <= 1 {
                    format!("{}　即将停止", self.condition)
                } else {
                    format!("{}　约 {left} 分钟后停", self.condition)
                };
            }
            if points.len() >= 2 && points.iter().all(|s| s.mm > 0.) {
                return format!("{}　预计持续", self.condition);
            }
            if let Some(rate) = self.intensity {
                return format!("{}　{rate:.1} mm/h", self.condition);
            }
        }
        if let Some(first) = self.upcoming(now, 60) {
            let kind = if first.snow { "雪" } else { "雨" };
            let minutes = (first.at - now + 59) / 60;
            return if minutes <= 1 {
                format!("即将下{kind}")
            } else {
                format!("约 {minutes} 分钟后有{kind}")
            };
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
/// 单个五分钟预报片段。
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Sample {
    /// 时间点，Unix 秒。
    pub at: i64,
    /// 该片段累计毫米数。
    pub mm: f64,
    /// 雪使用独立色彩。
    pub snow: bool,
}
/// 小时预报使用目的地当地时间。
#[derive(Clone, Serialize, Deserialize)]
pub struct Hour {
    /// 截止时间，Unix 秒。
    pub at: i64,
    /// 当地小时。
    pub label: String,
    /// 气象描述。
    pub text: String,
    /// 摄氏度。
    pub temp: i16,
}
/// 单日预报的高低温使用相同的图表尺度。
#[derive(Clone, Serialize, Deserialize)]
pub struct Day {
    /// 当地月日。
    pub label: String,
    /// 当天天气。
    pub text: String,
    /// 最低摄氏度。
    pub low: i16,
    /// 最高摄氏度。
    pub high: i16,
}
