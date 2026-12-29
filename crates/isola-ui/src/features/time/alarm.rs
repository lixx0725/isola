//! 闹钟管理。列表与草稿隔离，后台确认提交后才更改可见记录。
use crate::*;
use components::button;
use gpui::{Div, ScrollEvent};
use isola_core::{
    alarm::{AlarmId, DAYS, Entry, Rule},
    scheduler::Action,
};
use std::sync::mpsc::Sender;

/// 编辑状态。分段数字与倒计时共用输入规则。
pub(crate) struct Editor {
    /// 新增时没有主键。
    id: Option<AlarmId>,
    /// 修改前复制的计划。
    pub rule: Rule,
    /// 标签草稿与组合文本分开，保存前才合并到规则。
    pub buffer: crate::components::input::Buffer,
    /// 使用前两段编辑时分。
    digits: Draft,
    /// 标签输入焦点。
    pub typing: bool,
    /// 输入法尚未确认的组合文本。
    pub marked: String,
    /// 删除需要再次确认。
    confirm: bool,
}
impl Editor {
    /// 默认建议下一整点，未选中星期即为单次。
    fn new(entry: Option<&Entry>) -> Self {
        let rule = entry.map(|e| e.alarm.rule.clone()).unwrap_or_else(|| Rule {
            minute: (jiff::ZonedDateTime::now().hour() as u16 + 1) % 24 * 60,
            days: 0,
            label: String::new(),
            enabled: true,
        });
        let digits = Draft::new(u32::from(rule.minute) * 60);
        Self {
            id: entry.map(|e| e.alarm.id),
            buffer: crate::components::input::Buffer::new(rule.label.clone(), false),
            rule,
            digits,
            typing: false,
            marked: String::new(),
            confirm: false,
        }
    }
    /// 任何时分操作都退出标签编辑。
    fn select(&mut self, i: usize) {
        self.typing = false;
        self.marked.clear();
        self.digits.select(i.min(1));
    }
    /// 小时范围为 00 到 23。
    fn step(&mut self, i: usize, n: i32) {
        self.select(i);
        self.digits.step(i, n);
        self.digits.parts[0] = self.digits.parts[0].min(23);
    }
    /// 时分转为日内分钟。
    fn value(&self) -> Rule {
        let mut rule = self.rule.clone();
        rule.minute = (self.digits.parts[0] * 60 + self.digits.parts[1]) as u16;
        rule.label = self.buffer.current.text.trim().to_owned();
        rule
    }
}
/// 存储请求、计划快照及面板状态。
pub(crate) struct Alarms {
    /// 业务动作通道。
    tx: Sender<Action>,
    /// 当前有效数据，先按到期时间排序。
    pub rows: Vec<Entry>,
    /// 编辑草稿，关闭详情时保留。
    pub edit: Option<Editor>,
    /// 提交过程中阻止重复操作。
    pub(crate) busy: bool,
    /// 数据不可读或提交失败。
    pub(crate) failed: bool,
    /// 列表滚动起始行。
    pub(crate) offset: usize,
    /// 稍后提醒的候选项。
    pub deferred: Vec<isola_core::reminder::Alert>,
    /// 经过隐私处理且按时间排序的预览。
    pub upcoming: Vec<isola_core::reminder::Upcoming>,
    /// 上一次按秒计算的驻留窗口。
    pub sampled: Option<i64>,
    /// 聚合驻留的读数，退场保留。
    pub caption: String,
    /// 最后一分钟启用局部高亮。
    pub imminent: bool,
    /// 驻留中的闹钟个数。
    pub count: usize,
}
impl Alarms {
    /// 先等待初始化快照，避免用空列表覆盖数据。
    pub fn new(tx: Sender<Action>) -> Self {
        Self {
            tx,
            rows: vec![],
            edit: None,
            busy: true,
            failed: false,
            offset: 0,
            caption: String::new(),
            imminent: false,
            sampled: None,
            deferred: vec![],
            upcoming: vec![],
            count: 0,
        }
    }
    /// 投递到后台。失败时保留草稿供重试。
    fn send(&mut self, action: Action) {
        if self.busy {
            return;
        }
        self.busy = self.tx.send(action).is_ok();
        if !self.busy {
            self.failed = true;
        }
    }
    /// 保存当前草稿。提交前拒绝未确认的输入法文本。
    fn save(&mut self) {
        if let Some(e) = &self.edit
            && e.marked.is_empty()
        {
            self.send(Action::Save(e.id, e.value()));
        }
    }
}
impl Island {
    /// 闹钟编辑器优先处理键盘，输入法文本由系统提交。
    pub(crate) fn alarm_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.alarms.busy {
            return;
        }
        let Some(edit) = self.alarms.edit.as_mut() else {
            return;
        };
        let key = e.keystroke.key.as_str();
        if !edit.marked.is_empty() {
            return;
        }
        if key == "escape" {
            self.alarms.edit = None;
        } else if key == "enter" {
            self.alarms.save();
        } else if edit.typing {
            edit.buffer.key(e, false, cx);
        } else {
            let i = edit.digits.selected.unwrap_or(0);
            let step = if e.keystroke.modifiers.shift { 5 } else { 1 };
            match key {
                "left" => edit.select(0),
                "right" => edit.select(1),
                "up" => edit.step(i, step),
                "down" => edit.step(i, -step),
                "backspace" | "delete" => {
                    edit.select(i);
                    edit.digits.parts[i] = 0;
                }
                _ => {
                    if let Ok(d) = key.parse() {
                        if edit.digits.selected.is_none() {
                            edit.select(0)
                        }
                        edit.digits.digit(d);
                        edit.digits.parts[0] = edit.digits.parts[0].min(23);
                        if edit.digits.selected == Some(2) {
                            edit.select(1)
                        }
                    }
                }
            }
        }
        cx.notify();
    }
    /// 闹钟用整行进入编辑，右侧开关单独响应。
    fn alarm_row(&self, entry: &Entry, cx: &mut Context<Self>) -> Div {
        let id = entry.alarm.id;
        let rule = &entry.alarm.rule;
        let on = rule.enabled;
        let mut subtitle = self
            .alarms
            .deferred
            .iter()
            .find(|a| a.alarm == id)
            .map_or_else(|| rule.repeat(), |alert| format!("稍后 {}", alert.time));
        if self
            .alert
            .missed
            .contains(&(id, jiff::ZonedDateTime::now().date()))
        {
            subtitle.insert_str(0, "未处理 · ");
        }
        let label = self.privacy().label(&rule.label);
        if !label.is_empty() {
            subtitle.push_str(" · ");
            subtitle.push_str(label)
        }
        let mut changed = rule.clone();
        changed.enabled = !on;
        div()
            .flex()
            .items_center()
            .h(px(44.))
            .w_full()
            .gap(px(4.))
            .rounded(px(12.))
            .hover(|s| s.bg(rgba(0xffffff0c)))
            .child(
                div()
                    .id(("alarm-edit", id.0 as usize))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .px(px(8.))
                    .rounded(px(11.))
                    .cursor_pointer()
                    .active(|s| s.opacity(0.6))
                    .opacity(if on { 1. } else { 0.49 })
                    .child(
                        div()
                            .flex_none()
                            .text_size(crate::theme::text(20.))
                            .child(rule.time()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::text(11.))
                            .text_color(rgb(0xaaaab1))
                            .child(subtitle),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.alarms.busy
                            && let Some(row) = this.alarms.rows.iter().find(|e| e.alarm.id == id)
                        {
                            this.alarms.edit = Some(Editor::new(Some(row)));
                            cx.notify()
                        }
                    })),
            )
            .child(div().id(("alarm-switch", id.0 as usize)).child(
                components::switch("enabled", "", if on { 1. } else { 0. }).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.alarms.send(Action::Save(Some(id), changed.clone()));
                        cx.notify();
                    },
                )),
            ))
    }
    /// 无标题和计数，用空态按钮或加号新增。
    pub(crate) fn alarm_face(&self, cx: &mut Context<Self>) -> Div {
        let state = &self.alarms;
        let limit = state.rows.len().saturating_sub(3);
        let base = div()
            .flex()
            .flex_col()
            .items_center()
            .w(px(PANEL_WIDTH))
            .h(px(PANEL - 39.))
            .px(px(12.))
            .pt(px(4.));
        if state.failed {
            return base
                .relative()
                .left(px(self.feedback(Alarm, Instant::now()).0))
                .justify_center()
                .child(button("reload", "重新载入", false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.alarms.send(Action::Reload);
                        cx.notify()
                    },
                )));
        }
        let empty = state.rows.is_empty();
        let add = button("add", if empty { "＋ 添加闹钟" } else { "＋" }, false)
            .when(!empty, |d| {
                d.px(px(6.)).h(px(22.)).text_size(crate::theme::text(15.))
            })
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.alarms.busy {
                    this.alarms.edit = Some(Editor::new(None));
                    cx.notify()
                }
            }));
        if empty {
            return base.justify_center().when(!state.busy, |d| d.child(add));
        }
        base.child(div().flex().w_full().justify_end().pr(px(6.)).child(add))
            .child(
                div()
                    .id("alarms")
                    .w_full()
                    .on_scroll(cx.listener(move |this, e: &ScrollEvent, _, cx| {
                        let dy = f32::from(e.delta.pixel_delta(px(44.)).y);
                        if dy != 0. {
                            this.alarms.offset = this
                                .alarms
                                .offset
                                .saturating_add_signed(if dy < 0. { 1 } else { -1 })
                                .min(limit);
                            cx.notify()
                        }
                    }))
                    .children(
                        state
                            .rows
                            .iter()
                            .skip(state.offset)
                            .take(3)
                            .map(|r| self.alarm_row(r, cx)),
                    ),
            )
    }
    /// 聚合项悬停仅显示近期闹钟，不暴露隐藏标签。
    pub(crate) fn upcoming(&self, cx: &mut Context<Self>) -> Div {
        if self.alert.compact {
            return self.marker_controls(cx);
        }
        div()
            .flex()
            .flex_col()
            .justify_center()
            .w_full()
            .px(px(14.))
            .children(
                self.alarms
                    .upcoming
                    .iter()
                    .take(3)
                    .enumerate()
                    .map(|(index, item)| {
                        let target = item.target;
                        let seconds = item.seconds;
                        let title = item.title.clone();
                        let remaining = if seconds < 60 {
                            format!("{seconds} 秒后")
                        } else {
                            format!("{} 分钟后", (seconds + 59) / 60)
                        };
                        div()
                            .flex()
                            .items_center()
                            .w_full()
                            .h(px(32.))
                            .gap(px(8.))
                            .text_size(crate::theme::text(11.))
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(crate::theme::text(13.))
                                    .text_color(rgb(0xffbc62))
                                    .child(item.time.clone()),
                            )
                            .child(div().flex_1().min_w_0().truncate().child(title))
                            .child(div().flex_none().text_color(rgb(0xaaaab1)).child(remaining))
                            .child(
                                div().id(("skip-alarm", index)).child(
                                    button("skip", "跳过", false)
                                        .h(px(23.))
                                        .px(px(8.))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.alarms.send(Action::Skip(target));
                                            this.hide_preview();
                                            cx.notify();
                                        })),
                                ),
                            )
                    }),
            )
    }
    /// 四行编辑器占用整个固定面板，不叠加第二个窗口。
    pub(crate) fn edit_alarm(&self, cx: &mut Context<Self>) -> Div {
        let Some(e) = &self.alarms.edit else {
            return div();
        };
        let mut time = div()
            .flex()
            .items_center()
            .justify_center()
            .text_size(crate::theme::text(34.))
            .line_height(px(44.));
        for i in 0..2 {
            if i == 1 {
                time = time.child(":")
            }
            time = time.child(
                div()
                    .id(("alarm-digit", i))
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(64.))
                    .h(px(46.))
                    .rounded(px(11.))
                    .cursor_pointer()
                    .when(e.digits.selected == Some(i) && !e.typing, |d| {
                        d.bg(rgba(0xffad3721)).text_color(rgb(0xffb74b))
                    })
                    .hover(|s| s.bg(rgba(0xffffff13)))
                    .child(format!("{:02}", e.digits.parts[i]))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(e) = this.alarms.edit.as_mut() {
                            e.select(i);
                            cx.notify()
                        }
                    }))
                    .on_scroll(cx.listener(move |this, ev: &ScrollEvent, _, cx| {
                        let y = f32::from(ev.delta.pixel_delta(px(20.)).y);
                        if y != 0.
                            && let Some(e) = this.alarms.edit.as_mut()
                        {
                            e.step(
                                i,
                                y.signum() as i32 * if ev.modifiers.shift { 5 } else { 1 },
                            );
                            cx.notify()
                        }
                    })),
            )
        }
        let days = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .children(DAYS.into_iter().enumerate().map(|(i, d)| {
                let selected = e.rule.days < 128 && e.rule.days & (1 << i) != 0;
                div()
                    .id(("weekday", i))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(30.))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(rgba(if selected { 0xffad3733 } else { 0xffffff0d }))
                    .text_color(rgb(if selected { 0xffb748 } else { 0xb5b5bb }))
                    .hover(|s| s.bg(rgba(0xffffff24)))
                    .active(|s| s.opacity(0.68))
                    .child(d)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(e) = this.alarms.edit.as_mut() {
                            if e.rule.days >= 128 {
                                e.rule.days = 0;
                            }
                            e.rule.days ^= 1 << i;
                            cx.notify()
                        }
                    }))
            }));
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .child(
                button("discard", "取消", false).on_click(cx.listener(|this, _, _, cx| {
                    this.alarms.edit = None;
                    cx.notify()
                })),
            )
            .child(
                div()
                    .text_size(crate::theme::text(11.))
                    .text_color(rgb(0xa6a6ab))
                    .child(if self.alarms.failed {
                        "未保存".into()
                    } else {
                        e.rule.repeat()
                    }),
            )
            .child(
                button("commit", "保存", true).on_click(cx.listener(|this, _, _, cx| {
                    this.alarms.save();
                    cx.notify()
                })),
            );
        let bottom = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .w_full()
            .child(self.label_input(cx))
            .when_some(e.id, |d, id| {
                d.child(
                    button("delete", if e.confirm { "确认删除" } else { "删除" }, false)
                        .text_color(rgb(0xff8d85))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(edit) = this.alarms.edit.as_mut() {
                                if edit.confirm {
                                    this.alarms.send(Action::Delete(id))
                                } else {
                                    edit.confirm = true
                                }
                                cx.notify()
                            }
                        })),
                )
            });
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .px(px(17.))
            .py(px(13.))
            .text_size(crate::theme::text(12.))
            .child(header)
            .child(time)
            .child(
                div().flex().w_full().justify_between().children(
                    [
                        (0, "仅一次"),
                        (127, "每天"),
                        (isola_core::alarm::WORKDAY, "工作日"),
                        (isola_core::alarm::RESTDAY, "休息日"),
                    ]
                    .map(|(mode, title)| {
                        button(title, title, false)
                            .h(px(22.))
                            .text_size(crate::theme::text(10.))
                            .when(e.rule.days == mode, |v| {
                                v.text_color(rgb(0xffb448)).bg(rgba(0xffac3719))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(e) = this.alarms.edit.as_mut() {
                                    e.rule.days = mode;
                                    cx.notify();
                                }
                            }))
                    }),
                ),
            )
            .child(days)
            .child(bottom)
            .when(self.alarms.busy, |d| {
                d.child(div().absolute().top_0().left_0().size_full().occlude())
            })
    }
}
