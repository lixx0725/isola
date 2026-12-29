//! 组件预览共用指针延时、命中范围与容器。
use crate::*;
impl Island {
    /// 时钟没有悬停摘要，借用这个空槽展示短时样例，不创建闹钟或写入业务数据。
    pub fn preview_motion(&mut self, kind: isola_core::reminder::Effect, cx: &mut Context<Self>) {
        self.banner(Clock, kind, Priority::Normal, cx)
    }
    /// 主动横幅共用预览热区和定时任务。悬停接管计时，离开后按统一延时收起。
    pub(crate) fn banner(
        &mut self,
        page: Page,
        kind: isola_core::reminder::Effect,
        priority: Priority,
        cx: &mut Context<Self>,
    ) {
        let policy = &self.prefs.notification;
        if !policy.enabled
            || policy.quiet
            || !self.allows(Surface::Banner)
            || self.interaction.focus.is_some()
            || self.over_quick
            || self.preview
            || self.preview_wait.is_some()
            || self.privacy() == isola_core::policy::Privacy::Strict
            || (self.read_quiet)()
        {
            return;
        }
        let hold = Duration::from_millis(policy.duration_ms.into());
        self.emphasize(page, kind, priority);
        self.quick_page = page;
        if page == Calendar {
            self.calendar.greeting = Some(Instant::now());
        }
        self.preview = true;
        self.preview_wait = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(hold).await;
            let _ = view.update(cx, |s, cx| {
                s.preview_wait = None;
                if s.quick_page == page && !s.over_quick && !s.hover_target.contains(page) {
                    s.hide_preview();
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }
    /// 组件释放时只清除自己的高亮，不影响其他组件。
    pub(crate) fn clear_hover(&mut self, page: Page) {
        self.hover_target.update(page, false);
        self.lights[page.index()].target(0., Instant::now());
    }
    /// 只对新命中项启动预览，忽略旧组件迟到的离开事件。
    pub(crate) fn hover(&mut self, page: Page, inside: bool, cx: &mut Context<Self>) {
        if !self.hover_target.update(page, inside) {
            return;
        }
        let now = Instant::now();
        for (item, light) in WIDGETS.iter().zip(&mut self.lights) {
            light.target(
                if self.hover_target.contains(item.page) {
                    0.065
                } else {
                    0.
                },
                now,
            );
        }
        self.release_expired();
        let switching = inside && self.preview && self.quick_page != page;
        if inside && self.quick_page != page {
            self.hide_preview();
            self.quick = Motion::new(0., FEEDBACK);
            self.quick_page = page;
        }
        let allow = match page {
            Clock => false,
            Weather => self.prefs.weather.preview,
            Calendar => self.prefs.calendar.preview,
            Countdown => self.prefs.time.timer.preview,
            Watch => self.prefs.time.watch.preview,
            Alarm => self.alert.compact || self.prefs.time.alarm.preview,
        };
        if self.prefs.interaction.hover_enabled && allow
            || !inside && self.preview && page == self.quick_page
        {
            self.preview_hover(switching, cx);
        }
        cx.notify();
    }

    /// 两个热区的并集控制快捷条，仅主岛计时热区控制完成保留。
    fn preview_hover(&mut self, switching: bool, cx: &mut Context<Self>) {
        let inside = self.hover_target.contains(self.quick_page) || self.over_quick;
        self.preview_wait = None;
        if !self.allows(Surface::Banner) || self.preview == inside {
            return;
        }
        let wait = cx
            .background_executor()
            .timer(Duration::from_millis(if switching {
                self.prefs.interaction.hover_switch_ms.into()
            } else if inside {
                self.prefs.interaction.hover_delay_ms.into()
            } else {
                self.prefs.interaction.hover_leave_ms.into()
            }));
        self.preview_wait = Some(cx.spawn(async move |view, cx| {
            wait.await;
            let _ = view.update(cx, |this, cx| {
                this.preview_wait = None;
                if !inside {
                    this.calendar.greeting = None;
                }
                this.preview = inside
                    && this.allows(Surface::Banner)
                    && this.quick_page.widget().preview.is_some()
                    && this.active(this.quick_page, Instant::now());
                cx.notify();
            });
        }));
    }

    /// 预览与系统裁剪共用同一个尺寸来源，最多容纳三个完整闹钟行。
    pub(crate) fn preview_size(&self) -> (f32, f32) {
        match self.quick_page.widget().preview {
            Some(Preview::Weather) => (252., 60.),
            Some(Preview::Date) => (self.calendar.preview_width, 36.),
            Some(Preview::Alarms) => (286., 16. + 32. * self.alarms.count.clamp(1, 3) as f32),
            _ => (180., 44.),
        }
    }
    /// 每个组件只填充内容。面板位置、指针过渡和退场遮挡由容器统一处理。
    pub(crate) fn quick_bar(
        &self,
        top: f32,
        opacity: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (width, height) = self.preview_size();
        let content = match self.quick_page.widget().preview {
            Some(Preview::Weather) => Some(self.weather_preview()),
            Some(Preview::Date) => Some(self.date_preview()),
            Some(Preview::Timer) => self.timer.map(|t| self.actions(t, true, cx)),
            Some(Preview::Alarms) => Some(self.upcoming(cx)),
            Some(Preview::Watch) => Some(self.watch_actions(cx)),
            None if self.quick_page == Clock => {
                let now = Instant::now();
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(theme::text(12.))
                        .child(
                            self.accent(Clock, now)
                                .child(surface::bell(self.feedback(Clock, now).2)),
                        )
                        .child("动效预览"),
                )
            }
            None => None,
        };
        div()
            .id("quick")
            .absolute()
            .top(px(top))
            .left(px((WIDTH - width) / 2.))
            .w(px(width))
            .h(px(height))
            .opacity(opacity)
            .flex()
            .items_center()
            .justify_center()
            .when(height <= 48., |d| d.child(surface::capsule()))
            .when(height > 48., |d| d.child(surface::panel(1.)))
            .on_hover(cx.listener(|this, v: &bool, _, cx| {
                this.over_quick = *v;
                this.preview_hover(false, cx)
            }))
            .when(self.quick_page == Weather && self.preview, |d| {
                d.cursor_pointer().on_click(cx.listener(|s, e, w, cx| {
                    let warning = s
                        .weather
                        .primary(jiff::Timestamp::now().as_second())
                        .is_some();
                    s.click(Weather, e, w, cx);
                    if warning && s.interaction.expanded && s.interaction.page == Weather {
                        s.weather_info = Some(features::weather::Info::Warnings);
                    }
                }))
            })
            .children(content)
            .when(!self.preview, |d| {
                d.child(div().absolute().top_0().left_0().size_full().occlude())
            })
    }
}
