//! 月历标题输入与键盘导航，草稿只接受日期表达式所需的 ASCII 字符。
use super::*;
use gpui::{ClipboardItem, ScrollEvent};
use isola_core::calendar::navigation::{self, JumpError};
use jiff::Span;

/// 输入期间保留已选日期，提交成功才更换网格。
pub(super) struct Jump {
    /// 选区和编辑历史。
    pub buffer: crate::components::input::Buffer,
    /// 仅在提交失败后显示。
    pub error: Option<JumpError>,
}
impl CalendarState {
    /// 指示是否需要显示编辑光标。
    pub(crate) fn editing(&self) -> bool {
        self.edit.is_some()
    }
    /// 标题点击时选中整个日期，可直接输入年份替换。
    pub(super) fn begin(&mut self) {
        let text = self.selected.to_string();
        self.edit = Some(Jump {
            buffer: crate::components::input::Buffer::new(text, true),
            error: None,
        });
    }
    /// 以当前选择为基准翻月或移动日号。
    pub(super) fn step(&mut self, span: Span) {
        if let Ok(d) = navigation::shift(self.selected, span) {
            self.select(d)
        }
    }
    /// 连续触控板小幅移动累加至阈值，每次最多改变一个月份或年份。
    pub(super) fn scroll(&mut self, e: &ScrollEvent) {
        if self.edit.is_some() {
            return;
        }
        let now = Instant::now();
        let delta = e.delta.pixel_delta(px(30.));
        let y = f32::from(delta.y);
        let amount = if y == 0. && e.modifiers.shift {
            f32::from(delta.x)
        } else {
            y
        };
        if let Some(stamp) = self.last_scroll {
            let age = now.duration_since(stamp);
            if age < Duration::from_millis(120) {
                return;
            }
        }
        if now.duration_since(self.last_delta) > Duration::from_millis(250)
            || self.wheel.signum() != amount.signum()
        {
            self.wheel = 0.;
        }
        self.last_delta = now;
        self.wheel += amount;
        if self.wheel.abs() >= 25. {
            let step = if self.wheel > 0. { -1 } else { 1 };
            self.wheel = 0.;
            self.last_scroll = Some(now);
            self.step(Span::new().months(if e.modifiers.shift { step * 12 } else { step }));
        }
    }
}
impl Island {
    /// 返回 true 代表本次按键已由日历消费。
    pub(crate) fn calendar_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let k = &e.keystroke;
        let key = k.key.as_str();
        let state = &mut self.calendar;
        if let Some(edit) = &mut state.edit {
            match key {
                "escape" => state.edit = None,
                "enter" => match navigation::parse(
                    &edit.buffer.current.text,
                    state.today.date,
                    state.selected,
                ) {
                    Ok(date) => {
                        state.select(date);
                        state.direction = 0.;
                    }
                    Err(error) => edit.error = Some(error),
                },
                _ => edit.error = (!edit.buffer.key(e, true, cx)).then_some(JumpError::Invalid),
            }
        } else if k.modifiers.control {
            match key {
                "g" => state.begin(),
                "c" => self.copy_date(false, cx),
                _ => return false,
            }
        } else {
            let months = if k.modifiers.shift { 12 } else { 1 };
            match key {
                "left" => state.step(Span::new().days(-1)),
                "right" => state.step(Span::new().days(1)),
                "up" => state.step(Span::new().days(-7)),
                "down" => state.step(Span::new().days(7)),
                "pageup" => state.step(Span::new().months(-months)),
                "pagedown" => state.step(Span::new().months(months)),
                "home" => state.home(),
                _ => return false,
            }
        }
        cx.notify();
        true
    }
    /// 复制后只替换被点击的文本，新的复制取消上次退场任务。
    pub(super) fn copy_date(&mut self, lunar: bool, cx: &mut Context<Self>) {
        let state = &mut self.calendar;
        let value = if lunar {
            state.chosen().lunar.clone()
        } else {
            jiff::fmt::strtime::format(&self.prefs.calendar.copy_format, state.selected)
                .unwrap_or_else(|_| state.selected.to_string())
        };
        cx.write_to_clipboard(ClipboardItem::new_string(value));
        state.copied = Some(lunar);
        state.feedback = Some(cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(800))
                .await;
            let _ = view.update(cx, |this, cx| {
                this.calendar.copied = None;
                cx.notify()
            });
        }));
        cx.notify();
    }
    /// 标题进入编辑后交给共享输入框，第二次点击只改变光标。
    pub(super) fn calendar_title(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let d = self.calendar.selected;
        if let Some(edit) = &self.calendar.edit {
            return self
                .input_line(
                    &edit.buffer,
                    "",
                    true,
                    |s| Some(&mut s.calendar.edit.as_mut()?.buffer),
                    cx,
                )
                .w(px((f32::from(
                    self.shape(&edit.buffer.current.text, 12.).width,
                ) / theme::scale()
                    + 14.)
                    .clamp(78., 128.)))
                .flex_none()
                .when(edit.error.is_some(), |v| {
                    v.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left(px(7.))
                            .right(px(7.))
                            .h(px(1.))
                            .bg(rgb(0xff948a)),
                    )
                });
        }
        div()
            .id("jump")
            .flex()
            .items_center()
            .w(px(104.))
            .h(px(25.))
            .rounded(px(8.))
            .cursor_text()
            .hover(|s| s.bg(rgba(0xffffff0d)))
            .text_size(crate::theme::text(14.))
            .child(format!("{}年{}月", d.year(), d.month()))
            .on_click(cx.listener(|this, _, w, cx| {
                this.calendar.begin();
                w.focus(&this.focus, cx);
                cx.notify();
            }))
    }
}
