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
    /// 机构独立排版，正文不再重复。
    pub sender: String,
    /// 服务没有给出到期时间时只使用缓存上限，不展示推算时间。
    pub known_end: bool,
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
    /// 只保留仍有预测意义的时间片，小时累计量不能用于判定此刻是否下雨。
    pub fn remaining(&self, now: i64) -> &[Sample] {
        if now >= self.rain_until || self.issued > now + 300 {
            return &[];
        }
        &self.samples[self.samples.partition_point(|s| s.at <= now - 300)..]
    }
    /// 实况过旧时不据此断言降水仍在持续。
    pub(super) fn raining(&self, now: i64) -> bool {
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
    /// 当地日出。
    pub sunrise: Option<String>,
    /// 当地日落。
    pub sunset: Option<String>,
    /// 当地月日。
    pub label: String,
    /// 当天天气。
    pub text: String,
    /// 最低摄氏度。
    pub low: i16,
    /// 最高摄氏度。
    pub high: i16,
}

/// 仅在当前组件会话内记住已查看的预警链和等级，收起操作不改变已读。
#[cfg(any(windows, test))]
#[derive(Default)]
pub(super) struct ReadAlerts(std::collections::BTreeMap<String, u8>);
#[cfg(any(windows, test))]
impl ReadAlerts {
    /// 打开列表确认全部，直达详情只确认当前项。
    pub(super) fn visit(&mut self, alerts: &[Warning], selected: Option<&Warning>, now: i64) {
        self.0
            .retain(|key, _| alerts.iter().any(|a| a.origin == *key && a.expires > now));
        for w in alerts.iter().filter(|w| {
            w.expires > now && selected.is_none_or(|x| x.origin == w.origin && x.rank == w.rank)
        }) {
            self.0.insert(w.origin.clone(), w.rank);
        }
    }
    /// 升级后的预警重新显示未读标记。
    pub(super) fn unread(&self, w: &Warning) -> bool {
        self.0.get(&w.origin).is_none_or(|rank| w.rank > *rank)
    }
}
impl Forecast {
    /// 设计约定：只有有效时间片决定是否显示柱图，过去一小时累积量不触发切换。
    pub fn trend(&self, now: i64, hourly: bool) -> Option<&[Sample]> {
        let points = self.remaining(now);
        (!hourly && points.iter().any(|s| s.mm > 0.)).then_some(points)
    }
    /// 对齐未来六个整点，过期小时不能继续充当预报。
    pub fn next_hours(&self, now: i64) -> impl Iterator<Item = &Hour> {
        self.hours.iter().filter(move |h| h.at >= now).take(6)
    }
}
/// 全周共享温标，极端值与单温度日都要保留可见的圆头。
#[cfg(any(windows, test))]
pub(super) fn axis(days: &[Day]) -> impl Fn(i16) -> f32 + use<> {
    let low = days.iter().map(|d| d.low).min().unwrap_or_default() as f32;
    let high = days.iter().map(|d| d.high).max().unwrap_or_default() as f32;
    move |value| {
        if high <= low {
            48.
        } else {
            96. * ((value as f32 - low) / (high - low)).clamp(0., 1.)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::demo;
    #[test]
    fn unread_is_independent_of_expiry_and_dismissal() {
        let mut f = demo(100).data;
        let mut read = ReadAlerts::default();
        read.visit(&f.alerts, Some(&f.alerts[0]), 101);
        assert!(!read.unread(&f.alerts[0]) && read.unread(&f.alerts[1]));
        read.visit(&f.alerts, None, 102);
        assert!(f.alerts.iter().all(|w| !read.unread(w)));
        f.alerts[1].rank += 1;
        assert!(read.unread(&f.alerts[1]));
        read.visit(&f.alerts, None, 500);
        assert!(read.unread(&f.alerts[0]));
    }
    #[test]
    fn trend_falls_back_and_honors_hour_override() {
        let mut f = demo(100).data;
        f.amount = Some(1.);
        assert!(f.trend(100, false).is_none());
        f.samples = vec![
            Sample {
                at: 200,
                mm: 0.,
                snow: false,
            },
            Sample {
                at: 500,
                mm: 0.3,
                snow: true,
            },
        ];
        f.issued = 100;
        f.rain_until = 900;
        assert!(f.trend(101, false).unwrap()[1].snow);
        assert!(f.trend(101, true).is_none());
        assert!(f.trend(800, false).is_none());
        assert!(f.trend(900, false).is_none());
        assert_eq!(f.next_hours(101).count(), 6);
    }
    #[test]
    fn weekly_range_handles_equal_days_and_outliers() {
        let mut days = demo(100).data.days;
        assert_eq!(axis(&days)(-50), 0.);
        assert_eq!(axis(&days)(90), 96.);
        for d in &mut days {
            d.low = 2;
            d.high = 2;
        }
        assert_eq!(axis(&days)(2), 48.);
    }
}
