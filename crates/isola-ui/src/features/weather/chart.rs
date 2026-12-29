//! 同一时间轴在有降水时展示雨量，其他时间展示逐小时天气。
use super::{icon::symbol, *};
/// 用本机时间标注鼠标所指的预报点。
pub(super) fn time(stamp: i64) -> String {
    jiff::Timestamp::from_second(stamp)
        .map(|s| {
            s.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%H:%M")
                .to_string()
        })
        .unwrap_or_default()
}
impl Island {
    /// 只在过渡期间保留同一时间片的上次柱高。
    pub(super) fn trend(&self, t: i64, cx: &mut Context<Self>) -> Div {
        let f = &self.weather;
        let points = f.remaining(t);
        if !points.iter().any(|s| s.mm > 0.) {
            return div()
                .flex()
                .justify_between()
                .pt(px(5.))
                .line_height(px(15.))
                .children(
                    f.hours
                        .iter()
                        .filter(|h| h.at >= t - 1800)
                        .take(6)
                        .map(|h| {
                            let hour = h.label.get(..2).unwrap_or_default();
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(3.))
                                .text_size(theme::text(11.))
                                .child(div().text_color(rgb(DIM)).child(format!("{hour}时")))
                                .child(symbol(
                                    &h.text,
                                    hour.parse::<u8>().is_ok_and(|v| !(6..18).contains(&v)),
                                    17.,
                                ))
                                .child(format!("{}°", h.temp))
                        }),
                );
        }
        let k = self.weather_motion.sample(Instant::now()).clamp(0., 1.);
        let max = points.iter().map(|s| s.mm).fold(0.5, f64::max);
        let title = self
            .weather_point
            .and_then(|i| points.get(i))
            .map(|s| format!("{}　{:.2} mm", time(s.at), s.mm))
            .unwrap_or_else(|| {
                if f.primary(t).is_some() || (!f.wet && f.upcoming(t, 60).is_none()) {
                    "未来降水".into()
                } else {
                    f.summary(t)
                }
            });
        let bars = div()
            .flex()
            .h(px(29.))
            .items_end()
            .children(points.iter().enumerate().map(|(i, s)| {
                let old = self
                    .weather_old
                    .as_ref()
                    .and_then(|w| w.samples.iter().find(|x| x.at == s.at))
                    .map_or(0., |x| x.mm);
                let value = old + (s.mm - old) * f64::from(k);
                let height = if value > 0. {
                    3. + 24. * (value / max).clamp(0., 1.) as f32
                } else {
                    2.
                };
                let color = if self.weather_point == Some(i) {
                    0xffffff
                } else if value <= 0. {
                    0x383a41
                } else if s.snow {
                    0xc5eaff
                } else {
                    0x6fbaff
                };
                div()
                    .id(("rain-point", i))
                    .flex()
                    .justify_center()
                    .items_end()
                    .flex_1()
                    .h_full()
                    .child(div().w(px(5.)).h(px(height)).rounded_full().bg(rgb(color)))
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        if *over {
                            this.weather_point = Some(i)
                        } else if this.weather_point == Some(i) {
                            this.weather_point = None
                        }
                        cx.notify()
                    }))
            }));
        let last = points.last().unwrap().at;
        div()
            .text_size(theme::text(11.))
            .line_height(px(15.))
            .child(div().truncate().child(title))
            .child(bars)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(theme::text(10.))
                    .text_color(rgb(DIM))
                    .child("现在")
                    .child(time((last + t) / 2))
                    .child(time(last)),
            )
    }
    /// 逐日区间使用同一温度坐标系。
    pub(super) fn outlook(&self, cx: &mut Context<Self>) -> Div {
        let f = &self.weather;
        let low = f.days.iter().map(|d| d.low).min().unwrap_or_default() as f32;
        let high = f.days.iter().map(|d| d.high).max().unwrap_or_default() as f32;
        let today = jiff::ZonedDateTime::now().date();
        let scale = 96. / (high - low).max(1.);
        div()
            .when(f.days.is_empty() && f.hours.is_empty(), |d| {
                d.child("暂无预报")
            })
            .children(f.days.iter().take(7).enumerate().map(|(index, day)| {
                let date = day.label.parse::<jiff::civil::Date>().ok();
                let label = match date {
                    Some(d) if self.weather_day == Some(index) => d.strftime("%m.%d").to_string(),
                    Some(d) if d == today => "今天".to_owned(),
                    Some(d) if Some(d) == today.tomorrow().ok() => "明天".to_owned(),
                    Some(d) => format!(
                        "周{}",
                        ["一", "二", "三", "四", "五", "六", "日"]
                            [d.weekday().to_monday_zero_offset() as usize]
                    ),
                    None => day.label.clone(),
                };
                let a = (day.low as f32 - low) * scale;
                let b = (day.high as f32 - low) * scale;
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .h(px(21.))
                    .id(("day", index))
                    .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                        if *over {
                            s.weather_day = Some(index)
                        } else if s.weather_day == Some(index) {
                            s.weather_day = None
                        }
                        cx.notify();
                    }))
                    .child(div().w(px(48.)).child(label))
                    .child(symbol(&day.text, false, 16.))
                    .child(
                        div()
                            .w(px(34.))
                            .text_right()
                            .text_color(rgb(DIM))
                            .child(format!("{}°", day.low)),
                    )
                    .child(
                        div()
                            .relative()
                            .rounded_full()
                            .w(px(100.))
                            .h(px(4.))
                            .bg(rgb(0x292a30))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(a))
                                    .w(px((b - a).max(0.) + 4.))
                                    .h_full()
                                    .rounded_full()
                                    .bg(gpui::linear_gradient(
                                        90.,
                                        gpui::linear_color_stop(rgb(0x80bbff), 0.),
                                        gpui::linear_color_stop(rgb(0xffca81), 1.),
                                    )),
                            )
                            .when_some(f.temperature.filter(|_| date == Some(today)), |bar, t| {
                                bar.child(
                                    div()
                                        .absolute()
                                        .top(px(-1.))
                                        .left(px(((t as f32 - low) * scale).clamp(0., 94.)))
                                        .size(px(6.))
                                        .rounded_full()
                                        .bg(rgb(0xffffff))
                                        .border_1()
                                        .border_color(rgb(0x222224)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w(px(34.))
                            .text_right()
                            .child(format!("{}°", day.high)),
                    )
            }))
            .children(
                f.hours
                    .iter()
                    .filter(|h| f.days.is_empty() && h.at >= now() - 1800)
                    .take(7)
                    .map(|h| {
                        div()
                            .flex()
                            .justify_between()
                            .h(px(21.))
                            .items_center()
                            .child(h.label.clone())
                            .child(div().text_color(rgb(DIM)).child(h.text.clone()))
                            .child(format!("{}°", h.temp))
                    }),
            )
    }
}
