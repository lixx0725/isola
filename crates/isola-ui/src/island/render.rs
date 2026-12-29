//! 主岛、分离式预览和展开面板的合成。
use crate::*;
impl Render for Island {
    /// 主岛、面板和倒计时都使用同一帧时间，避免跨秒绘制。
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = Instant::now();
        self.blink(cx);
        if self.weather_old.is_some() && !self.weather_motion.running(frame) {
            self.weather_old = None;
        }
        let local = jiff::ZonedDateTime::now();
        if self
            .policy_at
            .is_none_or(|last| frame.duration_since(last) >= Duration::from_secs(1))
        {
            self.policy_at = Some(frame);
            let quiet = self.prefs.notification.quiet || (self.read_quiet)();
            if quiet != self.quiet {
                self.alarms.sampled = None;
            }
            self.quiet = quiet;
            self.reduced = self.prefs.motion.reduced((self.animations)());
            if self.quiet {
                self.hide_preview();
            }
        }
        if !self.effects_allowed() {
            self.emphasis = None;
        }
        if self.reduced || self.quiet {
            self.spinning = None;
            self.alert.blend.finish();
        }
        let takeover = self.allows(Surface::Takeover);
        let blend = self.alert.blend.sample(frame);
        if self.calendar.greeting.is_some()
            && (!self.allows(Surface::Banner)
                || self
                    .birthday()
                    .and_then(|b| b.age_on(local.date()))
                    .is_none())
        {
            self.hide_preview();
        }
        self.calendar.refresh(
            local.date(),
            self.birthday(),
            (
                self.prefs.calendar.birthday_countdown_days,
                self.prefs.calendar.holiday_countdown_days,
            ),
        );
        self.measure_preview();
        self.update_bar(frame, local.timestamp().as_second());
        self.splits
            .target(if self.watch.laps().is_empty() { 0. } else { 1. }, frame);
        if self.reduced {
            self.splits.finish();
            self.precision.finish();
        }
        // 关闭能力后允许完成已在运行的任务。最后一个临时入口消失时收回面板。
        if self.interaction.expanded
            && !matches!(self.interaction.page, Calendar | Weather)
            && !self
                .visible_tabs()
                .any(|page| page == self.interaction.page)
        {
            self.interaction.expanded = false;
            self.draft.selected = None;
        }
        let open = self.interaction.expanded;
        let page = self.interaction.page;

        if page == Weather {
            let index = self.weather_tab.min(1);
            if self.reduced || self.panel.sample(frame) == 0. {
                self.weather_tabs = motion::Tabs::new(index)
            } else {
                self.weather_tabs.update(index, index, frame)
            }
        }
        let month = page == Calendar;
        let tab = if month || page == Weather {
            Clock
        } else {
            page
        };
        self.month.target(
            if month {
                1.
            } else if page == Weather {
                (WEATHER_HEIGHT - PANEL) / (MONTH - PANEL)
            } else {
                0.
            },
            frame,
        );
        if self.reduced || self.panel.sample(frame) == 0. {
            self.month.finish();
        }
        let panel_height = PANEL + (MONTH - PANEL) * self.month.sample(frame);
        if open && self.panel.sample(frame) == 0. {
            self.tabs = motion::Tabs::new(tab.index());
        }

        let pos = self
            .visible_tabs()
            .position(|p| p == tab)
            .unwrap_or_default() as f32;
        self.tabs.update(tab.index(), pos as usize, frame);
        if self.panel.sample(frame) == 0. || self.reduced {
            self.tabs.indicator.finish();
        }
        if self.reduced && self.tabs.running(frame) {
            self.tabs = motion::Tabs::new(tab.index());
            self.tabs.indicator = Motion::new(pos, FEEDBACK);
        }
        if !open {
            self.outside = None;
        }
        self.panel.transition(
            if open && !takeover { 1. } else { 0. },
            frame,
            match (open, self.reduced) {
                (true, true) => 100,
                (false, true) => 80,
                (true, false) => 240,
                (false, false) => 180,
            },
        );
        self.quick.transition(
            if self.preview { 1. } else { 0. },
            frame,
            if self.reduced {
                90
            } else if self.preview {
                180
            } else {
                150
            },
        );
        let panel = self.panel.sample(frame);
        let quick = self.quick.sample(frame);
        let normal = self.widths.iter().map(|m| m.sample(frame)).sum::<f32>();
        let width = normal + (320. - normal) * blend;
        let normal_height = motion::height(self.zoom.sample(frame));
        let height = normal_height + (46. - normal_height) * blend;
        self.schedule(frame, local.time(), window, cx);
        self.sync_region(window, frame, width);
        let top = PAD + height + GAP - if self.reduced { 0. } else { 7. * (1. - panel) };
        let precision = self.precision.sample(frame);
        let bar = self
            .bar(frame, &local, width, height, cx)
            .into_any_element();
        div()
            .relative()
            .size_full()
            .font_family(self.font.clone())
            .font_weight(FontWeight(self.prefs.appearance.font_weight as f32))
            .text_color(rgb(0xf8f8fa))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                if !this.alert.active() {
                    this.caret = true;
                    this.key(e, cx)
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    let x = (f32::from(e.position.x) / theme::scale() - WIDTH / 2.).abs();
                    let y = f32::from(e.position.y) / theme::scale();
                    let within = x <= width / 2. && (PAD..=PAD + height).contains(&y);
                    let detail = x <= PANEL_WIDTH / 2. && (top..=top + panel_height).contains(&y);
                    if !this.alert.active() && !within && !detail && this.interaction.expanded {
                        this.close(cx)
                    }
                }),
            )
            .when(width > 0., |d| d.child(bar))
            .when(quick > 0. && !open && !takeover, |root| {
                root.child(self.quick_bar(
                    PAD + height + GAP - if self.reduced { 0. } else { 5. * (1. - quick) },
                    quick,
                    cx,
                ))
            })
            .when(panel > 0. && !takeover, |root| {
                let face = self.pages(frame, &local, precision, cx);
                // 背景先响应，文字稍后淡入，快速双击时减少内容闪现。
                let content = if self.reduced {
                    1.
                } else {
                    ((panel - 0.24) / 0.76).clamp(0., 1.)
                };
                root.child(
                    div()
                        .absolute()
                        .left(px((WIDTH - PANEL_WIDTH) / 2.))
                        .top(px(top))
                        .w(px(PANEL_WIDTH))
                        .h(px(panel_height))
                        .opacity(panel)
                        .child(surface::panel(if self.reduced { 1. } else { panel }))
                        .child(
                            div()
                                .relative()
                                .size_full()
                                .overflow_hidden()
                                .opacity(content)
                                .child(face),
                        )
                        .when(!open, |d| {
                            d.child(div().absolute().top_0().left_0().size_full().occlude())
                        }),
                )
            })
    }
}
