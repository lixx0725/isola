//! 天气面板与临时信息页。头尾固定，仅预警原文与来源允许滚动。
use super::*;
impl Island {
    /// 主读数与辅助指标分层，降水时保留累计量与强度。
    fn current(&self, t: i64, cx: &mut Context<Self>) -> Div {
        let f = &self.weather;
        let temperature = f
            .temperature
            .map_or_else(|| "–°".into(), |v| format!("{v}°"));
        let mut rain = vec![];
        if let Some(n) = f.intensity.filter(|n| *n > 0.) {
            rain.push(format!("{n:.1} mm/h"))
        }
        if let Some(n) = f.amount.filter(|n| *n > 0.) {
            rain.push(format!("近1h {n:.1} mm"))
        }
        div()
            .child(
                div()
                    .h(px(56.))
                    .flex()
                    .gap(px(9.))
                    .items_center()
                    .child(symbol(&f.condition, f.night, 36.))
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::text(29.))
                            .line_height(px(40.))
                            .child(temperature),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .line_height(px(18.))
                            .child(div().truncate().child(if f.temperature.is_none() {
                                "天气暂不可用".into()
                            } else {
                                format!("{}  {}", f.condition, range(f))
                            }))
                            .child(
                                div()
                                    .truncate()
                                    .text_color(rgb(DIM))
                                    .text_size(theme::text(10.))
                                    .child(rain.join("  ")),
                            ),
                    ),
            )
            .child(
                div()
                    .h(px(25.))
                    .text_color(rgb(0xc5c5cb))
                    .text_size(theme::text(10.5))
                    .truncate()
                    .child(readings(f, false)),
            )
            .child(self.trend(t, cx))
    }
    /// 标题、操作区、底栏的位置在切页时保持不动。
    pub(crate) fn weather_face(&self, cx: &mut Context<Self>) -> Div {
        let f = &self.weather;
        let t = now();
        let frame = Instant::now();
        let private = self.privacy() == Privacy::Strict;
        let city = if private || f.name.is_empty() {
            "天气"
        } else {
            &f.name
        };
        let stamp = if f.observed > 0 {
            format!(
                "{}{}",
                if f.cached(t) { "缓存 " } else { "" },
                chart::time(f.observed)
            )
        } else if f.stale {
            "刷新失败".into()
        } else {
            "".into()
        };
        let mut head = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(27.))
            .text_size(theme::text(10.5));
        if self.weather_info.is_some() {
            head = head.child(
                div()
                    .id("weather-back")
                    .cursor_pointer()
                    .text_size(theme::text(13.))
                    .child("‹ 返回")
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.weather_info = None;
                        cx.notify()
                    })),
            );
        } else {
            head = head
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(theme::text(14.))
                        .child(city.to_owned()),
                )
                .when_some(f.primary(t), |d, w| {
                    d.child(
                        div()
                            .id("warnings")
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .text_color(rgb(w.color))
                            .child(triangle(w.color))
                            .child(format!(
                                "{}",
                                f.alerts.iter().filter(|w| w.expires > t).count()
                            ))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.weather_info = Some(Info::Warnings);
                                cx.notify()
                            })),
                    )
                });
        }
        head = head
            .child(div().flex_1())
            .child(
                div()
                    .id("source")
                    .text_color(rgb(DIM))
                    .cursor_pointer()
                    .child(if f.simulated {
                        "模拟数据"
                    } else {
                        "和风天气"
                    })
                    .hover(|s| s.text_color(rgb(0xffffff)))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.weather_info = Some(Info::Sources);
                        cx.notify()
                    })),
            )
            .child(div().text_color(rgb(DIM)).child(stamp))
            .child(
                div()
                    .id("refresh")
                    .size(px(24.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(0xffffff12)))
                    .active(|s| s.opacity(0.65))
                    .child(refresh_icon(self.spinning.map_or(1., |s| {
                        (frame.saturating_duration_since(s).as_secs_f32() / 0.6).min(1.)
                    })))
                    .on_click(cx.listener(|s, _, _, cx| {
                        if !s.reduced && !s.quiet {
                            s.spinning = Some(Instant::now())
                        }
                        (s.refresh_weather)(true);
                        cx.notify()
                    })),
            );
        let mut body = div()
            .relative()
            .h(px(151.))
            .overflow_hidden()
            .text_size(theme::text(12.))
            .line_height(px(18.));
        if let Some(info) = self.weather_info {
            let mut list = div()
                .id("weather-info")
                .size_full()
                .overflow_y_scroll()
                .text_size(theme::text(11.));
            match info {
                Info::Warnings if private => list = list.child("气象预警 · 隐私模式"),
                Info::Warnings => {
                    if f.primary(t).is_none() {
                        list = list.child("暂无有效预警")
                    }
                    for w in f.alerts.iter().filter(|w| w.expires > t) {
                        list = list
                            .child(div().text_color(rgb(w.color)).child(w.title.clone()))
                            .child(div().text_color(rgb(DIM)).child(format!(
                                "{}{} 到期",
                                w.issued.map_or(String::new(), |s| format!(
                                    "{} 发布　",
                                    chart::time(s)
                                )),
                                chart::time(w.expires)
                            )))
                            .child(div().pb(px(9.)).child(w.detail.clone()));
                    }
                }
                Info::Sources => {
                    if f.simulated {
                        list = list.child("本地模拟 · 非真实天气");
                    }
                    let mut seen = std::collections::BTreeSet::new();
                    for s in f
                        .credits
                        .iter()
                        .flatten()
                        .filter(|s| seen.insert(s.as_str()))
                    {
                        list = list.child(div().pb(px(4.)).child(s.clone()));
                    }
                    if !f.simulated {
                        list = list.child(
                            div()
                                .id("provider")
                                .cursor_pointer()
                                .text_color(rgb(0x8bc4fa))
                                .child("和风天气 · 数据来源 ↗")
                                .on_click(|_, _, cx| {
                                    cx.open_url("https://developer.qweather.com/attribution.html")
                                }),
                        );
                    }
                }
            }
            body = body.child(list)
        } else {
            for i in 0..2 {
                let alpha = self.weather_tabs.opacity[i].sample(frame);
                if alpha <= 0. {
                    continue;
                }
                body = body.child(
                    div()
                        .absolute()
                        .size_full()
                        .top_0()
                        .left(px(self.weather_tabs.offset[i].sample(frame)))
                        .opacity(alpha)
                        .child(if i == 0 {
                            self.current(t, cx)
                        } else {
                            self.outlook(cx)
                        })
                        .when(i != self.weather_tab, |d| {
                            d.child(div().absolute().size_full().top_0().left_0().occlude())
                        }),
                );
            }
        }
        div()
            .relative()
            .size_full()
            .pt(px(10.))
            .px(px(18.))
            .child(head)
            .child(body)
            .child(self.footer(frame, cx))
    }
}
/// 刷新符号按画布原点旋转，外层热区不动。
fn refresh_icon(k: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            let p = |angle: f32, r: f32| {
                let a = angle + std::f32::consts::TAU * k;
                point(
                    b.origin.x + px(7. + a.cos() * r),
                    b.origin.y + px(7. + a.sin() * r),
                )
            };
            let mut path = PathBuilder::stroke(px(1.3));
            path.move_to(p(0.2, 5.));
            for n in 1..=28 {
                path.line_to(p(0.2 + n as f32 * 0.18, 5.))
            }
            path.line_to(p(4.75, 6.6));
            path.move_to(p(5.24, 5.));
            path.line_to(p(4.9, 2.6));
            if let Ok(path) = path.build() {
                w.paint_path(path, rgb(0xc4c4ca))
            }
        },
    )
    .size(px(14.))
}
