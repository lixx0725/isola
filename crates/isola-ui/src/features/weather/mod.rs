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
        self.weather.simulated || (p.enabled && p.visible && !p.location.is_empty())
    }
    /// 丢弃旧地点的迟到响应。提示让位于用户操作、临时隐私和闹钟。
    pub fn apply_weather(&mut self, mut f: Forecast, notify: bool, cx: &mut Context<Self>) {
        let p = &self.prefs.weather;
        if self.weather.simulated && !f.simulated && (!p.enabled || p.location != f.location) {
            self.weather = Default::default();
            self.clear_hover(Weather);
            if self.quick_page == Weather {
                self.hide_preview();
            }
            if self.interaction.page == Weather {
                self.close(cx);
            }
            cx.notify();
            return;
        }
        if !f.simulated && (!p.enabled || p.location != f.location) {
            return;
        }
        if self.weather.simulated != f.simulated && self.quick_page == Weather {
            self.hide_preview();
        }
        let p = &self.prefs.weather;
        if !f.simulated {
            f.restrict(p);
        }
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
            && self.prefs.notification.enabled
            && (self.weather.simulated
                || if self.weather.primary(now()).is_some() {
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
        {
            let (kind, priority) = self.weather.primary(now()).map_or(
                (p.precipitation.motion, Priority::Gentle),
                |w| {
                    (
                        p.alert.motion,
                        if w.rank >= 3 {
                            Priority::Important
                        } else {
                            Priority::Normal
                        },
                    )
                },
            );
            self.banner(Weather, kind, priority, cx);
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
        if f.simulated {
            row = row.child(
                div()
                    .text_size(theme::text(10.))
                    .text_color(rgb(0xffc47e))
                    .child("试"),
            )
        }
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
    /// 预警优先。位置只在允许显示地名时出现在预览中。
    pub(crate) fn weather_preview(&self) -> Div {
        let f = &self.weather;
        let t = now();
        let private = self.privacy() == Privacy::Strict;
        let mut top = div().flex().gap(px(6.)).items_center().truncate();
        if f.simulated {
            top = top.child("模拟");
        }
        if !private {
            top = top.child(div().truncate().child(f.name.clone()));
        }
        let extra = if let Some(w) = f.primary(t) {
            top = top.child(triangle(w.color)).child(
                div()
                    .truncate()
                    .text_color(rgb(w.color))
                    .child(w.title.clone()),
            );
            format!(
                "{}{} 到期",
                w.issued
                    .map_or(String::new(), |s| format!("{} 发布　", chart::time(s))),
                chart::time(w.expires)
            )
        } else {
            let text = if f.wet || f.upcoming(t, 60).is_some() || f.temperature.is_none() {
                f.summary(t)
            } else {
                format!("{}　{}", f.condition, range(f))
            };
            top = top.child(div().truncate().child(text));
            readings(f, true)
        };
        div()
            .w(px(212.))
            .line_height(px(20.))
            .text_size(theme::text(12.))
            .child(top)
            .child(
                div()
                    .text_size(theme::text(10.5))
                    .text_color(rgb(DIM))
                    .truncate()
                    .child(extra),
            )
    }
}
mod panel;
/// 非常驻二级信息，关闭后回到原标签页。
#[derive(Clone, Copy)]
pub(crate) enum Info {
    /// 仍然有效的所有预警原文。
    Warnings,
    /// 供应商署名和许可。
    Sources,
}
fn range(f: &Forecast) -> String {
    f.days
        .first()
        .map_or(String::new(), |d| format!("{}° – {}°", d.low, d.high))
}
/// 预览中空气质量替换湿度，详情中保留两者。
fn readings(f: &Forecast, short: bool) -> String {
    let mut row = vec![];
    if let Some(n) = f.feels {
        row.push(format!("体感 {n}°"))
    }
    if (!short || f.air.is_none())
        && let Some(n) = f.humidity
    {
        row.push(format!("湿度 {n}%"))
    }
    if !f.wind.is_empty() {
        row.push(f.wind.clone())
    }
    if let Some(a) = &f.air {
        row.push(a.clone())
    }
    row.join("　")
}
