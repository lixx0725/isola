//! 天气服务。
use isola_core::settings::Editor;
use serde::{Deserialize, Serialize};
/// 设置页与 CLI 使用同一份声明。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, isola_macros::Settings)]
#[settings(path = "weather")]
#[serde(default, deny_unknown_fields)]
pub struct WeatherSettings {
    /// 绑定凭据并选择地点后开启。
    #[setting(cli,title="启用天气",editor=Editor::Toggle)]
    pub enabled: bool,
    /// 支持省/市/区或城市名。
    #[setting(cli,title="城市",editor=Editor::Text)]
    pub location: String,
    /// 显示天气或预警摘要。
    #[setting(cli,title="天气预览",editor=Editor::Toggle)]
    pub preview: bool,
    /// 拉取本地官方预警。
    #[setting(cli,title="气象预警",editor=Editor::Toggle)]
    pub alerts: bool,
    /// 启用短时降水预报。
    #[setting(cli,title="分钟降水",editor=Editor::Toggle)]
    pub rain: bool,
    /// 显示空气质量。
    #[setting(cli,title="空气质量",editor=Editor::Toggle)]
    pub air: bool,
    /// 只使用示例数据，不写入真实缓存。
    #[setting(cli,title="离线演示",editor=Editor::Toggle)]
    pub demo: bool,
}
impl Default for WeatherSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            location: "".into(),
            preview: true,
            alerts: true,
            rain: true,
            air: true,
            demo: false,
        }
    }
}
mod model;
pub use model::*;

/// 岛上展示与官方有效性独立。只记录用户实际收起时看见的版本及等级。
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Snapshot {
    /// 仅进程内比较操作顺序，避免迟到的网络快照撤销本地收起。
    #[serde(skip)]
    pub sequence: u64,
    /// 最近有效结果。
    pub data: Forecast,
    /// 同一地点的预警链和确认等级。
    pub hidden: std::collections::BTreeMap<String, u8>,
    /// 最近成功更新时间。
    pub updated: i64,
    /// 局部状态不写入缓存。
    #[serde(skip)]
    pub status: &'static str,
}
/// 交互命令携带地点和预警身份，防止延迟点击误伤新预警。
#[derive(Clone)]
pub enum Action {
    /// 强制刷新。
    Refresh,
    /// 空列表表示恢复所有提醒。
    Visibility(String, Vec<(String, u8)>, u64),
}
impl Snapshot {
    /// 已经到达桌面的操作优先于仍在通道中排队的旧响应。
    pub fn receive(&mut self, mut next: Self) {
        if next.data.location == self.data.location
            && next.data.simulated == self.data.simulated
            && next.sequence < self.sequence
        {
            next.hidden.clone_from(&self.hidden);
            next.sequence = self.sequence;
            next.prune(jiff::Timestamp::now().as_second());
        }
        *self = next;
    }
    /// 释放解除和到期的记录，升级时重新提示。
    pub fn prune(&mut self, now: i64) {
        self.data.alerts.retain(|w| w.expires > now);
        self.hidden.retain(|id, level| {
            self.data
                .alerts
                .iter()
                .any(|w| w.origin == *id && w.rank <= *level)
        });
    }
    /// 收起只影响 Compact 和 Preview。
    pub fn visible(&self, now: i64) -> impl Iterator<Item = &Warning> {
        self.data.alerts.iter().filter(move |w| {
            w.expires > now && self.hidden.get(&w.origin).is_none_or(|rank| w.rank > *rank)
        })
    }
    /// 应用岛上展示偏好。
    pub fn apply(&mut self, action: &Action, now: i64) {
        if let Action::Visibility(location, items, seq) = action
            && *location == self.data.location
        {
            self.sequence = *seq;
            if items.is_empty() {
                self.hidden.clear()
            } else {
                self.hidden.extend(items.iter().cloned())
            }
            self.prune(now);
        }
    }
}
impl Forecast {
    /// 关闭可选数据源后立刻停止展示。
    pub fn restrict(&mut self, p: &WeatherSettings) {
        if !p.air {
            self.air = None;
            self.expiry[5] = 0
        }
        if !p.alerts {
            self.alerts.clear();
            self.expiry[3] = 0
        }
        if !p.rain {
            self.samples.clear();
            self.rain_until = 0;
            self.expiry[4] = 0
        }
    }
}
/// 内存演示与网络和数据库完全隔离。
pub fn demo(now: i64) -> Snapshot {
    let mut data = Forecast {
        simulated: true,
        name: "演示城市".into(),
        location: "demo".into(),
        temperature: Some(5),
        condition: "多云".into(),
        feels: Some(3),
        humidity: Some(61),
        wind: "西北风2级".into(),
        air: Some("良 58".into()),
        observed: now,
        ..Default::default()
    };
    for (i, title) in ["道路结冰黄色预警", "大风蓝色预警", "农业气象风险预警"]
        .into_iter()
        .enumerate()
    {
        data.alerts.push(Warning{title:title.into(),sender:"示例气象台".into(),origin:i.to_string(),id:i.to_string(),rank:2-i as u8,issued:Some(now-300),expires:now+120*(i as i64+1),known_end:true,color:0,detail:"这是一条离线界面示例，不是真实预警。\n用于验证跨日时间、滚动阅读、详情切换和收起后的正常天气展示。\n\n切换至其他预警再返回列表，列表位置保持不变。\n\n示例每隔两分钟到期一条。关闭预警摘要后仍可在预警页查阅。".into()})
    }
    let start = jiff::Timestamp::from_second(now)
        .unwrap()
        .to_zoned_datetime(jiff::tz::TimeZone::system());
    for i in 0..7 {
        data.days.push(Day {
            label: start
                .date()
                .checked_add(jiff::Span::new().days(i))
                .unwrap()
                .to_string(),
            text: "多云".into(),
            low: i as i16 - 2,
            high: i as i16 + 7,
            sunrise: Some("07:11".into()),
            sunset: Some("17:25".into()),
        });
        data.hours.push(Hour {
            at: now - i64::from(start.minute()) * 60 - i64::from(start.second())
                + i64::from(i + 1) * 3600,
            label: format!("{:02}:00", (i + 1 + i32::from(start.hour())) % 24),
            text: "多云".into(),
            temp: i as i16 + 5,
        });
    }
    Snapshot {
        data,
        updated: now,
        ..Default::default()
    }
}
/// 演示刷新轮换多云、即将降雨和正在降雪。样本只存在内存中。
pub fn next_demo(now: i64, previous: &Snapshot) -> Snapshot {
    let mut next = demo(now);
    next.sequence = previous.sequence;
    next.hidden.clone_from(&previous.hidden);
    let f = &mut next.data;
    let snow = !previous.data.samples.is_empty() && !previous.data.wet;
    if previous.data.wet {
        return next;
    }
    f.issued = now;
    f.rain_until = now + 900;
    f.samples = (0..24)
        .map(|i| Sample {
            at: now + i * 300,
            snow,
            mm: if (if snow { 0 } else { 4 }..16).contains(&i) {
                0.03 * (8. - (i as f64 - 8.).abs()).max(1.)
            } else {
                0.
            },
        })
        .collect();
    if snow {
        f.condition = "小雪".into();
        f.temperature = Some(0);
        f.feels = Some(-3);
        f.wet = true;
        f.amount = Some(0.5);
        f.intensity = Some(0.36);
    }
    if let Some(h) = f.hours.first_mut() {
        h.text = if snow { "小雪" } else { "小雨" }.into();
    }
    next
}
#[test]
fn demo_cycle_uses_real_trend_rules() {
    let dry = demo(100);
    let rain = next_demo(110, &dry);
    assert_eq!(rain.data.upcoming(110, 60).unwrap().at, 1310);
    let snow = next_demo(120, &rain);
    assert!(snow.data.trend(120, false).unwrap()[0].snow);
    assert!(snow.data.summary(120).contains("后停"));
    assert!(next_demo(130, &snow).data.samples.is_empty());
}
#[test]
fn dismissal_survives_restarts_but_not_escalation_or_expiration() {
    let mut s = demo(100);
    let items = s.visible(100).map(|w| (w.origin.clone(), w.rank)).collect();
    s.apply(&Action::Visibility("demo".into(), items, 1), 100);
    let mut s: Snapshot = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(s.visible(101).count(), 0);
    assert_eq!(s.data.alerts.len(), 3);
    s.data.alerts[1].rank = 4;
    s.prune(102);
    assert_eq!(s.visible(102).count(), 1);
    s.apply(&Action::Visibility("elsewhere".into(), vec![], 2), 103);
    assert_eq!(s.hidden.len(), 2);
    s.prune(460);
    assert!(s.data.alerts.is_empty() && s.hidden.is_empty());
}
#[cfg(windows)]
mod icon;
#[cfg(windows)]
mod view;
#[cfg(windows)]
pub use view::Weather;
#[test]
fn delayed_snapshot_cannot_restore_dismissed_alerts() {
    let now = jiff::Timestamp::now().as_second();
    let mut s = demo(now);
    let mut before = s.clone();
    let items = s.visible(now).map(|a| (a.origin.clone(), a.rank)).collect();
    s.apply(&Action::Visibility("demo".into(), items, 1), now);
    let mut new = before.data.alerts[0].clone();
    new.origin = "new".into();
    before.data.alerts.push(new);
    s.receive(before);
    assert_eq!(s.visible(now).count(), 1);
    s.apply(&Action::Visibility("demo".into(), vec![], 2), now);
    assert_eq!(s.visible(now).count(), 4)
}
