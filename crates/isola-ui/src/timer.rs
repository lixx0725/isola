//! 计时页、分段输入、快捷操作和公共页签。只有明确开始才写入偏好。
use super::*;
use gpui::{Div, ScrollEvent, Stateful};
use isola_core::countdown::{MAX, display};

/// 轻量操作按钮。强调色只用于当前主操作。
fn button(id: &'static str, label: &'static str, accent: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .h(px(27.))
        .px(px(12.))
        .cursor_pointer()
        .bg(rgba(if accent { 0xff9f0aff } else { 0xffffff10 }))
        .text_color(rgb(if accent { 0x151515 } else { 0xe4e4e9 }))
        .text_size(px(12.))
        .hover(move |s| s.bg(rgba(if accent { 0xffb344ff } else { 0xffffff22 })))
        .child(label)
}

impl Island {
    /// 公用页脚。没有活动计时时预留四角图标的位置。
    pub(super) fn footer(&self, cx: &mut Context<Self>) -> Div {
        let page = self.interaction.page;
        let available = page == Clock
            || self
                .timer
                .is_some_and(|t| !t.remaining(Instant::now()).is_zero());
        div()
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .h(px(32.))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(px(248.))
                    .h(px(1.))
                    .bg(rgb(0x212124)),
            )
            .children(
                [(Clock, "时钟"), (Countdown, "倒计时")].map(|(target, title)| {
                    components::tab(title, target == page)
                        .id(title)
                        .cursor_pointer()
                        .w(px(124.))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.interaction.page = target;
                            this.draft.selected = None;
                            cx.notify();
                        }))
                }),
            )
            .child(div().size(px(26.)).when(available, |d| {
                d.child(
                    components::focus_button("focus", self.interaction.focus == Some(page))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.toggle_focus(page, window, cx)
                        })),
                )
            }))
            .when(self.failed, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(-16.))
                        .right_0()
                        .text_size(px(10.))
                        .text_color(rgb(0xffac78))
                        .child("设置未保存"),
                )
            })
    }
    /// 只允许一个活动倒计时，旧任务完成后允许再次开始。
    fn start_timer(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let s = self.draft.seconds();
        if s == 0 || self.timer.is_some_and(|t| !t.remaining(now).is_zero()) {
            return;
        }
        self.wake = None;
        self.interaction.focus = None;
        self.timer = Timer::start(self.serial.next_id(), s, now);
        self.draft.selected = None;
        self.prefs.timer_seconds = s;
        self.failed = !(self.save)(self.prefs);
        self.close(cx);
    }
    /// Esc 按编辑、面板、聚焦逐层返回。
    pub(super) fn key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = e.keystroke.key.as_str();
        if key == "escape" {
            self.single = None;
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
            .text_size(px(34.))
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
                [(1, "1分"), (5, "5分"), (10, "10分"), (25, "25分")].map(|(n, title)| {
                    button(title, title, false)
                        .px(px(9.))
                        .when(self.draft.seconds() == n * 60, |d| {
                            d.text_color(rgb(0xffad37))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.draft = Draft::new(n * 60);
                            cx.notify();
                        }))
                }),
            )
            .child(
                button("start", "开始", true)
                    .when(self.draft.seconds() == 0, |d| {
                        d.opacity(0.33).cursor_default()
                    })
                    .when(self.draft.seconds() > 0, |d| {
                        d.on_click(cx.listener(|this, _, _, cx| this.start_timer(cx)))
                    }),
            )
    }
    /// 两种面板复用同一组操作，旧控件不会作用于新任务。
    fn actions(&self, t: Timer, compact: bool, cx: &mut Context<Self>) -> Div {
        let id = t.id;
        let valid = move |task: &Timer| task.id == id && !task.remaining(Instant::now()).is_zero();
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .child(
                button("cancel", "取消", false).on_click(cx.listener(move |this, _, _, cx| {
                    if this.timer.as_ref().is_some_and(valid) {
                        this.finish();
                        cx.notify();
                    }
                })),
            )
            .when(!compact, |d| {
                d.child(
                    button("extend", "+1 分钟", false)
                        .when(t.seconds(Instant::now()) > MAX - 60, |b| b.opacity(0.4))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(task) = this.timer.as_mut().filter(|v| valid(v)) {
                                task.extend(Instant::now());
                                cx.notify();
                            }
                        })),
                )
            })
            .child(
                button("pause", if t.paused() { "继续" } else { "暂停" }, true).on_click(
                    cx.listener(move |this, _, _, cx| {
                        if let Some(task) = this.timer.as_mut().filter(|v| valid(v)) {
                            task.toggle(Instant::now());
                            this.wake = None;
                            cx.notify();
                        }
                    }),
                ),
            )
    }
    /// 悬停只提供暂停与取消。
    pub(super) fn quick_bar(
        &self,
        top: f32,
        opacity: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id("quick")
            .absolute()
            .top(px(top))
            .left(px((WIDTH - QUICK_W) / 2.))
            .w(px(QUICK_W))
            .h(px(QUICK_H))
            .opacity(opacity)
            .flex()
            .items_center()
            .justify_center()
            .child(surface::capsule())
            .on_hover(cx.listener(|this, v: &bool, _, cx| {
                this.over_quick = *v;
                this.preview_hover(cx)
            }))
            .when_some(self.timer, |d, t| d.child(self.actions(t, true, cx)))
    }
    /// 与时钟页等高。到期后展示上一次的输入值，等待主动重开。
    pub(super) fn timer_face(&self, now: Instant, cx: &mut Context<Self>) -> Div {
        let active = self.timer.filter(|t| !t.remaining(now).is_zero());
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(28.))
            .text_size(px(12.))
            .text_color(rgb(0xa8a8b0))
            .child(match active {
                None => "倒计时",
                Some(t) if t.paused() => "已暂停",
                Some(_) => "计时中",
            })
            .when(active.is_none(), |d| {
                d.child(
                    button("reset", "↺", false)
                        .text_size(px(17.))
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
                    .text_size(px(36.))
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
            .child(self.footer(cx))
    }
}
