//! 倒计时的附属读数、摘要、面板共用一份只读快照。
use super::{
    Action, State,
    draft::{Draft, display},
};
use crate::time::config::{Timer, seconds};
use gpui::{AnyElement, ScrollEvent, div, prelude::*, px, rgb, rgba};
use isola_core::component::Refresh;
use isola_ui::{
    components::{Compact, Panel, Preview, RenderContext},
    theme::{TextStyleExt, Theme},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};
/// 输入草稿跟随时间线。后台状态仅由宿主更新。
pub(crate) struct TimerView {
    /// 运行、暂停与完成由调度线程发布。
    state: Rc<Cell<State>>,
    /// 页面内临时编辑，不回写配置。
    draft: Rc<RefCell<Draft>>,
    /// 来源标记防止跨时间线点击。
    frozen: bool,
    /// 当前配置允许的操作。
    enabled: bool,
    /// 默认时长变化时更新未编辑草稿。
    initial: u32,
    /// 已校验并转换的预设。
    presets: Vec<u32>,
    /// 向宿主提交意图。
    send: Rc<dyn Fn(Action, bool)>,
}
impl TimerView {
    /// 先构造输入状态，再由激活回调注入设置。
    pub(crate) fn new(state: Rc<Cell<State>>, send: impl Fn(Action, bool) + 'static) -> Self {
        Self {
            state,
            draft: Rc::new(RefCell::new(Draft::new(0))),
            frozen: false,
            enabled: false,
            initial: 0,
            presets: vec![],
            send: Rc::new(send),
        }
    }
    /// 仅在禁用时丢弃未提交的输入。
    pub(crate) fn reset(&mut self) {
        self.enabled = false;
        self.initial = 0;
        self.draft.replace(Draft::new(0));
    }
    /// 不因时区和精度变化而覆盖输入。
    pub(crate) fn configure(&mut self, p: &Timer, frozen: bool) {
        if !p.enabled {
            self.reset();
            return;
        }
        let initial = seconds(&p.default).unwrap_or(600) as u32;
        // 换源时宿主的状态快照稍后抵达，禁止把上一个来源的总时长带进草稿。
        let switched = frozen != self.frozen;
        if !self.enabled
            || switched
            || (self.initial != initial
                && self.state.get() == State::Idle
                && self.draft.borrow().seconds() == self.initial)
        {
            self.draft.replace(Draft::new(initial));
        }
        if switched {
            self.state.set(State::Idle);
        }
        if !switched && self.state.get() != State::Idle {
            self.draft
                .replace(Draft::new(self.state.get().total().as_secs() as u32));
        }
        self.enabled = true;
        self.frozen = frozen;
        self.initial = initial;
        self.presets = p
            .presets
            .iter()
            .filter_map(|s| seconds(s).map(|n| n as u32))
            .collect();
    }
    /// 附属内容的驻留条件不依赖页面显隐。
    pub(crate) fn visible(&self) -> bool {
        self.enabled && self.state.get() != State::Idle
    }
    /// 快照里的小数秒在展示时才进位。
    fn label(&self, cx: &RenderContext<'_>) -> String {
        let left = self.state.get().remaining(cx.frame.business.elapsed);
        display(left.as_secs_f64().ceil() as u32)
    }
    /// 编辑优先消费 Esc，未编辑时由岛收起。
    pub(crate) fn key(&self, event: &gpui::KeyDownEvent, frozen: bool) -> bool {
        if !self.enabled || self.visible() {
            return false;
        }
        let mut d = self.draft.borrow_mut();
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            return d.cancel();
        }
        if key == "enter" {
            if d.seconds() > 0 {
                (self.send)(Action::Start(d.seconds().into()), frozen)
            }
            return true;
        }
        let Some(i) = d.selected else { return false };
        let step = if event.keystroke.modifiers.shift {
            5
        } else {
            1
        };
        match key {
            "left" => d.select(i.saturating_sub(1)),
            "right" => d.select(i + 1),
            "up" => d.step(i, step),
            "down" => d.step(i, -step),
            "backspace" | "delete" => {
                d.parts[i] = 0;
                d.select(i);
            }
            _ => {
                if let Ok(n) = key.parse() {
                    d.digit(n)
                } else {
                    return false;
                }
            }
        }
        true
    }
    /// 三段独立的热区，滚轮不要求先点击。
    fn editor(&self) -> gpui::Div {
        let d = self.draft.borrow();
        let mut row = div()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(32.))
            .line_height(px(44.));
        for (i, n) in d.parts.iter().enumerate() {
            if i > 0 {
                row = row.child(div().text_color(rgb(0x85858c)).child(":"))
            }
            let edit = self.draft.clone();
            let wheel = edit.clone();
            row = row.child(
                div()
                    .id(("part", i))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(52.))
                    .h(px(44.))
                    .rounded(px(11.))
                    .when(d.selected == Some(i), |d| {
                        d.bg(rgba(0xffad3725)).text_color(rgb(0xffb748))
                    })
                    .hover(|s| s.bg(rgba(0xffffff12)))
                    .child(format!("{n:02}"))
                    .on_click(move |_, w, _| {
                        edit.borrow_mut().select(i);
                        w.refresh()
                    })
                    .on_scroll(move |e: &ScrollEvent, w, _| {
                        let y = f32::from(e.delta.pixel_delta(px(20.)).y);
                        if y != 0. {
                            wheel
                                .borrow_mut()
                                .step(i, y.signum() as i32 * if e.modifiers.shift { 5 } else { 1 });
                            w.refresh()
                        }
                    }),
            );
        }
        row
    }
    /// 操作按钮与摘要入口复用相同动作。零秒不允许启动。
    fn button(
        &self,
        label: &'static str,
        action: Action,
        primary: bool,
    ) -> impl IntoElement + use<> {
        let send = self.send.clone();
        let frozen = self.frozen;
        let disabled = matches!(action, Action::Start(0));
        div()
            .id(label)
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .h(px(30.))
            .px(px(15.))
            .text_size(px(12.))
            .bg(rgb(if primary { 0xffb141 } else { 0x29292d }))
            .when(primary, |s| s.text_color(rgb(0x16161a)))
            .child(label)
            .when(disabled, |s| s.opacity(0.4))
            .when(!disabled, |s| {
                s.cursor_pointer()
                    .hover(|s| s.opacity(0.82))
                    .on_click(move |_, _, _| send(action, frozen))
            })
    }
    /// 状态转换按钮不拥有业务状态。
    fn actions(&self) -> gpui::Div {
        let mut row = div().flex().gap(px(8.)).justify_center();
        let (label, action) = match self.state.get() {
            State::Idle => ("开始", Action::Start(self.draft.borrow().seconds().into())),
            State::Running { .. } => ("暂停", Action::Pause),
            State::Paused { .. } => ("继续", Action::Resume),
            State::Completed(_) => ("再来一次", Action::Restart),
        };
        if self.visible() {
            row = row.child(self.button(
                if matches!(self.state.get(), State::Completed(_)) {
                    "完成"
                } else {
                    "取消"
                },
                Action::Cancel,
                false,
            ))
        }
        row.child(self.button(label, action, true))
    }
}
impl Compact for TimerView {
    fn measure(&self, _: &gpui::Window, _: &Theme) -> f32 {
        if self.state.get().total().as_secs() >= 3600 {
            90.
        } else {
            72.
        }
    }
    fn focus_color(&self) -> Option<u32> {
        Some(if matches!(self.state.get(), State::Completed(_)) {
            0x70dabb
        } else {
            0xffb141
        })
    }
    fn refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        if !cx.ticking() || !matches!(self.state.get(), State::Running { .. }) {
            return Refresh::Idle;
        }
        let d = self.state.get().remaining(cx.frame.business.elapsed);
        if d.is_zero() {
            return Refresh::Idle;
        }
        Refresh::After(Duration::from_nanos(
            (d.as_nanos().saturating_sub(1) % 1_000_000_000 + 1) as u64,
        ))
    }
    fn render_compact(&self, cx: &RenderContext<'_>) -> AnyElement {
        let state = self.state.get();
        let done = matches!(state, State::Completed(_));
        let text = if done {
            "✓ 已完成".into()
        } else {
            self.label(cx)
        };
        div()
            .flex()
            .items_center()
            .justify_center()
            .w_full()
            .h(px(27.))
            .rounded_full()
            .relative()
            .when(!done, |s| {
                let ratio = state.remaining(cx.frame.business.elapsed).as_secs_f32()
                    / state.total().as_secs_f32();
                s.child(isola_ui::controls::arc(
                    0.,
                    ratio.clamp(0., 1.),
                    0xffb141cf,
                    1.3,
                ))
            })
            .bg(rgba(if done { 0x71dcb522 } else { 0xffb14114 }))
            .text_size(px(13.))
            .text_color(rgb(self.focus_color().unwrap()))
            .when(matches!(state, State::Paused { .. }), |s| s.opacity(0.65))
            .child(text)
            .into_any_element()
    }
}
impl Preview for TimerView {
    fn render_preview(&self, cx: &RenderContext<'_>) -> AnyElement {
        div()
            .size_full()
            .px(px(14.))
            .flex()
            .items_center()
            .justify_between()
            .child(self.label(cx))
            .child(self.actions())
            .into_any_element()
    }
}
impl Panel for TimerView {
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let mut body = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(13.));
        if self.visible() {
            let state = self.state.get();
            let ratio = state.remaining(cx.frame.business.elapsed).as_secs_f32()
                / state.total().as_secs_f32();
            body = body.child(div().headline(38.).child(self.label(cx))).child(
                div()
                    .w(px(220.))
                    .h(px(3.))
                    .rounded_full()
                    .bg(rgb(0x34343a))
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .w(px(220. * ratio.clamp(0., 1.)))
                            .bg(rgb(cx.theme.accent)),
                    ),
            );
        } else {
            body = body
                .child(self.editor())
                .child(div().h(px(24.)).flex().gap(px(4.)).children(
                    self.presets.iter().enumerate().map(|(i, &n)| {
                        let draft = self.draft.clone();
                        let label = if n.is_multiple_of(3600) {
                            format!("{}h", n / 3600)
                        } else if n.is_multiple_of(60) {
                            format!("{}m", n / 60)
                        } else if n < 60 {
                            format!("{n}s")
                        } else {
                            display(n)
                        };
                        div()
                            .id(("preset", i))
                            .flex()
                            .justify_center()
                            .items_center()
                            .w(px(44.))
                            .h_full()
                            .rounded_full()
                            .text_size(px(if label.len() > 5 { 8. } else { 11. }))
                            .cursor_pointer()
                            .text_color(rgb(cx.theme.secondary))
                            .when(n == self.draft.borrow().seconds(), |s| {
                                s.bg(rgba(0xffb1411c)).text_color(rgb(cx.theme.accent))
                            })
                            .hover(|s| s.bg(rgba(0xffffff12)))
                            .child(label)
                            .on_click(move |_, w, _| {
                                draft.replace(Draft::new(n));
                                w.refresh()
                            })
                    }),
                ));
        }
        body.child(self.actions()).into_any_element()
    }
}
