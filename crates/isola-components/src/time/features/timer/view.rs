//! 倒计时的附属读数、摘要、面板共用一份只读快照。
//! 设计约定：剩余时间只在主体显示一次，预览仅保留操作，主岛统一绘制进度。
use super::{
    Action, State,
    draft::{Draft, display, draft as new_draft, total},
};
use crate::time::config::{Timer, seconds};
use gpui::{AnyElement, div, prelude::*, px, rgb};
use isola_core::component::Refresh;
use isola_ui::controls::Pill;
use isola_ui::{
    controls,
    templates::{Header, PanelTemplate},
    theme::{TextStyleExt, Theme},
    view::{Compact, Focus, Panel, Preview, RenderContext},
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
    presets: Rc<[u32]>,
    /// 向宿主提交意图。
    send: Rc<dyn Fn(Action, bool)>,
}
impl TimerView {
    /// 先构造输入状态，再由激活回调注入设置。
    pub(crate) fn new(state: Rc<Cell<State>>, send: impl Fn(Action, bool) + 'static) -> Self {
        Self {
            state,
            draft: Rc::new(RefCell::new(new_draft(0))),
            frozen: false,
            enabled: false,
            initial: 0,
            presets: Rc::from([]),
            send: Rc::new(send),
        }
    }
    /// 仅在禁用时丢弃未提交的输入。
    pub(crate) fn reset(&mut self) {
        self.enabled = false;
        self.initial = 0;
        self.draft.replace(new_draft(0));
    }
    /// 不因时区和精度变化而覆盖输入。
    pub(crate) fn configure(&mut self, p: &Timer, frozen: bool) {
        if !p.enabled {
            self.reset();
            return;
        }
        let initial = seconds(&p.default).unwrap_or(300) as u32;
        // 换源时宿主的状态快照稍后抵达，禁止把上一个来源的总时长带进草稿。
        let switched = frozen != self.frozen;
        if !self.enabled
            || switched
            || (self.initial != initial
                && self.state.get() == State::Idle
                && total(&self.draft.borrow()) == self.initial)
        {
            self.draft.replace(new_draft(initial));
        }
        if switched {
            self.state.set(State::Idle);
        }
        if !switched && self.state.get() != State::Idle {
            self.draft
                .replace(new_draft(self.state.get().initial().as_secs() as u32));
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
    /// 外壳可读取进度，不得用这个值反推到期或执行任务。
    pub(crate) fn outline(&self, cx: &RenderContext<'_>) -> isola_core::presentation::Outline {
        use isola_core::presentation::Outline;
        let state = self.state.get();
        match state {
            State::Running { .. } | State::Paused { .. } => Outline::Progress {
                color: cx.theme.accent,
                priority: isola_core::presentation::Priority::Deadline,
                remaining: (state.remaining(cx.frame.business.elapsed).as_secs_f32()
                    / state.total().as_secs_f32())
                .clamp(0., 1.),
                paused: matches!(state, State::Paused { .. }),
                running: matches!(state, State::Running { .. }) && cx.ticking(),
            },
            _ => Outline::Suppress,
        }
    }
    /// 颜色只表达计时状态，不能决定聚焦资格。
    fn status_color(&self, cx: &RenderContext<'_>) -> u32 {
        if matches!(self.state.get(), State::Completed(_)) {
            cx.theme.success
        } else {
            cx.theme.accent
        }
    }
    /// 快照里的小数秒在展示时才进位。
    fn label(&self, cx: &RenderContext<'_>) -> String {
        let left = self.state.get().remaining(cx.frame.business.elapsed);
        display(left.as_secs_f64().ceil() as u32)
    }
    /// 编辑优先消费 Esc，未编辑时由岛收起。
    pub(crate) fn key(&self, event: isola_core::input::Edit, frozen: bool) -> bool {
        if !self.enabled || self.visible() {
            return false;
        }
        let mut d = self.draft.borrow_mut();
        if event == isola_core::input::Edit::Confirm {
            if total(&d) > 0 {
                (self.send)(Action::Start(total(&d).into()), frozen);
            }
            return true;
        }
        d.handle(event)
    }
    /// 操作均提交到宿主；预览与详情共用取消、暂停和继续。
    fn button(
        &self,
        theme: &Theme,
        label: &'static str,
        action: Action,
        style: Pill,
    ) -> impl IntoElement + use<> {
        let send = self.send.clone();
        let frozen = self.frozen;
        controls::pill(label, theme, style, move || send(action, frozen))
            .w(px(if style.primary { 80. } else { 72. }))
            .child(label)
    }
    /// 加时只在完整面板提供，预览不重复读数。
    fn actions(&self, cx: &RenderContext<'_>, full: bool) -> gpui::Div {
        let state = self.state.get();
        let (label, action) = match state {
            State::Running { .. } => ("暂停", Action::Pause),
            State::Paused { .. } => ("继续", Action::Resume),
            State::Completed(_) => ("再来一次", Action::Restart),
            State::Idle => return self.presets(cx.theme),
        };
        let done = matches!(state, State::Completed(_));
        let mut style = Pill::default();
        if !full {
            style.respond = |s| s.active(|p| p.opacity(0.68));
        }
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .child(self.button(
                cx.theme,
                if done { "完成" } else { "取消" },
                Action::Cancel,
                style,
            ))
            .child(self.button(
                cx.theme,
                label,
                action,
                Pill {
                    primary: true,
                    ..style
                },
            ))
            .when(full && !done, |d| {
                d.child(self.button(
                    cx.theme,
                    "+1 分钟",
                    Action::Extend,
                    Pill {
                        disabled: !state.can_extend(cx.frame.business.elapsed),
                        ..style
                    },
                ))
            })
    }
    /// 默认四项与开始同行。已有六项配置保留原顺序，长标签用两排避免截断。
    fn presets(&self, theme: &Theme) -> gpui::Div {
        let current = total(&self.draft.borrow());
        let labels: Vec<_> = self
            .presets
            .iter()
            .map(|&n| {
                if n.is_multiple_of(3600) {
                    format!("{}时", n / 3600)
                } else if n.is_multiple_of(60) {
                    format!("{}分", n / 60)
                } else if n < 60 {
                    format!("{n}秒")
                } else {
                    display(n)
                }
            })
            .collect();
        let wide = labels
            .iter()
            .any(|l| l.chars().count() > 4 || (self.presets.len() > 4 && l.chars().count() > 3));
        let columns = if wide { 3 } else { 6 };
        let mut presets = div().flex().flex_col().flex_1().gap(px(2.));
        for (line, group) in labels.chunks(columns).enumerate() {
            let draft = self.draft.clone();
            let values = &self.presets;
            let items = group.iter().enumerate().map(|(j, label)| {
                let i = line * columns + j;
                let size = if wide {
                    10.
                } else if labels.len() > 4 {
                    10.5
                } else {
                    11.
                };
                let content = div()
                    .flex()
                    .items_center()
                    .h(px(if wide { 19. } else { 27. }))
                    .text_size(px(size))
                    .child(label.clone());
                (i, values[i] == current, content)
            });
            let options = values.clone();
            presets = presets.child(controls::choice_group("preset", theme, items, move |i| {
                draft.replace(new_draft(options[i]));
            }));
        }
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .when(!labels.is_empty(), |s| s.child(presets))
            .child(
                controls::pill(
                    "start",
                    theme,
                    Pill {
                        primary: true,
                        disabled: current == 0,
                        ..Default::default()
                    },
                    {
                        let send = self.send.clone();
                        let frozen = self.frozen;
                        move || send(Action::Start(current.into()), frozen)
                    },
                )
                .w(px(56.))
                .child("开始"),
            )
    }
}
impl Compact for TimerView {
    fn measure(&self, w: &gpui::Window, theme: &Theme) -> f32 {
        let text = if matches!(self.state.get(), State::Completed(_)) {
            "✓ 已完成"
        } else if self.state.get().total().as_secs() >= 3600 {
            "00:00:00"
        } else {
            "00:00"
        };
        controls::readout_width(w, theme, text, 14.) + 16.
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
            .text_size(px(14.))
            .text_color(rgb(self.status_color(cx)))
            .when(matches!(state, State::Paused { .. }), |s| s.opacity(0.65))
            .child(text)
            .into_any_element()
    }
}
impl Preview for TimerView {
    fn timing(&self) -> isola_ui::input::PreviewTiming {
        isola_ui::input::PreviewTiming {
            show_earlier: 40,
            hide_earlier: 80,
        }
    }
    fn render_preview(&self, cx: &RenderContext<'_>) -> AnyElement {
        isola_ui::templates::centered(self.actions(cx, false)).into_any_element()
    }
}
impl Panel for TimerView {
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let state = self.state.get();
        let title = match state {
            State::Running { .. } => "计时中",
            State::Paused { .. } => "已暂停",
            State::Completed(_) => "已完成",
            State::Idle => "",
        };
        let body = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center();
        let panel = if self.visible() {
            // 设计约定：状态、读数和操作作为一个整体，主操作固定在视觉中心。
            let done = matches!(state, State::Completed(_));
            PanelTemplate::new(
                body.gap(px(9.))
                    .child(
                        div()
                            .caption(cx.theme)
                            .when(done, |s| s.text_color(rgb(cx.theme.success)))
                            .child(title),
                    )
                    .child(div().headline(38.).child(self.label(cx)))
                    .child(self.actions(cx, true)),
            )
        } else {
            let draft = self.draft.clone();
            let reset = controls::icon_button("timer-reset", "↺", move || {
                draft.replace(new_draft(0));
            });
            let header = Header::default()
                .left(title)
                .right(reset.bg(rgb(cx.theme.control)))
                .render()
                .caption(cx.theme);
            PanelTemplate::new(
                body.gap(px(13.))
                    .child(controls::time_segments("timer-part", &self.draft, cx.theme))
                    .child(self.presets(cx.theme).w_full()),
            )
            .header(header)
        };
        panel.render().px(px(16.)).py(px(10.)).into_any_element()
    }
}
/// 聚焦使用独占的大读数，外轮廓统一交给主岛。
impl Focus for TimerView {
    fn focus_width(&self, _: &gpui::Window, _: &Theme) -> f32 {
        if matches!(self.state.get(), State::Completed(_))
            || self.state.get().total().as_secs() >= 3600
        {
            124.
        } else {
            80.
        }
    }
    fn render_focus(&self, cx: &RenderContext<'_>) -> AnyElement {
        let state = self.state.get();
        let label = if matches!(state, State::Completed(_)) {
            "✓ 已完成".to_owned()
        } else {
            self.label(cx)
        };
        div()
            .text_size(px(20.))
            .line_height(px(30.))
            .text_color(rgb(if matches!(state, State::Completed(_)) {
                cx.theme.success
            } else {
                cx.theme.foreground
            }))
            .when(matches!(state, State::Paused { .. }), |s| s.opacity(0.65))
            .child(label)
            .into_any_element()
    }
    fn focus_refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        self.refresh(cx)
    }
}
