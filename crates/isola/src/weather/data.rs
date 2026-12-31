//! 和风响应边界。成功的空预警列表可以清空旧预警，请求失败不得清空。
use isola_components::weather::{Day, Forecast, Hour, Sample, Warning};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 单位置缓存，只保留用户明确选中的一条。
#[derive(Clone, Serialize, Deserialize, Debug)]
pub(super) struct Place {
    /// 对应的配置原文。
    pub query: String,
    /// 区县名称。
    pub name: String,
    /// 所属地市。
    pub city: String,
    /// 省级名称。
    pub province: String,
    /// 和风位置编号。
    pub id: String,
    /// 纬度。
    pub lat: f64,
    /// 经度。
    pub lon: f64,
}
/// 同名地区允许使用“省/市/区”限定，无法消歧时返回候选编号供用户选择。
pub(super) fn resolve(query: &str, v: &Value) -> Result<Place, String> {
    select(query, v, |_| Ok(None))
}
/// 只有 CLI 显式提供交互选择器。后台线程永不等待控制台。
pub(super) fn select(
    query: &str,
    v: &Value,
    choose: impl FnOnce(&[String]) -> Result<Option<usize>, String>,
) -> Result<Place, String> {
    let mut list = vec![];
    for item in v["location"].as_array().ok_or("Location not found")? {
        let string = |key: &str| item[key].as_str().unwrap_or_default().to_string();
        let (Ok(lat), Ok(lon)) = (string("lat").parse::<f64>(), string("lon").parse::<f64>())
        else {
            continue;
        };
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            continue;
        }
        let p = Place {
            query: query.into(),
            name: string("name"),
            city: string("adm2"),
            province: string("adm1"),
            id: string("id"),
            lat,
            lon,
        };
        if [&p.id, &p.name, &p.province, &p.city]
            .iter()
            .any(|s| s.chars().any(char::is_control))
            || p.id.is_empty()
            || p.name.is_empty()
        {
            continue;
        }
        if p.id == query {
            return Ok(p);
        }
        let address = format!("{}{}{}", p.province, p.city, p.name);
        if query
            .split('/')
            .rev()
            .skip(1)
            .all(|x| address.contains(x.trim_end_matches(['省', '市'])))
        {
            list.push(p);
        }
    }
    let name = query.rsplit('/').next().unwrap_or_default();
    let key = name.trim_end_matches(['市', '县', '区']);
    // 优先原名精确匹配，裸城市名再按所属地市消歧，保留同名区县的候选。
    if list.iter().any(|p| p.name == name) {
        list.retain(|p| p.name == name)
    } else if list
        .iter()
        .any(|p| p.name.trim_end_matches(['市', '县', '区']) == key)
    {
        list.retain(|p| p.name.trim_end_matches(['市', '县', '区']) == key);
    }
    if !name.ends_with(['县', '区']) {
        let mut cities = list.iter().filter(|p| {
            p.city.trim_end_matches('市') == key && p.name.trim_end_matches('市') == key
        });
        if let Some(city) = cities.next()
            && cities.next().is_none()
        {
            return Ok(city.clone());
        }
    }
    if list.len() == 1 {
        return Ok(list.remove(0));
    }
    if list.is_empty() {
        return Err("Location not found".into());
    }
    let labels = list
        .iter()
        .map(|p| format!("{}  {} {} {}", p.id, p.province, p.city, p.name))
        .collect::<Vec<_>>();
    if let Some(i) = choose(&labels)? {
        return list
            .get(i)
            .cloned()
            .ok_or_else(|| "Invalid selection".into());
    }
    Err(format!(
        "Select a location using its ID\n{}",
        labels.join("\n")
    ))
}
/// 各类数据分开计算有效期和失败重试。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Feed {
    /// 当前实况。
    Current,
    /// 每小时。
    Hourly,
    /// 每日。
    Daily,
    /// 官方预警。
    Alerts,
    /// 分钟降雨雪。
    Rain,
    /// 实时空气质量。
    Air,
}
impl Feed {
    /// 经纬度路径和分钟预报参数的顺序不同。
    pub fn path(self, p: &Place) -> String {
        let pos = format!("{:.2}/{:.2}", p.lat, p.lon);
        let path = match self {
            Self::Air => return format!("airquality/v1/current/{pos}?lang=zh"),
            Self::Current => format!("weather/v1/current/{pos}"),
            Self::Hourly => format!("weather/v1/hourly/{pos}"),
            Self::Daily => format!("weather/v1/daily/{pos}"),
            Self::Alerts => format!("weatheralert/v1/current/{pos}"),
            Self::Rain => {
                return format!("v7/minutely/5m?location={:.2},{:.2}&lang=zh", p.lon, p.lat);
            }
        };
        format!("{path}?localTime=true&lang=zh")
    }
}
/// 同时接受数值与带单位的数值对象。
fn number(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|n| n.is_finite())
}
/// 温度取整。
fn temp(v: &Value) -> Option<i16> {
    Some(number(&v["value"])?.round() as i16)
}
/// 统一按 UTC 秒比较过期边界。
fn stamp(v: &Value) -> Option<i64> {
    Some(v.as_str()?.parse::<jiff::Timestamp>().ok()?.as_second())
}
/// 天气现象标题。
fn condition(v: &Value) -> Option<&str> {
    v["condition"]["text"].as_str()
}
/// 优先使用发布方的颜色，等级缺失时依据颜色给出排序。
fn warning(v: &Value, old: &[Warning], now: i64) -> Option<Warning> {
    let id = v["id"].as_str()?.to_owned();
    let message = &v["messageType"];
    if message["code"] == "cancel" {
        return None;
    }
    let expires = stamp(&v["expireTime"]).unwrap_or(now + 3600);
    if expires <= now {
        return None;
    }
    let previous = old.iter().find(|w| {
        w.id == id
            || message["supersedes"]
                .as_array()
                .is_some_and(|a| a.iter().any(|i| i == &w.id))
    });
    let c = &v["color"];
    let (fallback, rank) = match c["code"].as_str().unwrap_or_default() {
        "red" => (0xff6264, 4),
        "orange" => (0xffa13a, 3),
        "yellow" => (0xffd655, 2),
        "blue" => (0x62b6ff, 1),
        _ => (0xc3c3c9, 0),
    };
    let color = match (c["red"].as_u64(), c["green"].as_u64(), c["blue"].as_u64()) {
        (Some(r), Some(g), Some(b)) if r.max(g).max(b) <= 255 => ((r << 16) | (g << 8) | b) as u32,
        _ => fallback,
    };
    let rank = match v["severity"].as_str() {
        Some("extreme") => 4,
        Some("severe") => 3,
        Some("moderate") => 2,
        Some("minor") => 1,
        _ => rank,
    };
    let detail = ["headline", "description", "instruction"]
        .into_iter()
        .filter_map(|key| v[key].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    Some(Warning {
        sender: v["senderName"].as_str().unwrap_or("").to_owned(),
        known_end: stamp(&v["expireTime"]).is_some(),
        issued: stamp(&v["issuedTime"]),
        origin: previous.map_or_else(|| id.clone(), |w| w.origin.clone()),
        id,
        rank,
        color,
        expires,
        detail,
        title: format!(
            "{}{}预警",
            v["eventType"]["name"].as_str().unwrap_or("气象"),
            match c["code"].as_str() {
                Some("red") => "红色",
                Some("orange") => "橙色",
                Some("yellow") => "黄色",
                Some("blue") => "蓝色",
                _ => "",
            }
        ),
    })
}
/// 只提交通过最小结构校验的分组，防止接口异常污染缓存。
pub(super) fn apply(f: &mut Forecast, feed: Feed, index: usize, v: &Value, now: i64) -> Option<()> {
    if v.get("error").is_some() || v.get("code").is_some_and(|c| c != "200") {
        return None;
    }
    match feed {
        Feed::Air => {
            let indexes = v["indexes"].as_array()?;
            let item = indexes
                .iter()
                .find(|a| a["code"].as_str().is_some_and(|s| s.starts_with("cn-")))
                .or_else(|| indexes.first())?;
            let n = item["aqi"].as_f64()?;
            let label = item["category"].as_str().unwrap_or("");
            let standard = if item["code"] == "us-epa" {
                "美标"
            } else {
                ""
            };
            f.air = Some(format!("{standard}{label} {n:.0}"));
        }
        Feed::Current => {
            let temperature = temp(&v["temperature"])?;
            let text = condition(v)?;
            let observed = stamp(&v["validTime"])?;
            if observed < f.observed || observed > now + 300 {
                return None;
            }
            let precip = &v["precipitation"];
            let measure = |key: &str, unit: &str| {
                let item = &precip[key];
                (item["unit"] == unit)
                    .then(|| number(&item["value"]))
                    .flatten()
                    .filter(|n| *n >= 0.)
            };
            f.amount = measure("amount", "mm");
            f.intensity = measure("intensity", "mm/h");
            f.wet = matches!(
                precip["type"].as_str(),
                Some("rain" | "snow" | "mixed" | "ice")
            ) || f.intensity.is_some_and(|n| n > 0.)
                || text.contains(['雨', '雪']);
            f.night = v["validTime"]
                .as_str()
                .and_then(|s| s.get(11..13)?.parse::<u8>().ok())
                .is_some_and(|h| !(6..18).contains(&h));
            f.wind = v["wind"]["scale"]
                .as_u64()
                .map(|n| {
                    if n == 0 {
                        return "静风".into();
                    }
                    let w = &v["wind"];
                    let dir = w["direction"]["name"]
                        .as_str()
                        .or_else(|| w["direction"].as_str())
                        .or_else(|| w["direction"]["text"].as_str())
                        .unwrap_or("");
                    let degree = w["direction"]["degree"]
                        .as_f64()
                        .or_else(|| w["degree"].as_f64())
                        .or_else(|| w["direction"].as_f64());
                    let dir = degree.map_or(dir, |d| {
                        [
                            "北风",
                            "东北风",
                            "东风",
                            "东南风",
                            "南风",
                            "西南风",
                            "西风",
                            "西北风",
                        ][(d.rem_euclid(360.) / 45.).round() as usize % 8]
                    });
                    format!("{dir}{n}级")
                })
                .unwrap_or_default();
            f.temperature = Some(temperature);
            f.condition = text.into();
            f.observed = observed;
            f.feels = temp(&v["feelsLike"]);
            f.humidity = number(&v["humidity"]).map(|n| (100. * n).round() as u8);
        }
        Feed::Hourly => {
            let hours: Vec<_> = v["hours"]
                .as_array()?
                .iter()
                .filter_map(|r| {
                    let at = stamp(&r["forecastTime"])?;
                    if at < now - 3600 {
                        return None;
                    }
                    Some(Hour {
                        at,
                        label: r["forecastTime"].as_str()?.get(11..16)?.into(),
                        text: condition(r)?.into(),
                        temp: temp(&r["temperature"])?,
                    })
                })
                .take(8)
                .collect();
            if hours.is_empty() {
                return None;
            }
            f.hours = hours;
        }
        Feed::Daily => {
            let days: Vec<_> = v["days"]
                .as_array()?
                .iter()
                .take(7)
                .filter_map(|r| {
                    Some(Day {
                        sunrise: r["astro"]["sunrise"]
                            .as_str()
                            .and_then(|s| s.get(11..16))
                            .map(str::to_owned),
                        sunset: r["astro"]["sunset"]
                            .as_str()
                            .and_then(|s| s.get(11..16))
                            .map(str::to_owned),
                        label: r["forecastStartTime"].as_str()?.get(..10)?.to_owned(),
                        text: condition(&r["daytime"])
                            .or_else(|| condition(&r["nighttime"]))?
                            .into(),
                        low: temp(&r["temperatureMin"])?,
                        high: temp(&r["temperatureMax"])?,
                    })
                })
                .collect();
            if days.is_empty() {
                return None;
            }
            f.days = days;
        }
        Feed::Alerts => {
            let list = if v["metadata"]["zeroResult"] == true {
                &[][..]
            } else {
                v["alerts"].as_array()?.as_slice()
            };
            if list.iter().any(|i| i["id"].as_str().is_none()) {
                return None;
            }
            // 同一次响应可能同时包含旧编号与更新或解除记录，只留下最新一代。
            let replaced: std::collections::HashSet<_> = list
                .iter()
                .flat_map(|item| {
                    item["messageType"]["supersedes"]
                        .as_array()
                        .into_iter()
                        .flatten()
                })
                .filter_map(Value::as_str)
                .collect();
            let mut warnings: Vec<_> = list
                .iter()
                .filter(|item| item["id"].as_str().is_some_and(|id| !replaced.contains(id)))
                .filter_map(|item| warning(item, &f.alerts, now))
                .collect();
            warnings.sort_by_key(|w| std::cmp::Reverse((w.rank, w.issued)));
            let mut ids = std::collections::HashSet::new();
            warnings.retain(|a| ids.insert(a.id.clone()));
            f.alerts = warnings;
        }
        Feed::Rain => {
            let issued = stamp(&v["updateTime"])?;
            if issued < f.issued || issued > now + 300 || issued <= now - 900 {
                return None;
            }
            let samples = v["minutely"]
                .as_array()?
                .iter()
                .take(24)
                .map(|r| {
                    Some(Sample {
                        at: stamp(&r["fxTime"])?,
                        mm: number(&r["precip"]).filter(|n| *n >= 0.)?,
                        snow: r["type"] == "snow",
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            if samples.len() < 2
                || samples.windows(2).any(|a| a[1].at - a[0].at != 300)
                || samples.last()?.at <= now
                || samples[0].at > now + 900
            {
                return None;
            }
            f.samples = samples;
            f.issued = issued;
            f.rain_until = issued + 900;
        }
    }
    f.credits[index] = [
        &v["metadata"]["attributions"],
        &v["refer"]["sources"],
        &v["refer"]["license"],
    ]
    .into_iter()
    .filter_map(Value::as_array)
    .flatten()
    .filter_map(Value::as_str)
    .map(String::from)
    .collect();
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn prefer_city_and_preserve_explicit_district() {
        let raw = json!({"location":[
            {"id":"1","name":"西安","adm2":"辽源","lat":"43","lon":"125"},
            {"id":"2","name":"西安","adm2":"西安","lat":"34","lon":"109"},
            {"id":"3","name":"西安区","adm2":"牡丹江","lat":"44","lon":"129"}]});
        assert_eq!(resolve("西安", &raw).unwrap().id, "2");
        assert_eq!(resolve("西安区", &raw).unwrap().id, "3");
        assert_eq!(resolve("辽源/西安", &raw).unwrap().id, "1");
        let same = json!({"location":[{"id":"1","name":"西湖","lat":"30","lon":"120"},{"id":"2","name":"西湖","lat":"28","lon":"115"}]});
        assert_eq!(select("西湖", &same, |_| Ok(Some(1))).unwrap().id, "2");
        assert!(select("西湖", &same, |_| Err("Cancelled".into())).is_err());
    }
    #[test]
    fn air_and_wind() {
        let mut f = Forecast::default();
        let v = json!({"indexes":[{"code":"us-epa","aqi":80},{"code":"cn-mee","category":"优","aqi":32}]});
        apply(&mut f, Feed::Air, 5, &v, 0).unwrap();
        assert_eq!(f.air.as_deref(), Some("优 32"));
        f.restrict(&isola_components::weather::WeatherSettings {
            air: false,
            ..Default::default()
        });
        assert!(f.air.is_none());
        let now = json!({"validTime":"1970-01-01T00:00Z","temperature":{"value":3},"condition":{"text":"晴"},"wind":{"direction":{"degree":46},"scale":2}});
        apply(&mut f, Feed::Current, 0, &now, 0).unwrap();
        assert_eq!(f.wind, "东北风2级");
    }
    #[test]
    fn locations_and_paths() {
        let raw = json!({"location":[{"id":"1","name":"西湖","adm2":"杭州","lon":"120.13","lat":"30.26"},{"id":"2","name":"西湖","adm2":"南昌","lon":"115","lat":"28"}]});
        assert!(resolve("西湖", &raw).is_err());
        let p = resolve("杭州/西湖", &raw).unwrap();
        assert!(Feed::Rain.path(&p).contains("120.13,30.26"));
        assert!(Feed::Alerts.path(&p).contains("30.26/120.13"));
        assert!(Feed::Current.path(&p).contains("current"));
    }
    #[test]
    fn weather_and_forecasts() {
        let mut f = Forecast::default();
        apply(
            &mut f,
            Feed::Current,
            0,
            &json!({"validTime":"1970-01-01T00:00:01Z","temperature":{"value":4.7},"condition":{"text":"晴"},"humidity":0.4}),
            1,
        )
        .unwrap();
        assert_eq!(f.temperature, Some(5));
        assert_eq!(f.humidity, Some(40));
        apply(&mut f,Feed::Hourly,1,&json!({"hours":[{"forecastTime":"2026-01-01T12:00Z","temperature":{"value":5},"condition":{"text":"晴"}}]}),0).unwrap();
        apply(&mut f,Feed::Daily,2,&json!({"days":[{"forecastStartTime":"2026-01-01T00:00Z","astro":{"sunrise":"2026-01-01T07:11:00Z","sunset":"2026-01-01T18:14:00Z"},"temperatureMin":{"value":1},"temperatureMax":{"value":5},"daytime":{"condition":{"text":"晴"}}}]}),0).unwrap();
        assert_eq!(f.days.len() + f.hours.len(), 2);
        assert_eq!(f.days[0].sunrise.as_deref(), Some("07:11"));
        assert_eq!(f.days[0].sunset.as_deref(), Some("18:14"));
        let at = "2026-01-01T12:00Z"
            .parse::<jiff::Timestamp>()
            .unwrap()
            .as_second();
        apply(&mut f,Feed::Rain,4,&json!({"updateTime":"2026-01-01T11:50Z","minutely":[{"fxTime":"2026-01-01T12:00Z","precip":"0.1","type":"snow"},{"precip":"0.2","fxTime":"2026-01-01T12:05Z"}]}),at-600).unwrap();
        assert_eq!(f.summary(at - 600), "约 10 分钟后有雪");
    }
    #[test]
    fn warning_lifecycle() {
        let mut f = Forecast::default();
        for (a, b) in [("a", ""), ("b", "a")] {
            apply(&mut f,Feed::Alerts,3,&json!({"alerts":[{"id":a,"color":{"code":"orange"},"messageType":{"supersedes":[b]}}]}),0).unwrap();
            assert_eq!(f.alerts[0].origin, "a");
        }
        assert!(apply(&mut f, Feed::Alerts, 3, &json!({"error":"offline"}), 0).is_none());
        assert_eq!(f.alerts.len(), 1);
        apply(
            &mut f,
            Feed::Alerts,
            3,
            &json!({"alerts":[{"id":"b"},{"id":"c","messageType":{"code":"cancel","supersedes":["b"]}}]}),
            0,
        )
        .unwrap();
        assert!(f.alerts.is_empty());
    }
}

#[cfg(test)]
mod precipitation_tests {
    use super::*;
    use serde_json::json;
    /// 使用确定的观测时间，实况和五分钟趋势相互独立。
    fn instant() -> i64 {
        "2026-12-28T10:00+08:00"
            .parse::<jiff::Timestamp>()
            .unwrap()
            .as_second()
    }
    fn series(values: &[f64]) -> Value {
        let samples:Vec<_>=values.iter().enumerate().map(|(i,mm)|json!({"fxTime":format!("2026-12-28T10:{:02}+08:00",i*5),"precip":mm,"type":"rain"})).collect();
        json!({"updateTime":"2026-12-28T10:00+08:00","minutely":samples})
    }
    #[test]
    fn rainfall_and_end_time() {
        let mut f = Forecast::default();
        let now = instant();
        let raw = json!({"validTime":"2026-12-28T10:00+08:00","temperature":{"value":12},"condition":{"text":"小雨"},"precipitation":{"type":"rain","intensity":{"value":2.4,"unit":"mm/h"},"amount":{"value":1.8,"unit":"mm"}}});
        apply(&mut f, Feed::Current, 0, &raw, now).unwrap();
        assert_eq!(f.amount, Some(1.8));
        assert_eq!(f.intensity, Some(2.4));
        apply(&mut f, Feed::Rain, 4, &series(&[0.1, 0.2, 0., 0.]), now).unwrap();
        assert!(f.upcoming(now, 30).is_none());
        assert_eq!(f.summary(now), "小雨　约 10 分钟后停");
        assert_eq!(f.summary(now + 540), "小雨　即将停止");
        assert_eq!(f.summary(now + 900), "小雨　2.4 mm/h");
    }
    #[test]
    fn stale_or_incomplete_forecasts_never_trigger() {
        let mut f = Forecast::default();
        let now = instant();
        apply(&mut f, Feed::Rain, 4, &series(&[0., 0.3, 0., 0.]), now).unwrap();
        assert!(f.upcoming(now, 30).is_none());
        let mut broken = series(&[0., 0.1, 0.3]);
        broken["minutely"][1]["fxTime"] = Value::Null;
        assert!(apply(&mut f, Feed::Rain, 4, &broken, now).is_none());
        assert!(apply(&mut f, Feed::Rain, 4, &series(&[0., 0.1, 0.3]), now + 950).is_none());
        assert!(f.remaining(now + 950).is_empty());
    }
    #[test]
    fn lead_time_counts_down_without_requests() {
        let mut f = Forecast::default();
        let now = instant();
        apply(&mut f, Feed::Rain, 4, &series(&[0., 0., 0., 0.2, 0.3]), now).unwrap();
        assert!(f.upcoming(now, 10).is_none());
        assert_eq!(f.summary(now), "约 15 分钟后有雨");
        assert_eq!(f.summary(now + 360), "约 9 分钟后有雨");
        assert!(f.upcoming(now + 900, 30).is_none());
    }
}
