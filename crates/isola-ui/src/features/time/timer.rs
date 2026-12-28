//! 计时页、分段输入、快捷操作。只有明确开始才更新数据库里的时长记忆。
use crate::*;
use components::{button, disabled};
use gpui::{Div, ScrollEvent};
use isola_core::countdown::{MAX, display};

impl Island {
    /// 只允许一个活动倒计时，旧任务完成后允许再次开始。
    fn start_timer(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let s = self.draft.seconds();
        if !self.prefs.time.enabled
            || !self.prefs.time.timer.enabled
            || s == 0
            || self.timer.is_some_and(|t| !t.remaining(now).is_zero())
        {
            return;
        }
        self.wake = None;
        self.interaction.release(Countdown);
        self.timer = Timer::start(self.serial.next_id(), s, now);
        tracing::info!(target: "time.timer", duration_seconds = s, "Countdown started");
        self.sync_timer();
        self.draft.selected = None;
        self.failed = self
            .actions
            .send(isola_core::scheduler::Action::RememberTimer(s))
            .is_err();
        self.close(cx);
    }
    /// Esc 按编辑、面板、聚焦逐层返回。
    pub(crate) fn key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.interaction.expanded
            && self.interaction.page == Calendar
            && self.calendar_key(e, cx)
        {
            return;
        }
        if self.interaction.expanded && self.interaction.page == Alarm && self.alarms.edit.is_some()
        {
            self.alarm_key(e, cx);
            return;
        }
        let key = e.keystroke.key.as_str();
        if key == "escape" {
            self.hide_preview();
            if !self.draft.cancel() {
                self.interaction.escape();
            }
            cx.notify();
            return;
        }
        if !self.interaction.expanded
            || self.interaction.page != Countdown
            || self
                .timer
                .is_some_and(|t| !t.remaining(Instant::now()).is_zero())
        {
            return;
        }
        if key == "enter" {
            self.start_timer(cx);
            return;
        }
        let Some(i) = self.draft.selected else { return };
        let step = if e.keystroke.modifiers.shift { 5 } else { 1 };
        match key {
            "left" => self.draft.select(i.saturating_sub(1)),
            "right" => self.draft.select(i + 1),
            "up" => self.draft.step(i, step),
            "down" => self.draft.step(i, -step),
            "backspace" | "delete" => {
                self.draft.parts[i] = 0;
                self.draft.select(i);
            }
            _ => {
                if let Ok(n) = key.parse() {
                    self.draft.digit(n)
                }
            }
        }
        cx.notify();
    }
    /// 时、分、秒均有独立热区，滚轮无需先选中。
    fn editor(&self, cx: &mut Context<Self>) -> Div {
        let mut row = div()
            .flex()
            .items_center()
            .justify_center()
            .text_size(crate::theme::text(34.))
            .line_height(px(46.));
        for (i, n) in self.draft.parts.into_iter().enumerate() {
            if i > 0 {
                row = row.child(div().text_color(rgb(0x85858c)).child(":"))
            }
            let selected = self.draft.selected == Some(i);
            row = row.child(
                div()
                    .id(("part", i))
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(58.))
                    .h(px(46.))
                    .rounded(px(11.))
                    .cursor_pointer()
                    .bg(rgba(if selected { 0xffad3725 } else { 0 }))
                    .when(selected, |d| d.text_color(rgb(0xffb748)))
                    .active(|s| s.opacity(0.72))
                    .hover(move |s| s.bg(rgba(if selected { 0xffad3730 } else { 0xffffff0d })))
                    .child(format!("{n:02}"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        window.focus(&this.focus, cx);
                        this.draft.select(i);
                        cx.notify();
                    }))
                    .on_scroll(cx.listener(move |this, e: &ScrollEvent, _, cx| {
                        let y = f32::from(e.delta.pixel_delta(px(20.)).y);
                        if y != 0. {
                            this.draft
                                .step(i, y.signum() as i32 * if e.modifiers.shift { 5 } else { 1 });
                            cx.notify();
                        }
                    })),
            );
        }
        row
    }
    /// 预设只修改草稿。零时长没有启动事件。
    fn presets(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .children(
                self.prefs
                    .time
                    .timer
                    .presets
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(i, n)| {
                        let label = if n.is_multiple_of(3600) {
                            format!("{}时", n / 3600)
                        } else if n.is_multiple_of(60) {
                            format!("{}分", n / 60)
                        } else if n < 60 {
                            format!("{n}秒")
                        } else {
                            display(n)
                        };
                        button(
                            ["preset1", "preset2", "preset3", "preset4"][i],
                            label,
                            false,
                        )
                        .px(px(3.))
                        .text_size(crate::theme::text(if n >= 3600 { 9. } else { 11. }))
                        .when(self.draft.seconds() == n, |d| d.text_color(rgb(0xffad37)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.draft = Draft::new(n);
                            cx.notify();
                        }))
                    }),
            )
            .child(
                button("start", "开始", true)
                    .when(self.draft.seconds() == 0, disabled)
                    .when(self.draft.seconds() > 0, |d| {
                        d.on_click(cx.listener(|this, _, _, cx| this.start_timer(cx)))
                    }),
            )
    }
    /// 两种面板复用同一组操作，旧控件不会作用于新任务。
    pub(crate) fn actions(&self, t: Timer, compact: bool, cx: &mut Context<Self>) -> Div {
        let id = t.id;
        let allow_more = t.seconds(Instant::now()) <= MAX - 60;
        let valid = move |task: &Timer| task.id == id && !task.remaining(Instant::now()).is_zero();
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .child(
                button("cancel", "取消", false).on_click(cx.listener(move |this, _, _, cx| {
                    if this.timer.as_ref().is_some_and(valid) {
                        tracing::info!(target: "time.timer", "Countdown cancelled");this.finish();
                        cx.notify();
                    }
                })),
            )
            .when(!compact, |d| {
                d.child(
                    button("extend", "+1 分钟", false)
                        .when(!allow_more, disabled)
                        .when(allow_more, |b| {
                            b.on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(task) = this.timer.as_mut().filter(|v| valid(v)) {
                                    task.extend(Instant::now());
                                    this.sync_timer();
                                    this.wake = None;
                                    cx.notify();
                                }
                            }))
                        }),
                )
            })
            .child(
                button("pause", if t.paused() { "继续" } else { "暂停" }, true).on_click(
                    cx.listener(move |this, _, _, cx| {
                        if let Some(task) = this.timer.as_mut().filter(|v| valid(v)) {
                            task.toggle(Instant::now());tracing::info!(target: "time.timer", paused = task.paused(), "Countdown state changed");
                            this.sync_timer();
                            this.wake = None;
                            cx.notify();
                        }
                    }),
                ),
            )
    }
    /// 与时钟页等高。到期后展示上一次的输入值，等待主动重开。
    pub(crate) fn timer_face(&self, now: Instant, cx: &mut Context<Self>) -> Div {
        let active = self.timer.filter(|t| !t.remaining(now).is_zero());
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(28.))
            .text_size(crate::theme::text(12.))
            .text_color(rgb(0xa8a8b0))
            .child(match active {
                None => "倒计时",
                Some(t) if t.paused() => "已暂停",
                Some(_) => "计时中",
            })
            .when(active.is_none(), |d| {
                d.child(
                    button("reset", "↺", false)
                        .text_size(crate::theme::text(17.))
                        .px(px(7.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.draft = Draft::new(0);
                            cx.notify();
                        })),
                )
            });
        let (readout, actions) = match active {
            Some(t) => (
                div()
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::text(36.))
                    .line_height(px(46.))
                    .child(display(t.seconds(now))),
                self.actions(t, false, cx),
            ),
            None => (self.editor(cx), self.presets(cx)),
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .justify_between()
            .w(px(PANEL_WIDTH))
            .h(px(PANEL))
            .px(px(17.))
            .pt(px(13.))
            .pb(px(7.))
            .child(header)
            .child(readout)
            .child(actions)
            .child(div().h(px(32.)))
    }
}

impl Island {
    /// 替换任务会使旧截止点的事件失效。
    pub(crate) fn sync_timer(&mut self) {
        self.completed = None;
        if self
            .actions
            .send(isola_core::scheduler::Action::Timer(self.timer))
            .is_err()
        {
            tracing::error!(target: "time.timer", "Scheduler disconnected");
        }
    }
    /// 到期后的停留只受指针影响，移出或隐藏时立即复核。
    pub(crate) fn release_expired(&mut self) {
        let hovered = self.hover_target.contains(Countdown)
            && matches!(self.interaction.focus, None | Some(Countdown));
        if !hovered
            && self
                .completed
                .is_some_and(|end| end.elapsed() >= self.prefs.time.timer.hold())
        {
            self.finish();
        }
    }
    /// 退场前释放控制权并清理快捷条，保留最后一帧以便淡出。
    pub(crate) fn finish(&mut self) {
        self.timer = None;
        self.sync_timer();
        self.wake = None;
        self.interaction.release(Countdown);
        if self.quick_page == Countdown {
            self.hide_preview();
        }
        self.clear_hover(Countdown);
    }
}
