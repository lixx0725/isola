//! 实况只占一行趋势区。七日温标共用相同的起点与跨度。
use super::*;
use crate::weather::{Sample, model::axis};

/// 手动切换在本次打开期间优先。指针用时间而非数组下标定位，刷新后仍指向原时刻。
#[derive(Default)]
pub(super) struct Chart {
    /// 是否固定逐小时视图。
    hours: Cell<bool>,
    /// 当前检查的五分钟样本。
    sample: Cell<Option<i64>>,
    /// 当前悬停的预报行。
    day: Cell<Option<usize>>,
}
impl Chart {
    /// 切换页面后清除指针状态。
    pub(super) fn leave(&self) {
        self.sample.take();
        self.day.take();
    }
    /// 重新打开遵循当前天气。
    pub(super) fn reset(&self) {
        self.leave();
        self.hours.set(false);
    }
}
/// 把时间戳转换成图表短标签。
fn clock(at: i64) -> String {
    stamp(at)
        .split_whitespace()
        .last()
        .unwrap_or("–")
        .to_owned()
}

impl Weather {
    /// 分钟数据不足时自动退回未来整点，最多六列。
    pub(super) fn trend(&self, f: &Forecast, t: &Theme, time: i64) -> Div {
        let chart = &self.page.chart;
        let has_hours = f.next_hours(time).next().is_some();
        let show_hours = has_hours && chart.hours.get();
        let wet = f.trend(time, show_hours);
        let mut strip = div()
            .w_full()
            .h(px(66.))
            .flex()
            .flex_col()
            .justify_center()
            .line_height(px(15.));
        if let Some(points) = wet {
            let selected = points.iter().find(|s| Some(s.at) == chart.sample.get());
            let caption = if let Some(s) = selected {
                format!(
                    "{}  {}  {:.2} mm",
                    clock(s.at),
                    if s.snow { "雪" } else { "降水" },
                    s.mm
                )
            } else if f.raining(time) || f.upcoming(time, 60).is_some() {
                f.summary(time)
            } else if points.iter().any(|s| s.snow && s.mm > 0.) {
                "短时雨雪".into()
            } else {
                "短时降水".into()
            };
            strip = strip
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(muted(t, caption))
                        .when(has_hours, |d| d.child(self.swap("逐时", true, t))),
                )
                .child(self.bars(points))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgb(t.secondary))
                        .flex()
                        .justify_between()
                        .child(if points[0].at <= time {
                            "现在".into()
                        } else {
                            clock(points[0].at)
                        })
                        .child(clock(points[points.len() / 2].at))
                        .when(points.len() > 2, |v| {
                            v.child(clock(points[points.len() - 1].at))
                        }),
                );
        } else if has_hours {
            let switch = show_hours && f.trend(time, false).is_some();
            if switch {
                strip = strip.child(
                    div()
                        .flex()
                        .justify_end()
                        .child(self.swap("降水", false, t)),
                );
            }
            strip = strip.child(
                div()
                    .flex()
                    .justify_between()
                    .children(f.next_hours(time).map(|h| {
                        let hour = h.label.get(..2).unwrap_or("–");
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(if switch { 0. } else { 3. }))
                            .text_size(px(11.))
                            .child(muted(t, format!("{hour}时")))
                            .child(symbol(
                                &h.text,
                                hour.parse::<u8>().is_ok_and(|v| !(6..18).contains(&v)),
                                17.,
                            ))
                            .child(format!("{}°", h.temp))
                    })),
            );
        } else {
            strip = strip.child(muted(t, "暂无小时预报"));
        }
        strip
    }
    /// 切换只改本地显示，不发起请求。
    fn swap(&self, label: &'static str, hours: bool, t: &Theme) -> impl IntoElement {
        let page = self.page.clone();
        button("trend-switch", move || {
            page.chart.hours.set(hours);
            page.chart.leave();
        })
        .text_size(px(10.))
        .text_color(rgb(t.secondary))
        .hover(|v| v.text_color(rgb(t.foreground)))
        .child(label)
    }
    /// 雪为水当量。保留零值基线，整列可悬停。
    fn bars(&self, points: &[Sample]) -> Div {
        let peak = points.iter().map(|p| p.mm).fold(0.5, f64::max);
        div()
            .flex()
            .h(px(30.))
            .children(points.iter().enumerate().map(|(i, s)| {
                let page = self.page.clone();
                let at = s.at;
                let color = if self.page.chart.sample.get() == Some(at) {
                    0xffffff
                } else if s.mm == 0. {
                    0x39393d
                } else if s.snow {
                    0xc5eaff
                } else {
                    0x76b7fa
                };
                div()
                    .id(("sample", i))
                    .h_full()
                    .flex_1()
                    .flex()
                    .items_end()
                    .justify_center()
                    .on_hover(move |over, w, _| {
                        if *over {
                            page.chart.sample.set(Some(at))
                        } else if page.chart.sample.get() == Some(at) {
                            page.chart.sample.take();
                        }
                        w.refresh()
                    })
                    .child(
                        div()
                            .rounded_full()
                            .w(px(7.))
                            .h(px(if s.mm > 0. {
                                3. + 24. * (s.mm / peak) as f32
                            } else {
                                2.
                            }))
                            .bg(rgb(color)),
                    )
            }))
    }
    /// 周温标使用相同坐标，悬停时仅原位替换日期。
    pub(super) fn forecast(&self, f: &Forecast, cx: &RenderContext<'_>) -> Div {
        let t = cx.theme;
        let today = jiff::ZonedDateTime::now().date();
        let key = today.to_string();
        let days = &f.days[f.days.partition_point(|d| d.label < key)..];
        let scale = axis(days);
        let mut body = div()
            .flex()
            .flex_col()
            .w_full()
            .text_size(px(12.))
            .line_height(px(17.));
        if days.is_empty() {
            if f.next_hours(now()).next().is_none() {
                return body.child(muted(t, "暂无预报"));
            }
            return body.children(f.next_hours(now()).map(|h| {
                div()
                    .flex()
                    .justify_between()
                    .h(px(23.))
                    .child(h.label.clone())
                    .child(muted(t, h.text.clone()))
                    .child(format!("{}°", h.temp))
            }));
        }
        body = body.children(days.iter().take(7).enumerate().map(|(i, d)| {
            let date = d.label.parse::<jiff::civil::Date>().ok();
            let page = self.page.clone();
            let label = match date {
                Some(v) if page.chart.day.get() == Some(i) => v.strftime("%m.%d").to_string(),
                Some(v) if v == today => "今天".into(),
                Some(v) if Some(v) == today.tomorrow().ok() => "明天".into(),
                Some(v) => format!(
                    "周{}",
                    ["一", "二", "三", "四", "五", "六", "日"]
                        [v.weekday().to_monday_zero_offset() as usize]
                ),
                None => d.label.clone(),
            };
            let a = scale(d.low);
            let b = scale(d.high);
            let track = div()
                .relative()
                .w(px(100.))
                .h(px(4.))
                .bg(rgb(0x292a30))
                .rounded_full()
                .child(
                    div()
                        .absolute()
                        .left(px(a))
                        .h_full()
                        .w(px((b - a).max(0.) + 4.))
                        .rounded_full()
                        .bg(gpui::linear_gradient(
                            90.,
                            gpui::linear_color_stop(rgb(0x80bbff), 0.),
                            gpui::linear_color_stop(rgb(0xffca81), 1.),
                        )),
                )
                .when_some(f.temperature.filter(|_| date == Some(today)), |bar, n| {
                    bar.child(
                        div()
                            .absolute()
                            .top(px(-1.))
                            .left(px((scale(n) - 1.).clamp(0., 94.)))
                            .size(px(6.))
                            .rounded_full()
                            .bg(rgb(0xffffff))
                            .border_1()
                            .border_color(rgb(t.surface)),
                    )
                });
            div()
                .id(("day", i))
                .h(px(22.))
                .flex()
                .items_center()
                .justify_between()
                .on_hover(move |over, w, _| {
                    if *over {
                        page.chart.day.set(Some(i))
                    } else if page.chart.day.get() == Some(i) {
                        page.chart.day.take();
                    }
                    w.refresh()
                })
                .child(div().w(px(44.)).truncate().child(label))
                .child(symbol(&d.text, false, 16.))
                .child(
                    div()
                        .w(px(32.))
                        .text_right()
                        .text_color(rgb(t.secondary))
                        .child(format!("{}°", d.low)),
                )
                .child(track)
                .child(div().w(px(32.)).text_right().child(format!("{}°", d.high)))
        }));
        body
    }
}
