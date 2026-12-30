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
        )
    }
}
/// 响铃和列表共同使用真实快照。
pub struct Alarms {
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
        self.data.borrow().notify && self.first().is_some()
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
        if d.digits.borrow_mut().handle(event) {
            return true;
        }
        match event {
            Edit::Confirm => (self.send)(d.save()),
            Edit::Cancel => {}
            _ => return false,
        }
        self.reset();
        true
    }
    /// 同时到达时依次处理，不清除其他记录。
    fn actions(&self, cx: &RenderContext<'_>, id: i64) -> gpui::Div {
        let send = self.send.clone();
        let later = send.clone();
        div()
            .flex()
            .gap(px(8.))
            .child(
                controls::pill("later", cx.theme, Pill::default(), move || {
                    later(Action::Snooze(id))
                })
                .child("稍后5分"),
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
        let done = close.clone();
        let days = d.days.clone();
        let mask = days.get();
        let send = self.send.clone();
        let row = controls::choice_group(
            "alarm-days",
            cx.theme,
            DAYS.iter()
                .enumerate()
                .map(|(i, v)| (i, mask & (1 << i) != 0, div().text_size(px(12.)).child(*v))),
            move |i| days.set(days.get() ^ (1 << i)),
        );
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .gap(px(6.))
            .child(controls::time_segments("alarm-time", &d.digits, cx.theme))
            .child(div().caption(cx.theme).child(repeat(mask)))
            .child(div().w(px(256.)).child(row))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(
                        controls::pill("back", cx.theme, Pill::default(), move || {
                            close.take();
                        })
                        .child("取消"),
                    )
                    .child(
                        controls::pill(
                            "save",
                            cx.theme,
                            Pill {
                                primary: true,
                                ..Default::default()
                            },
                            move || {
                                send(d.save());
                                done.take();
                            },
                        )
                        .child("保存"),
                    ),
            )
            .into_any_element()
    }
}
/// 列表展示实际重复日。
fn repeat(days: u8) -> String {
    match days {
        0 => "单次".into(),
        127 => "每天".into(),
        31 => "周一至周五".into(),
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
    fn measure(&self, _: &gpui::Window, _: &Theme) -> f32 {
        122.
    }
    fn refresh(&self, _: &RenderContext<'_>) -> Refresh {
        Refresh::Idle
    }
    fn render_compact(&self, cx: &RenderContext<'_>) -> AnyElement {
        div()
            .text_color(rgb(cx.theme.accent))
            .text_size(px(13.))
            .child(
                self.first()
                    .map_or(String::new(), |r| format!("闹钟  {}", r.rule.label())),
            )
            .into_any_element()
    }
}
impl Preview for Alarms {
    fn render_preview(&self, cx: &RenderContext<'_>) -> AnyElement {
        isola_ui::templates::centered(div().children(self.first().map(|r| self.actions(cx, r.id))))
            .into_any_element()
    }
}
impl Panel for Alarms {
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let data = self.data.borrow();
        if data.failed || !cx.ticking() {
            return isola_ui::templates::centered(if data.failed {
                "闹钟存储不可用"
            } else {
                "模拟中 · 真实闹钟只在后台运行"
            })
            .into_any_element();
        }
        if let Some(r) = self.first() {
            return isola_ui::templates::centered(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.))
                    .child("闹钟提醒")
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
            .unwrap_or_else(|| "闹钟".into());
        let header = isola_ui::templates::Header::default()
            .left(upcoming)
            .right(controls::icon_button("new-alarm", "＋", move || {
                draft.replace(Some(Draft::new(None)));
            }))
            .render()
            .caption(cx.theme);
        let mut list = div()
            .id("alarms")
            .size_full()
            .overflow_y_scroll()
            .text_size(px(12.));
        if data.rows.is_empty() {
            list = list.child(isola_ui::templates::centered("点击 ＋ 添加闹钟").caption(cx.theme));
        }
        for r in &data.rows {
            let id = r.id;
            let item = r.clone();
            let draft = self.draft.clone();
            let send = self.send.clone();
            let delete = send.clone();
            let on = r.due.is_some();
            list = list.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(37.))
                    .gap(px(7.))
                    .child(
                        div()
                            .id(("edit", id as usize))
                            .flex_1()
                            .flex()
                            .items_center()
                            .gap(px(9.))
                            .cursor_pointer()
                            .child(div().text_size(px(18.)).child(r.rule.label()))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(rgb(cx.theme.secondary))
                                    .child(if r.snoozed {
                                        "稍后提醒".into()
                                    } else {
                                        repeat(r.rule.days)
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
                            .child("删除")
                            .on_click(move |_, _, _| delete(Action::Delete(id))),
                    ),
            );
        }
        isola_ui::templates::PanelTemplate::new(list)
            .header(header)
            .render()
            .px(px(18.))
            .py(px(8.))
            .into_any_element()
    }
}
