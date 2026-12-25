//! 主岛的两个时间组件共用布局与单调时间，动画直接指向最终尺寸。
use super::*;

/// 退场时仍可绘制原来的读数，避免先消失再缩小主岛。
#[derive(Default)]
pub(super) struct Snapshot {
    /// 向上取整的剩余秒数。
    seconds: u32,
    /// 暂停时降低亮度。
    paused: bool,
    /// 完成后经过的秒数。
    age: Option<f32>,
}
/// 把透明度写入八位颜色通道。
fn alpha(v: f32) -> u32 {
    (v.clamp(0., 1.) * 255.).round() as u32
}

impl Island {
    /// 退出任一聚焦直接按当下内容选择宽度。完成态保留同样的占位。
    pub(super) fn update_bar(&mut self, now: Instant) {
        if let Some(t) = self.timer {
            let age = t.elapsed_since_end(now).map(|d| d.as_secs_f32());
            self.snapshot = Snapshot {
                seconds: t.seconds(now),
                paused: t.paused(),
                age,
            };
            if let Some(age) = age {
                self.hide_preview();
                if age >= 3. && !self.over_timer {
                    self.finish();
                }
            }
        }
        let focus = self.interaction.focus;
        self.zoom
            .transition(if focus.is_some() { 1. } else { 0. }, now, 360);
        let [clock, timer] = motion::widths(
            self.prefs.milliseconds,
            focus == Some(Clock),
            focus == Some(Countdown),
            self.timer.map(|_| self.snapshot.seconds),
        );
        self.widths[0].target(clock, now);
        self.widths[1].target(timer, now);
    }

    /// 倒计时优先使用边缘。没有任务时，时钟聚焦显示分钟进度。
    fn rim(&self, now: Instant, second: i8) -> impl IntoElement {
        let zoom = self.zoom.sample(now);
        let mut layer = div().absolute().top_0().left_0().size_full();
        if let Some(t) = self.timer {
            if let Some(age) = self.snapshot.age {
                if self.interaction.focus == Some(Countdown) {
                    let k = (age / 0.18).min(1.);
                    let blend = |a: f32, b: f32| (a + (b - a) * k) as u32;
                    let color = blend(255., 121.) << 24
                        | blend(165., 223.) << 16
                        | blend(45., 189.) << 8
                        | 255;
                    layer = layer.child(surface::progress(1., color, 1.65));
                }
            } else {
                let color = if t.paused() {
                    0xffaf4770
                } else if self.snapshot.seconds <= 10 {
                    0xffba57ff
                } else {
                    0xffa32bed
                };
                layer = layer.child(surface::progress(t.fraction(now), color, 1.6));
            }
        } else if zoom > 0. && self.widths[1].sample(now) < 1. {
            layer = layer.child(surface::progress(
                f32::from(second) / 60.,
                0xffffff00 | alpha(zoom * 0.44),
                1.,
            ));
        }
        layer
    }
    /// 共享热区随组件宽度收放，文字与高亮始终同心。
    fn slot(
        &self,
        page: Page,
        w: f32,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let (id, motion) = match page {
            Clock => ("clock", &self.highlight),
            Countdown => ("countdown", &self.timer_light),
        };
        let light = if self.interaction.expanded && self.interaction.page == page {
            0.055
        } else {
            motion.sample(now)
        };
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(w))
            .h_full()
            .overflow_hidden()
            .opacity((w / 75.).min(1.))
            .cursor_pointer()
            .whitespace_nowrap()
            .child(
                div()
                    .absolute()
                    .w(px((w - 14.).max(0.)))
                    .h(px(27. + self.zoom.sample(now) * 3.))
                    .rounded_full()
                    .bg(rgba(0xffffff00 | alpha(light))),
            )
            .on_hover(cx.listener(move |this, inside: &bool, _, cx| this.hover(page, *inside, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, _| {
                    if e.click_count.is_multiple_of(2) && this.last == Some(page) {
                        this.single = None;
                    }
                    this.hide_preview();
                }),
            )
            .on_click(cx.listener(move |this, e, window, cx| this.click(page, e, window, cx)))
    }
    /// 先淡出读数，再显现勾线与文字。普通模式只改变局部颜色。
    fn timer_label(&self, zoom: f32) -> impl IntoElement {
        let age = self.snapshot.age.unwrap_or(0.);
        let done = ((age - 0.16) / 0.24).clamp(0., 1.);
        let size = 13. + zoom * 7.;
        let color = if self.snapshot.paused {
            0xb8b8be
        } else if zoom > 0.5 {
            0xf9f9fb
        } else {
            0xffad37
        };
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(76. + 30. * zoom))
            .h(px(27.))
            .when(done < 1., |d| {
                d.child(
                    div()
                        .text_size(px(size))
                        .line_height(px(size + 5.))
                        .text_color(rgb(color))
                        .opacity((1. - age / 0.18).max(0.))
                        .child(isola_core::countdown::display(self.snapshot.seconds)),
                )
            })
            .when(done > 0., |d| {
                d.child(
                    div()
                        .absolute()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(6.))
                        .rounded_full()
                        .h(px(27.))
                        .w(px(76. + 26. * zoom))
                        .bg(rgba(0x61deb000 | alpha(zoom * 0.17)))
                        .opacity(done)
                        .text_color(rgb(0x79dfbd))
                        .text_size(px(12. + 3. * zoom))
                        .child(
                            div()
                                .size(px(14.))
                                .border_1()
                                .border_color(rgb(0x79dfbd))
                                .rounded_full()
                                .child(surface::check(done)),
                        )
                        .child("已完成"),
                )
            })
    }
    /// 主体聚焦时仅留一个读数，不在边缘额外放置退出键。
    pub(super) fn bar(
        &self,
        now: Instant,
        local: &jiff::ZonedDateTime,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let [cw, tw] = self.widths.each_ref().map(|m| m.sample(now));
        let zoom = self.zoom.sample(now);
        let size = 15. + 4. * zoom;
        let precision = self.precision.sample(now);
        div()
            .id("island")
            .absolute()
            .flex()
            .items_center()
            .top(px(PAD))
            .left(px((WIDTH - width) / 2.))
            .w(px(width))
            .h(px(height))
            .rounded_full()
            .child(surface::capsule())
            .child(self.rim(now, local.second()))
            .when(cw > 0., |d| {
                d.child(
                    self.slot(Clock, cw, now, cx)
                        .text_size(px(size))
                        .line_height(px(size + 5.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(div().flex_none().child(clock_text(local.time(), false)))
                        .when(precision > 0., |b| {
                            b.child(
                                div()
                                    .flex_none()
                                    .w(px(precision * size * 2.4))
                                    .overflow_hidden()
                                    .opacity(precision)
                                    .child(format!(".{:03}", local.millisecond())),
                            )
                        }),
                )
            })
            .when(tw > 0., |d| {
                d.child(
                    self.slot(Countdown, tw, now, cx)
                        .child(self.timer_label(zoom)),
                )
            })
    }
}
