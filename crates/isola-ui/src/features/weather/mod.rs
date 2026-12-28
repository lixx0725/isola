//! 天气只消费快照。主岛读数、短预览与固定高度详情共享同一优先级。
use crate::*;
use gpui::{Div, PathBuilder, canvas, point};
use isola_core::{policy::Privacy, weather::Forecast};

/// 警示三角沿用发布方颜色，不改变整座岛的背景。
fn triangle(color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            let p = |x, y| point(b.origin.x + px(x), b.origin.y + px(y));
            let mut path = PathBuilder::stroke(px(1.35));
            path.move_to(p(8., 1.5));
            for (x, y) in [(15., 14.), (1., 14.), (8., 1.5)] {
                path.line_to(p(x, y));
            }
            path.move_to(p(8., 6.));
            path.line_to(p(8., 10.));
            path.move_to(p(8., 11.));
            path.line_to(p(8., 12.));
            if let Ok(path) = path.build() {
                w.paint_path(path, rgb(color))
            }
        },
    )
    .size(px(16.))
}
mod chart;
mod icon;
use icon::symbol;
/// 辅助文字沿用时间页的中性灰。
const DIM: u32 = 0xa4a4ac;
fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}
impl Island {
    /// 没有地点时不占据常驻槽位。
    pub(crate) fn weather_visible(&self) -> bool {
        let p = &self.prefs.weather;
        p.enabled && p.visible && !p.location.is_empty()
    }
    /// 丢弃旧地点的迟到响应。提示让位于用户操作、临时隐私和闹钟。
    pub fn apply_weather(&mut self, mut f: Forecast, notify: bool, cx: &mut Context<Self>) {
        let p = &self.prefs.weather;
        if !p.enabled || p.location != f.location {
            return;
        }
        f.restrict(p);
        if self.weather.condition != f.condition
            || self.weather.night != f.night
            || self.weather.samples != f.samples
        {
            self.weather_old = Some(std::mem::take(&mut self.weather));
            self.weather_motion = Motion::new(0., FEEDBACK);
            self.weather_motion.target(1., Instant::now());
            if self.reduced || self.quiet {
                self.weather_motion.finish()
            }
            self.weather_point = None;
        }
        self.weather = f;
        if notify
            && (if self.weather.primary(now()).is_some() {
                p.alert.enabled && p.alert.notify
            } else {
                p.precipitation.enabled
                    && p.precipitation.notify
                    && self
                        .weather
                        .upcoming(now(), p.precipitation.advance_minutes)
                        .is_some()
            })
            && self.weather_visible()
            && self.allows(Surface::Banner)
            && !self.preview
            && self.preview_wait.is_none()
            && self.interaction.focus.is_none()
            && self.privacy() != Privacy::Strict
            && !(self.read_quiet)()
        {
            self.quick_page = Weather;
            self.preview = true;
            self.preview_wait = Some(cx.spawn(async move |view, cx| {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let _ = view.update(cx, |this, cx| {
                    if this.quick_page == Weather
                        && !this.over_quick
                        && !this.hover_target.contains(Weather)
                    {
                        this.hide_preview();
                        cx.notify();
                    }
                });
            }));
        }
        cx.notify()
    }
    /// 高等级预警也保持读数原宽。
    pub(crate) fn weather_readout(&self) -> Div {
        let f = &self.weather;
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(theme::text(13.));
        row = if let Some(w) = f.primary(now()) {
            row.child(triangle(w.color))
        } else {
            let k = self.weather_motion.sample(Instant::now()).clamp(0., 1.);
            let mut glyph = div().relative().flex_none().size(px(18.));
            if let Some(old) = &self.weather_old
                && k < 1.
            {
                glyph = glyph.child(
                    symbol(&old.condition, old.night, 18.)
                        .absolute()
                        .opacity(1. - k),
                )
            }
            row.child(glyph.child(symbol(&f.condition, f.night, 18.).absolute().opacity(k)))
        };
        row.opacity(if f.cached(now()) { 0.72 } else { 1. }).child(
            f.temperature
                .map_or_else(|| "–°".into(), |t| format!("{t}°")),
        )
    }
    /// 主动提醒和悬停只显示一条最相关的信息。
    pub(crate) fn weather_preview(&self) -> Div {
        let f = &self.weather;
        let mut line = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .max_w(px(198.))
            .text_size(theme::text(12.));
        if let Some(w) = f.primary(now()) {
            line = line.child(triangle(w.color))
        }
        line.child(div().truncate().child(f.summary(now())))
    }
    /// 固定头尾，仅内容滚动，完整保留预警发布方和数据署名。
    pub(crate) fn weather_face(&self, cx: &mut Context<Self>) -> Div {
        let f = &self.weather;
        let t = now();
        let private = self.privacy() == Privacy::Strict;
        let city = if private || f.name.is_empty() {
            "天气".to_owned()
        } else {
            f.name.clone()
        };
        let stamp = if f.observed > 0 {
            chart::time(f.observed)
        } else if f.stale {
            "更新失败".into()
        } else {
            "刷新".into()
        };
        let warning = f.primary(t);
        let tab = if self.weather_tab == 3 && warning.is_none() {
            0
        } else {
            self.weather_tab
        };
        let dim = rgb(0xa4a4ac);
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(30.))
            .flex_none()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .min_w_0()
                    .child(div().truncate().text_size(theme::text(14.)).child(city))
                    .when_some(warning, |d, w| {
                        d.child(
                            div()
                                .id("weather-warning")
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .text_size(theme::text(11.))
                                .text_color(rgb(w.color))
                                .child(triangle(w.color))
                                .child("预警")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.weather_tab = 3;
                                    cx.notify()
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .id("weather-update")
                    .cursor_pointer()
                    .px(px(7.))
                    .py(px(3.))
                    .rounded_full()
                    .text_color(dim)
                    .text_size(theme::text(11.))
                    .hover(|s| s.bg(rgba(0xffffff12)))
                    .child(format!(
                        "{}{stamp}  ↻",
                        if f.cached(t) && f.observed > 0 {
                            "缓存 "
                        } else {
                            ""
                        }
                    ))
                    .on_click(cx.listener(|this, _, _, _| (this.refresh_weather)(true))),
            );
        let mut body = div()
            .id(("weather-content", tab))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .text_size(theme::text(12.))
            .line_height(px(21.));
        match tab {
            0 => {
                let mut meta = vec![];
                if let Some(v) = f.feels {
                    meta.push(format!("体感 {v}°"))
                }
                if let Some(day) = f.days.first() {
                    meta.push(format!("{}° – {}°", day.low, day.high))
                }
                body = body
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .h(px(65.))
                            .child(symbol(&f.condition, f.night, 40.))
                            .child(
                                div()
                                    .text_size(theme::text(32.))
                                    .line_height(px(44.))
                                    .child(
                                        f.temperature
                                            .map_or_else(|| "–°".into(), |v| format!("{v}°")),
                                    ),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .child(div().truncate().child(if f.temperature.is_none() {
                                        "天气暂不可用".into()
                                    } else {
                                        f.condition.clone()
                                    }))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(theme::text(11.))
                                            .text_color(dim)
                                            .child(meta.join("　")),
                                    ),
                            ),
                    )
                    .child(self.trend(t, cx));
            }
            1 => body = body.child(self.outlook()),
            2 => {
                let mut rows = Vec::new();
                if let Some(v) = f.feels {
                    rows.push(("体感温度", format!("{v}°")))
                }
                if let Some(v) = f.humidity {
                    rows.push(("相对湿度", format!("{v}%")))
                }
                if !f.wind.is_empty() {
                    rows.push(("风力", f.wind.clone()))
                }
                if let Some(n) = f.intensity.filter(|n| *n > 0.) {
                    rows.push(("当前降水强度", format!("{n:.2} mm/h")))
                }
                if let Some(n) = f.amount.filter(|n| *n > 0.) {
                    rows.push(("近一小时降水量", format!("{n:.2} mm")))
                }
                if rows.is_empty() {
                    body = body.child("暂无实况数据")
                }
                body = body.children(rows.into_iter().map(|(label, value)| {
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .h(px(27.))
                        .child(div().text_color(dim).child(label))
                        .child(value)
                }));
            }
            _ => {
                if private {
                    body = body.child(f.primary(t).map_or("暂无预警", |_| "气象预警"))
                } else if f.primary(t).is_none() {
                    body = body.child("暂无预警")
                } else {
                    for w in f.alerts.iter().filter(|w| w.expires > t) {
                        body = body
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(triangle(w.color))
                                    .child(w.title.clone()),
                            )
                            .child(div().text_color(dim).pb(px(8.)).child(w.detail.clone()))
                    }
                }
            }
        }
        let mut credits = vec!["和风天气"];
        for s in f.credits.iter().flatten() {
            if !credits.contains(&s.as_str()) {
                credits.push(s)
            }
        }
        body = body.child(
            div()
                .pt(px(7.))
                .text_size(theme::text(10.))
                .text_color(dim)
                .child(credits.join(" · ")),
        );
        let tabs = div()
            .flex()
            .flex_none()
            .h(px(32.))
            .border_t_1()
            .border_color(rgb(0x28282b))
            .children(
                ["实况", "预报", "详情"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, title)| {
                        div()
                            .id(("weather-tab", i))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_1()
                            .cursor_pointer()
                            .text_size(theme::text(12.))
                            .text_color(if i == tab { rgb(0xffffff) } else { dim })
                            .hover(|s| s.text_color(rgb(0xffffff)))
                            .when(i == tab, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .w(px(20.))
                                        .h(px(1.5))
                                        .rounded_full()
                                        .bg(rgb(0xffffff)),
                                )
                            })
                            .child(title)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.weather_tab = i;
                                this.weather_point = None;
                                cx.notify()
                            }))
                    }),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(19.))
            .pt(px(10.))
            .pb(px(6.))
            .child(head)
            .child(body)
            .child(tabs)
    }
}
