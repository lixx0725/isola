//! 主岛的可见组件共用布局与单调时间，动画直接指向最终尺寸。
use crate::*;

/// 退场时仍可绘制原来的读数，避免先消失再缩小主岛。
#[derive(Default)]
pub(crate) struct Snapshot {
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
    pub(crate) fn update_bar(&mut self, now: Instant, wall: i64) {
        use isola_core::presentation::Presence;
        let mut advance = false;
        if self.alarms.sampled != Some(wall) {
            self.alarms.sampled = Some(wall);
            self.alarms.upcoming = isola_core::reminder::upcoming(
                &self.alarms.rows,
                &self.alarms.deferred,
                wall,
                self.prefs.time.alarm.lead_seconds(),
                self.privacy(),
            );
            self.alarms.count = if self.alert.compact {
                1
            } else {
                self.alarms.upcoming.len()
            };
            if self.alarms.count == 0 {
                self.bell_state = None;
            }
            if self.alert.compact {
                self.alarms.caption.clear();
                self.alarms.imminent = true;
            } else if let Some(first) = self.alarms.upcoming.first() {
                self.alarms.caption = if first.seconds <= 10 {
                    format!("{}s", first.seconds)
                } else {
                    first.time.clone()
                };
                self.alarms.imminent = first.seconds <= 60;
                if self.bell_state.as_ref().is_none_or(|(time, remain)| {
                    *time != first.time || *remain > 10 && first.seconds <= 10
                }) {
                    advance = true;
                }
                self.bell_state = Some((first.time.clone(), first.seconds));
            } else if self.quick_page == Alarm {
                self.hide_preview();
                self.clear_hover(Alarm);
            }
        }
        if advance {
            self.emphasize(
                Alarm,
                self.prefs.time.alarm.preview_motion,
                Priority::Gentle,
            );
        }
        if let Some(t) = self.timer {
            let age = self
                .completed
                .and_then(|end| now.checked_duration_since(end))
                .or_else(|| t.elapsed_since_end(now))
                .map(|d| d.as_secs_f32());
            self.snapshot = Snapshot {
                seconds: t.seconds(now),
                paused: t.paused(),
                age,
            };
        }
        let focus = self.interaction.focus;
        self.presence = Presence {
            upcoming: self.alarms.count,
            watch: self.watch.active(),
            timer: self.timer.is_some(),
        };
        self.zoom
            .transition(if focus.is_some() { 1. } else { 0. }, now, 360);
        let [clock, timer] = motion::widths(
            self.prefs.time.clock.milliseconds,
            focus == Some(Clock),
            focus == Some(Countdown),
            self.presence
                .visible(Countdown, focus)
                .then_some(self.snapshot.seconds),
        );
        if self.watch.active() {
            self.watch_time = self.watch.elapsed(now);
        }
        let len = self.presence.visible(Watch, focus).then(|| {
            let hours = self.watch_time.as_secs() / 3600;
            if hours == 0 {
                8
            } else {
                9 + (hours.ilog10() as usize + 1).max(2)
            }
        });
        let [a, b, c] = motion::combined([clock, timer], len, focus == Some(Watch));
        let a = if self.clock_visible() { a } else { 0. };
        let alarm_width = if self.alert.compact && focus.is_none() {
            38.
        } else if self.presence.visible(Alarm, focus) {
            76.
        } else {
            0.
        };
        let targets = WIDGETS.each_ref().map(|item| match item.page {
            Calendar if self.calendar_visible() && focus.is_none() => {
                motion::date_width(a + b + c + alarm_width)
            }
            Calendar => 0.,
            Weather => {
                if self.weather_visible() && focus.is_none() {
                    if self.weather.simulated { 80. } else { 68. }
                } else {
                    0.
                }
            }
            Clock if focus.is_none() && self.calendar_visible() && b + c == 0. => (a - 14.).max(0.),
            Clock => a,
            Countdown => b,
            Watch => c,
            Alarm => alarm_width,
        });
        if self.reduced {
            self.zoom.finish();
        }
        for (m, w) in self.widths.iter_mut().zip(targets) {
            m.target(w, now);
            if self.reduced {
                m.finish()
            }
        }
    }

    /// 聚焦项独占边缘，普通模式先显示倒计时，再显示秒表。
    fn rim(&self, now: Instant, second: i8) -> impl IntoElement {
        let zoom = self.zoom.sample(now);
        let mut layer = div().absolute().top_0().left_0().size_full();
        let owner = isola_core::interaction::edge(
            self.interaction.focus,
            self.timer.is_some() && self.snapshot.age.is_none(),
            self.watch.active(),
        );
        // 另一个组件聚焦时，倒计时完成仅在左侧留白中画勾，不改变读数和轮廓。
        if self.allows(Surface::Inline)
            && self.timer.is_some()
            && let Some(age) = self.snapshot.age
            && matches!(owner, Some(Clock | Watch))
            && self.interaction.focus == owner
        {
            let k = (age / 0.28).min(1.);
            layer = layer.child(
                div()
                    .absolute()
                    .left(px(4.))
                    .top(px(14.5))
                    .opacity(
                        k * ((self.prefs.time.timer.hold().as_secs_f32() - age) / 0.22)
                            .clamp(0., 1.),
                    )
                    .child(surface::check(k)),
            );
        }
        if owner.is_none()
            && self.effects_allowed()
            && self.prefs.calendar.motion != isola_core::reminder::Effect::Off
            && let Some(t) = self.calendar.glow(now)
        {
            layer = layer.child(surface::arc(
                t,
                0.24,
                0xffcc8000 | alpha((t * std::f32::consts::PI).sin() * 0.8),
                1.2,
            ));
        }
        if owner == Some(Watch) {
            let secs = if self.reduced {
                self.watch_time.as_secs() as f64
            } else {
                self.watch_time.as_secs_f64()
            };
            let f = (secs % 60.) as f32 / 60.;
            let color = if self.watch.running() {
                0x67dbabf0
            } else {
                0x71d6ab70
            };
            return layer.child(surface::progress(f, color, 1.5));
        }
        if owner == Some(Countdown)
            && let Some(t) = self.timer
        {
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
                let mut fraction = t.fraction(now);
                if self.reduced && fraction > 0. {
                    fraction *= t.seconds(now) as f32 / t.remaining(now).as_secs_f32();
                }
                layer = layer.child(surface::progress(fraction.min(1.), color, 1.6));
            }
        } else if owner == Some(Clock) && zoom > 0. {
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
        let id = page.widget().key;
        let motion = &self.lights[page.index()];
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
            .opacity(
                (w / if page == Alarm && self.alert.compact {
                    38.
                } else {
                    75.
                })
                .min(1.),
            )
            .cursor_pointer()
            .whitespace_nowrap()
            .child(
                div()
                    .absolute()
                    .w(px((w - 14.).max(0.)))
                    .h(px(27. + self.zoom.sample(now) * 3.))
                    .rounded_full()
                    .bg(rgba(if page == Alarm && self.alarms.imminent {
                        0xffac3700 | alpha(0.09 + light)
                    } else {
                        0xffffff00 | alpha(light)
                    })),
            )
            .on_hover(cx.listener(move |this, inside: &bool, _, cx| this.hover(page, *inside, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, _| {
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
                        .text_size(crate::theme::text(size))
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
                        .text_size(crate::theme::text(12. + 3. * zoom))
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
    pub(crate) fn bar(
        &self,
        now: Instant,
        local: &jiff::ZonedDateTime,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ww = self.widths[Weather.index()].sample(now);
        let dw = self.widths[Calendar.index()].sample(now);
        let [cw, tw, sw, aw] =
            [Clock, Countdown, Watch, Alarm].map(|p| self.widths[p.index()].sample(now));
        let zoom = self.zoom.sample(now);
        // 极端字号下优先保留完整毫秒位，过渡退场仍由裁剪控制。
        let digits = if self.prefs.time.clock.milliseconds {
            12.
        } else {
            8.
        };
        let size = (15. + 4. * zoom)
            .min((cw.max(88.) - 8.) / (digits * 0.6 * self.prefs.appearance.font_scale));
        let precision = self.precision.sample(now);
        let blend = self.alert.blend.sample(now);
        let shell = div()
            .id("island")
            .absolute()
            .flex()
            .items_center()
            .top(px(PAD))
            .left(px((WIDTH - width) / 2.))
            .w(px(width))
            .h(px(height))
            .rounded_full()
            .child(surface::capsule());
        if blend >= 1. {
            return shell.child(self.alert_face(now, blend, cx));
        }
        let mut content = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .opacity((1. - blend * 2.).max(0.))
            .child(self.rim(now, local.second()));
        for page in &self.order.bar {
            content = match page {
                Clock => content.when(cw > 0., |d| {
                    d.child(
                        self.slot(Clock, cw, now, cx)
                            .text_size(crate::theme::text(size))
                            .line_height(px(size + 5.))
                            .font_weight(FontWeight(self.prefs.appearance.font_weight as f32))
                            .child(div().flex_none().child(clock_text(local.time(), false)))
                            .when(precision > 0., |b| {
                                b.child(
                                    div()
                                        .flex_none()
                                        .w(crate::theme::text(precision * size * 2.4))
                                        .overflow_hidden()
                                        .opacity(precision)
                                        .child(format!(".{:03}", local.millisecond())),
                                )
                            }),
                    )
                }),
                Countdown => content.when(tw > 0., |d| {
                    d.child(
                        self.slot(Countdown, tw, now, cx)
                            .child(self.accent(Countdown, now).child(self.timer_label(zoom))),
                    )
                }),
                Watch => content.when(sw > 0., |d| {
                    let text = isola_core::stopwatch::display(self.watch_time);
                    let size =
                        (13. + 6. * zoom).min((sw - 12.).max(60.) / (text.len() as f32 * 0.6));
                    d.child(
                        self.slot(Watch, sw, now, cx)
                            .text_size(crate::theme::text(size))
                            .line_height(px(size + 5.))
                            .text_color(rgb(if !self.watch.running() {
                                0xb8b8be
                            } else if zoom > 0.5 {
                                0xf9f9fb
                            } else {
                                0x70dfad
                            }))
                            .child(div().flex_none().child(text)),
                    )
                }),
                Weather => content.when(ww > 0., |d| {
                    d.child(
                        self.slot(Weather, ww, now, cx)
                            .child(self.accent(Weather, now).child(self.weather_readout())),
                    )
                }),
                Calendar => content.when(dw > 0., |d| {
                    d.child(
                        self.slot(Calendar, dw, now, cx)
                            .child(self.accent(Calendar, now).child(self.date_readout(dw))),
                    )
                }),
                Alarm => content.when(aw > 0., |d| {
                    d.child(
                        self.slot(Alarm, aw, now, cx)
                            .gap(px(5.))
                            .text_size(crate::theme::text(12.))
                            .rounded_full()
                            .text_color(rgb(if self.alarms.imminent {
                                0xffce80
                            } else {
                                0xffb448
                            }))
                            .child(
                                self.accent(Alarm, now)
                                    .child(surface::bell(self.feedback(Alarm, now).2)),
                            )
                            .when(!self.alert.compact, |d| {
                                d.child(self.alarms.caption.clone())
                            }),
                    )
                }),
            };
        }
        shell
            .child(content)
            .when(blend > 0. || self.alert.active(), |d| {
                d.child(self.alert_face(now, blend, cx))
            })
    }
}
