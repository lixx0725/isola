//! 按配置差异更新可见状态，不打断运行中的计时与编辑。
use crate::*;
impl Island {
    /// 同一组新值只触发一次刷新。快捷开关自身产生的文件事件无需重启动画。
    pub fn apply_preferences(&mut self, next: Preferences, cx: &mut Context<Self>) {
        let old = &self.prefs;
        if old == &next && !self.failed {
            return;
        }
        let changes = isola_core::config::ChangeSet::between(old, &next);
        theme::apply(&next);
        self.geometry = None;
        self.wake = None;
        self.order = isola_core::registry::Layout::new(&next);
        if old.appearance.font_family != next.appearance.font_family {
            self.font = local_font(cx, &next.appearance.font_family);
        }
        self.calendar.preview_width = 0.;
        if old.time.timer.completion_hold_ms != next.time.timer.completion_hold_ms {
            let _ = self
                .actions
                .send(isola_core::scheduler::Action::Hold(next.time.timer.hold()));
        }
        self.failed = false;
        self.reduced = next.motion.reduced((self.animations)());
        if changes.contains(SettingId::ClockMilliseconds) {
            self.precision.target(
                if next.time.clock.milliseconds { 1. } else { 0. },
                Instant::now(),
            );
        }
        if changes.contains(SettingId::AlarmAdvanceMinutes)
            || changes.contains(SettingId::AlarmSnoozeMinutes)
        {
            let _ = self
                .actions
                .send(isola_core::scheduler::Action::AlarmSettings(
                    next.time.alarm,
                ));
        }
        self.alarms.sampled = None;
        let reset = old.interaction != next.interaction
            || old.time != next.time
            || old.weather != next.weather
            || old.calendar != next.calendar
            || old.privacy != next.privacy;
        if old.weather.location != next.weather.location || !next.weather.enabled {
            self.weather = Default::default();
            self.weather_tab = 0;
        }
        if !next.weather.alert.enabled {
            self.weather.alerts.clear();
        }
        if !next.weather.precipitation.enabled {
            self.weather.rain = None;
        }
        self.prefs = next;
        if !self.weather_visible() {
            self.clear_hover(Weather);
        }
        if reset {
            self.hide_preview();
        }
        if !self.prefs.interaction.double_click_focus
            || !self.clock_visible() && self.interaction.focus == Some(Clock)
        {
            self.interaction.focus = None;
        }
        if !self.clock_visible() {
            self.clear_hover(Clock);
        }
        if !self.calendar_visible() {
            self.clear_hover(Calendar);
        }
        let active = self.interaction.page;
        if self.interaction.expanded
            && (if active == Weather {
                !self.weather_visible()
            } else if active == Calendar {
                !self.calendar_visible()
            } else {
                !self.visible_tabs().any(|p| p == active)
            })
        {
            self.close(cx);
        }
        self.release_expired();
        cx.notify();
    }

    /// 更新年度数据时保持当前浏览月份与选中日期。
    pub fn apply_holidays(&mut self, data: isola_core::calendar::Holidays, cx: &mut Context<Self>) {
        self.calendar.replace(data);
        cx.notify();
    }

    /// 轻提示沿用日期预览，已有交互或隐私策略优先。
    pub fn celebrate(&mut self, year: i16, cx: &mut Context<Self>) {
        let day = jiff::ZonedDateTime::now().date();
        if !self.prefs.calendar.birthday_reminder
            || year != day.year()
            || self.birthday().and_then(|b| b.age_on(day)).is_none()
            || !self.allows(Surface::Banner)
            || self.interaction.focus.is_some()
            || self.preview
            || self.preview_wait.is_some()
            || (self.read_quiet)()
        {
            return;
        }
        self.quick_page = Calendar;
        self.calendar.greeting = Some(Instant::now());
        self.preview = true;
        self.preview_wait = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = view.update(cx, |this, cx| {
                if !this.over_quick && !this.hover_target.contains(Calendar) {
                    this.hide_preview();
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}
