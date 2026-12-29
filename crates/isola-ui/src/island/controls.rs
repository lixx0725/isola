//! 统一管理点击、取消、聚焦及外部点击检测。
use crate::*;
impl Island {
    /// 只在详情打开期间兜底检查点击其他非激活窗口的情况，不持续监听桌面。
    pub(crate) fn watch_outside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if self.interaction.expanded {
            window.activate_window();
            let executor = cx.background_executor().clone();
            self.outside = Some(cx.spawn_in(window, async move |view, cx| {
                loop {
                    executor.timer(Duration::from_millis(32)).await;
                    let keep = view.update_in(cx, |this, window, cx| {
                        if !this.interaction.expanded {
                            return false;
                        }
                        if !this.alert.active() && (this.outside_press)(window) {
                            this.close(cx);
                            return false;
                        }
                        true
                    });
                    if !matches!(keep, Ok(true)) {
                        break;
                    }
                }
            }));
        }
        cx.notify();
    }

    /// 快捷开关不改变面板或聚焦状态。
    pub(crate) fn toggle(&mut self, cx: &mut Context<Self>) {
        let mut next = self.prefs.clone();
        next.time.clock.milliseconds = !next.time.clock.milliseconds;
        if (self.save)(
            SettingId::ClockMilliseconds,
            Source::Quick,
            if next.time.clock.milliseconds {
                "true"
            } else {
                "false"
            },
        ) {
            self.apply_preferences(next, cx);
        } else {
            self.failed = true;
            cx.notify();
        }
    }

    /// 关闭详情不会取消业务聚焦或运行中的计时。
    pub(crate) fn close(&mut self, cx: &mut Context<Self>) {
        self.calendar.cancel_edit();
        self.hover_target = Default::default();
        for light in &mut self.lights {
            light.target(0., Instant::now())
        }
        self.last = None;
        self.outside = None;
        self.interaction.expanded = false;
        self.hide_preview();
        self.release_expired();
        self.draft.selected = None;
        cx.notify();
    }
    /// 取消临时预览和正在等待的悬停任务。
    pub(crate) fn hide_preview(&mut self) {
        self.calendar.greeting = None;
        self.preview_wait = None;
        self.preview = false;
        self.over_quick = false;
    }
    /// 双击后撤销悬停任务，避免预览遮挡聚焦读数。
    pub(crate) fn toggle_focus(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.close(cx);
        self.interaction.toggle_focus(page);
        tracing::debug!(target: "app", widget = page.widget().key, active = self.interaction.focus.is_some(), "Focus changed");
        window.focus(&self.focus, cx);
    }
    /// 首击立即响应，第二击从当前过渡位置接管聚焦。
    pub(crate) fn click(
        &mut self,
        page: Page,
        e: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if page == Alarm && self.alert.compact {
            self.close(cx);
            self.quick_page = Alarm;
            self.preview = true;
            cx.notify();
            return;
        }
        self.calendar.cancel_edit();
        self.hide_preview();
        if (page == Countdown && self.timer.is_none()) || (page == Watch && !self.watch.active()) {
            return;
        }
        if self.interaction.expanded && self.interaction.page == Alarm && self.alarms.edit.is_some()
        {
            return;
        }
        let double = e.click_count().is_multiple_of(2) && self.last == Some(page);
        self.last = Some(page);
        if page == Countdown
            && self
                .timer
                .is_some_and(|t| t.remaining(Instant::now()).is_zero())
        {
            self.finish();
            self.interaction.page = Countdown;
            self.interaction.expanded = true;
        } else if double {
            if self.prefs.interaction.double_click_focus
                && page.can_focus(self.active(page, Instant::now()))
            {
                self.toggle_focus(page, window, cx);
            }
            return;
        } else {
            self.interaction.click(page);
            if page == Weather && self.interaction.expanded {
                self.weather_tab = 0;
                self.weather_info = None;
                self.weather_point = None;
                self.weather_day = None;
                (self.refresh_weather)(false);
            }
            if page == Calendar && self.interaction.expanded {
                self.calendar.home();
            }
        }
        self.draft.selected = None;
        self.reduced = self.prefs.motion.reduced((self.animations)());
        self.watch_outside(window, cx);
    }
}
