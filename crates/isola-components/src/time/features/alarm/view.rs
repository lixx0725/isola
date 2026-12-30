//! 本地草稿与持久记录分开。重复星期位与业务规则共享周一起始的顺序。
use super::{Action, Alarm, Rule, Snapshot};
use gpui::{AnyElement, div, prelude::*, px, rgb};
use isola_core::{
    component::Refresh,
    input::{Edit, Segments},
};
use isola_ui::{
    controls::{self, Pill},
    theme::{TextStyleExt, Theme},
    view::{Compact, Panel, Preview, RenderContext},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
/// 周一到周日。
const DAYS: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];
/// 只在闹钟页内持有输入状态。
#[derive(Clone)]
struct Draft {
    /// 保存回执前禁止重复创建。
    pending: Rc<Cell<bool>>,
    /// 标签可使用系统输入法。
    label: controls::TextField,
    /// 新闹钟没有主键。
    id: Option<i64>,
    /// 24 小时制时分。
    digits: Rc<RefCell<Segments<2>>>,
    /// 零为单次。
    days: Rc<Cell<u8>>,
}
impl Draft {
    /// 新记录默认 07:00。
    fn new(row: Option<&Alarm>) -> Self {
        let n = row.map_or(420, |r| u32::from(r.rule.minute));
        Self {
            pending: Default::default(),
            label: controls::TextField::new(row.map_or("", |r| &r.label)),
            id: row.map(|r| r.id),
            digits: Rc::new(RefCell::new(Segments::new([n / 60, n % 60], [23, 59]))),
            days: Rc::new(Cell::new(row.map_or(0, |r| r.rule.days))),
        }
    }
    /// 保存只提交意图。
    fn save(&self) -> Action {
        let [h, m] = *self.digits.borrow().parts();
        Action::Save(
            self.id,
            Rule {
                minute: (h * 60 + m) as u16,
                days: self.days.get(),
            },
            self.label.value(),
        )
    }
}
/// 响铃和列表共同使用真实快照。
pub struct Alarms {
    /// 列表位置与时间页签独立。
    pub scroll: controls::RowScroll,
    /// 宿主发布的所有规则。
    data: Rc<RefCell<Snapshot>>,
    /// 编辑页关闭时丢弃。
    draft: Rc<RefCell<Option<Draft>>>,
    /// 用户动作交给持久化线程。
    send: Rc<dyn Fn(Action)>,
}
impl Alarms {
    /// 不在构造期间读取磁盘。
    pub fn new(data: Rc<RefCell<Snapshot>>, send: impl Fn(Action) + 'static) -> Self {
        Self {
            scroll: Default::default(),
            data,
            draft: Default::default(),
            send: Rc::new(send),
        }
    }
    /// 当前最早的未处理提醒。
    fn first(&self) -> Option<Alarm> {
        self.data.borrow().rows.iter().find(|a| a.ringing).cloned()
    }
    /// 关闭全局提醒只在列表保留待处理状态。
    pub fn visible(&self) -> bool {
        let data = self.data.borrow();
        data.notify && (self.first().is_some() || data.upcoming.is_some())
    }
    /// 预告不抢占正在使用的聚焦视图。
    pub fn ringing(&self) -> bool {
        let data = self.data.borrow();
        data.notify && data.exclusive && self.first().is_some()
    }
    /// 暂时收起，不影响计划和关闭操作。
    pub fn collapse(&self) {
        (self.send)(Action::Collapse)
    }
    /// 到达时保持系统接管，允许用户主动降级。
    fn release_button(&self, cx: &RenderContext<'_>) -> impl IntoElement + use<> {
        let send = self.send.clone();
        controls::pill("collapse", cx.theme, Pill::default(), move || {
            send(Action::Collapse)
        })
        .child("收起")
    }
    /// 编辑期间隐藏底部导航。
    pub fn editing(&self) -> bool {
        self.draft.borrow().is_some() && self.first().is_none() && !self.data.borrow().failed
    }
    /// 文字优先接收平台事件。
    pub fn field(&self) -> Option<controls::TextField> {
        self.draft.borrow().as_ref().map(|d| d.label.clone())
    }
    /// 仅持久化成功后退出编辑。
    pub fn reconcile(&self) {
        let mut data = self.data.borrow_mut();
        if std::mem::take(&mut data.saved) {
            self.reset();
        } else if data.failed
            && let Some(d) = self.draft.borrow().as_ref()
        {
            d.pending.set(false);
        }
    }
    /// 预告与到点提醒独立。
    fn upcoming(&self) -> Option<Alarm> {
        let data = self.data.borrow();
        data.rows
            .iter()
            .find(|r| Some(r.id) == data.upcoming)
            .cloned()
    }
    /// 停用时释放草稿。
    pub fn reset(&self) {
        self.draft.take();
    }
    /// 编辑器优先于页签导航。
    pub fn key(&self, event: Edit) -> bool {
        if self.first().is_some() || self.data.borrow().failed {
            return false;
        }
        let Some(d) = self.draft.borrow().clone() else {
            return false;
        };
        if d.pending.get() {
            return true;
        }
        if d.digits.borrow_mut().handle(event) {
            return true;
        }
        match event {
            Edit::Confirm => {
                if !d.label.composing() {
                    d.pending.set(true);
                    (self.send)(d.save())
                }
                return true;
            }
            Edit::Cancel => {}
            _ => return true,
        }
        self.reset();
        true
    }
    /// 同时到达时依次处理，不清除其他记录。
    fn actions(&self, cx: &RenderContext<'_>, id: i64) -> gpui::Stateful<gpui::Div> {
        let send = self.send.clone();
        let later = send.clone();
        let inspect = send.clone();
        div()
            .id("reminder-actions")
            .on_hover(move |inside, _, _| inspect(Action::Inspect(*inside)))
            .flex()
            .gap(px(8.))
            .child(
                controls::pill("later", cx.theme, Pill::default(), move || {
                    later(Action::Snooze(id))
                })
                .child(format!("稍后 {}", self.data.borrow().snooze)),
            )
            .child(
                controls::pill(
                    "dismiss",
                    cx.theme,
                    Pill {
                        primary: true,
                        ..Default::default()
                    },
                    move || send(Action::Dismiss(id)),
                )
                .child("关闭"),
            )
    }
    /// 编辑时可多选星期，取消全部即恢复单次。
    fn editor(&self, d: Draft, cx: &RenderContext<'_>) -> AnyElement {
        let close = self.draft.clone();
        let mask = d.days.get();
        let send = self.send.clone();
        let save = d.clone();
        let header = isola_ui::templates::Header::default()
            .left(
                controls::pill(
                    "back",
                    cx.theme,
                    Pill {
                        disabled: d.pending.get(),
                        ..Default::default()
                    },
                    move || {
                        close.take();
                    },
                )
                .child("取消"),
            )
            .center(div().caption(cx.theme).child(repeat(mask)))
            .right(
                controls::pill(
                    "save",
                    cx.theme,
                    Pill {
                        primary: true,
                        disabled: d.pending.get() || d.label.composing(),
                        ..Default::default()
                    },
                    move || {
                        if !save.pending.replace(true) {
                            send(save.save())
                        }
                    },
                )
                .child("保存"),
            )
            .render();
        let presets = [("仅一次", 0), ("每天", 127), ("工作日", 31), ("休息日", 96)];
        let days = d.days.clone();
        let choices = controls::choice_group(
            "alarm-presets",
            cx.theme,
            presets.into_iter().enumerate().map(|(i, (name, v))| {
                (
                    i,
                    mask == v,
                    div().line_height(px(23.)).text_size(px(11.)).child(name),
                )
            }),
            move |i| days.set(presets[i].1),
        );
        let days = d.days.clone();
        let week = div()
            .flex()
            .justify_between()
            .children(DAYS.iter().enumerate().map(|(i, name)| {
                let days = days.clone();
                let on = mask & (1 << i) != 0;
                controls::button(("weekday", i), move || days.set(days.get() ^ (1 << i)))
                    .size(px(29.))
                    .rounded_full()
                    .justify_center()
                    .text_size(px(12.))
                    .bg(rgb(if on {
                        cx.theme.accent
                    } else {
                        cx.theme.control
                    }))
                    .text_color(rgb(if on {
                        cx.theme.surface
                    } else {
                        cx.theme.secondary
                    }))
                    .child(*name)
            }));
        let blur = d.label.clone();
        let digits = d.digits.clone();
        let remove = self.send.clone();
        let close = self.draft.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .px(px(17.))
            .py(px(11.))
            .child(header)
            .child(
                controls::time_segments("alarm-time", &d.digits, cx.theme)
                    .on_mouse_down(gpui::MouseButton::Left, move |_, _, _| blur.blur()),
            )
            .child(choices)
            .child(week)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(d.label.render(cx.theme, "标签").on_mouse_down(
                        gpui::MouseButton::Left,
                        move |_, _, _| {
                            digits.borrow_mut().handle(Edit::Cancel);
                        },
                    ))
                    .children(d.id.map(|id| {
                        controls::pill(
                            "delete-alarm",
                            cx.theme,
                            Pill {
                                disabled: d.pending.get(),
                                ..Default::default()
                            },
                            move || {
                                remove(Action::Delete(id));
                                close.take();
                            },
                        )
                        .text_color(rgb(0xff8585))
                        .child("×")
                    })),
            )
            .into_any_element()
    }
}
/// 列表展示实际重复日。
fn repeat(days: u8) -> String {
    match days {
        0 => "仅一次".into(),
        127 => "每天".into(),
        31 => "工作日".into(),
        96 => "休息日".into(),
        _ => format!(
            "周{}",
            DAYS.iter()
                .enumerate()
                .filter(|(i, _)| days & (1 << i) != 0)
                .map(|(_, v)| *v)
                .collect::<String>()
        ),
    }
}
impl Compact for Alarms {
    fn measure(&self, w: &gpui::Window, theme: &Theme) -> f32 {
        let count = self.data.borrow().rows.iter().filter(|r| r.ringing).count();
        let size = if self.ringing() { 18. } else { 13. };
        controls::readout_width(w, theme, "00:00", size)
            + size
            + 15.
            + if count > 1 { 26. } else { 0. }
    }
    fn refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        if self.first().is_some() {
            return Refresh::Idle;
        }
        if let Some(due) = self.upcoming().and_then(|r| r.due) {
            let now = cx.now().timestamp();
            if cx.animate && (1..=10).contains(&(due - now.as_second())) {
                return Refresh::Frame;
            }
            return Refresh::After(std::time::Duration::from_millis(
                1000 - now.as_millisecond().rem_euclid(1000) as u64,
            ));
        }
        Refresh::Idle
    }
    fn render_compact(&self, cx: &RenderContext<'_>) -> AnyElement {
        let Some(r) = self.first().or_else(|| self.upcoming()) else {
            return div().into_any_element();
        };
        let left = r.due.map_or(0, |v| v - cx.now().timestamp().as_second());
        let size = if self.ringing() { 18. } else { 13. };
        let color = if left > 60 {
            cx.theme.secondary
        } else {
            cx.theme.accent
        };
        let angle = if cx.animate && (1..=10).contains(&left) {
            let p = cx.now().timestamp().as_millisecond().rem_euclid(1000) as f32 / 1000.;
            (p * std::f32::consts::TAU * 3.).sin() * 0.25 * (1. - p)
        } else {
            0.
        };
        let count = self.data.borrow().rows.iter().filter(|r| r.ringing).count();
        controls::compact_pair(
            controls::bell(color, size, angle),
            controls::readout(r.rule.label(), size),
        )
        .text_color(rgb(color))
        .when(count > 1, |v| {
            v.child(div().text_size(px(10.)).child(format!("+{}", count - 1)))
        })
        .into_any_element()
    }
}
impl Preview for Alarms {
    fn preferred_size(&self) -> (f32, f32) {
        if self.first().is_some() {
            (236., 48.)
        } else {
            (286., 48.)
        }
    }
    fn render_preview(&self, cx: &RenderContext<'_>) -> AnyElement {
        let mut row = div().flex().items_center().gap(px(8.)).text_size(px(11.));
        if let Some(r) = self.first() {
            row = row
                .child(self.actions(cx, r.id))
                .when(self.ringing(), |v| v.child(self.release_button(cx)));
        } else if let Some(r) = self.upcoming()
            && let Some(due) = r.due
        {
            let send = self.send.clone();
            let left = (due - cx.now().timestamp().as_second()).max(0);
            let relative = if left < 60 {
                format!("{left} 秒后")
            } else {
                format!("{} 分钟后", (left + 59) / 60)
            };
            row = row
                .w(px(258.))
                .child(controls::readout(r.rule.label(), 14.).text_color(rgb(cx.theme.accent)))
                .child(div().flex_1().min_w_0().truncate().child(format!(
                    "{}  {}",
                    repeat(r.rule.days),
                    r.label
                )))
                .child(div().text_color(rgb(cx.theme.secondary)).child(relative))
                .child(
                    controls::pill("skip", cx.theme, Pill::default(), move || {
                        send(Action::Skip(r.id, due))
                    })
                    .child("跳过"),
                );
        }
        isola_ui::templates::centered(row).into_any_element()
    }
}
impl Panel for Alarms {
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let data = self.data.borrow();
        if data.failed {
            let send = self.send.clone();
            return isola_ui::templates::centered(
                controls::pill("retry", cx.theme, Pill::default(), move || {
                    send(Action::Retry)
                })
                .child("存储不可用 · 重试"),
            )
            .into_any_element();
        }
        if !cx.ticking() {
            return isola_ui::templates::centered("模拟中 · 真实闹钟只在后台运行")
                .into_any_element();
        }
        if let Some(r) = self.first() {
            return isola_ui::templates::centered(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.))
                    .child(div().caption(cx.theme).child(if r.label.is_empty() {
                        "到时间了".into()
                    } else {
                        r.label.clone()
                    }))
                    .child(div().headline(34.).child(r.rule.label()))
                    .child(self.actions(cx, r.id)),
            )
            .into_any_element();
        }
        if let Some(d) = self.draft.borrow().clone() {
            return self.editor(d, cx);
        }
        let draft = self.draft.clone();
        let upcoming = data
            .rows
            .iter()
            .filter_map(|r| r.due)
            .min()
            .and_then(|ts| jiff::Timestamp::from_second(ts).ok())
            .map(|ts| {
                ts.to_zoned_datetime(cx.now().time_zone().clone())
                    .strftime("下次 %m/%d %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        let send = self.send.clone();
        let hint = if let Some(msg) = data.undo {
            controls::button("undo", move || send(Action::Undo))
                .text_color(rgb(cx.theme.accent))
                .child(format!("{msg} · 撤销"))
                .into_any_element()
        } else if let Some(last) = data.missed.last() {
            controls::button("seen", move || send(Action::Seen))
                .text_color(rgb(cx.theme.accent))
                .child(format!(
                    "未处理 {} · {} 条  ×",
                    last.chars().take(9).collect::<String>(),
                    data.missed.len()
                ))
                .into_any_element()
        } else {
            let left = data
                .rows
                .iter()
                .filter_map(|r| r.due)
                .min()
                .map(|sec| (sec - cx.now().timestamp().as_second()).max(0));
            div()
                .child(match left {
                    Some(n) if n < 3600 => format!("{upcoming} · {} 分钟后", (n + 59) / 60),
                    _ => upcoming,
                })
                .into_any_element()
        };
        let header = isola_ui::templates::Header::default()
            .left(hint)
            .right(
                controls::icon_button("new-alarm", "＋", move || {
                    draft.replace(Some(Draft::new(None)));
                })
                .bg(rgb(cx.theme.control)),
            )
            .render()
            .caption(cx.theme);
        let list = if data.rows.is_empty() {
            isola_ui::templates::centered("点击 ＋ 添加闹钟").caption(cx.theme)
        } else {
            self.scroll
                .rows("alarms", data.rows.len(), 42., 118., cx.frame.ui_now, |i| {
                    let r = &data.rows[i];
                    let id = r.id;
                    let item = r.clone();
                    let draft = self.draft.clone();
                    let send = self.send.clone();
                    let delete = send.clone();
                    let on = r.due.is_some();
                    div()
                        .group("alarm-row")
                        .flex()
                        .flex_none()
                        .items_center()
                        .pr(px(5.))
                        .gap(px(7.))
                        .child(
                            div()
                                .id(("edit", id as usize))
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap(px(9.))
                                .cursor_pointer()
                                .child(
                                    div()
                                        .text_size(px(20.))
                                        .opacity(if on { 1. } else { 0.48 })
                                        .child(r.rule.label()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .min_w_0()
                                        .truncate()
                                        .opacity(if on { 1. } else { 0.65 })
                                        .text_color(rgb(cx.theme.secondary))
                                        .child(if r.snoozed {
                                            "稍后提醒".into()
                                        } else {
                                            format!("{}  {}", repeat(r.rule.days), r.label)
                                        }),
                                )
                                .on_click(move |_, w, _| {
                                    draft.replace(Some(Draft::new(Some(&item))));
                                    w.refresh()
                                }),
                        )
                        .child(
                            controls::Switch::new(("enable", id as usize), "", f32::from(on))
                                .render(move || send(Action::Enable(id, !on))),
                        )
                        .child(
                            div()
                                .id(("remove", id as usize))
                                .cursor_pointer()
                                .size(px(18.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(15.))
                                .text_color(rgb(cx.theme.secondary))
                                .opacity(0.)
                                .group_hover("alarm-row", |s| s.opacity(1.))
                                .child("×")
                                .on_click(move |_, _, _| delete(Action::Delete(id))),
                        )
                })
        };
        isola_ui::templates::PanelTemplate::new(list)
            .header(header)
            .render()
            .px(px(18.))
            .py(px(8.))
            .into_any_element()
    }
}
