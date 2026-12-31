//! 常驻读数与预览始终使用今天，面板独立维护浏览位置。日历只读服务快照。
use super::{CalendarConfig, Cursor, Style, WeekStart};
use gpui::{AnyElement, Window, div, prelude::*, px, rgb, rgba};
use isola_core::{
    calendar::{Day, DayKind, Holidays, grid_start, navigation},
    component::{Component, ComponentContext, ComponentDescriptor, ComponentId, Refresh},
    input::Edit,
};
use isola_ui::{
    controls::{Copyable, TextField, button, icon_button},
    theme::Theme,
    view::{Compact, Focus, Panel, Preview, RenderContext, View},
};
use jiff::civil::Date;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
/// 星期位始终从周一开始。
const WEEK: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];
/// 临时错误仅占据右下角。复制反馈与错误提示独立。
#[derive(Default)]
struct Browse {
    /// 日期锚点。
    cursor: Cell<Cursor>,
    /// 输入框仅在点击标题后激活。
    field: RefCell<Option<TextField>>,
    /// 年月字段选区。
    year: Cell<bool>,
    /// 导航边界提示。
    error: Cell<Option<Instant>>,
    /// 触控板连续事件限频。
    wheel: Cell<Option<Instant>>,
}
impl Browse {
    /// 放弃草稿不提交，也不吞掉目标控件的点击。
    fn cancel(&self) {
        if let Some(field) = self.field.take() {
            field.blur();
        }
        self.error.take();
    }
    /// 日期动作退出行内编辑。
    fn step(&self, today: Date, m: i32, d: i32) {
        self.cancel();
        let mut c = self.cursor.get();
        self.error.set((!c.step(today, m, d)).then(Instant::now));
        self.cursor.set(c)
    }
    /// 选中前检查相邻月份是否超出边界。
    fn choose(&self, date: Date) {
        self.cancel();
        let mut c = self.cursor.get();
        self.error.set((!c.choose(date)).then(Instant::now));
        self.cursor.set(c)
    }
}
/// 缓存今天和浏览月，秒表和毫秒读数重绘不触发农历重复计算。
#[derive(Default)]
pub(crate) struct Calendar {
    /// 当前配置。
    prefs: CalendarConfig,
    /// 只读班休表。
    h: Arc<Holidays>,
    /// 实例私有交互。
    nav: Rc<Browse>,
    /// 最新业务日。
    today: Cell<Option<Date>>,
    /// 预览主副文案。
    line: RefCell<(String, String)>,
    /// 月格及切换方向。
    month: RefCell<Option<(Date, Vec<Day>)>>,
    /// 月份淡入的开始时间与方向。
    transition: Cell<Option<(Instant, f32)>>,
    /// 仅公历日期可复制，反馈不改变农历位置。
    copy: Copyable,
}
impl<P: AsRef<CalendarConfig>> Component<P> for Calendar {
    fn descriptor(&self) -> ComponentDescriptor<P> {
        ComponentDescriptor {
            id: ComponentId("calendar"),
            name: "日历",
            enabled: |p| p.as_ref().enabled,
        }
    }
    fn activate(&mut self, cx: &ComponentContext<'_, P>) {
        self.update(cx)
    }
    fn update(&mut self, cx: &ComponentContext<'_, P>) {
        if self.prefs == *cx.preferences.as_ref() && Arc::ptr_eq(&self.h, &cx.services.holidays) {
            return;
        }
        self.prefs = cx.preferences.as_ref().clone();
        self.h = cx.services.holidays.clone();
        self.today.set(None);
        self.month.take();
    }
    fn deactivate(&mut self) {
        *self = Self::default()
    }
}
impl<P: AsRef<CalendarConfig>> View<P> for Calendar {
    fn compact(&self) -> Option<&dyn Compact> {
        Some(self)
    }
    fn focus(&self, _: Option<&str>) -> Option<&dyn Focus> {
        Some(self)
    }
    fn preview(&self, _: Option<&str>) -> Option<&dyn Preview> {
        self.prefs.preview.then_some(self)
    }
    fn panel(&self) -> Option<&dyn Panel> {
        Some(self)
    }
    fn select(&self, _: Option<&'static str>) {
        self.nav.cursor.take();
        self.nav.cancel();
        self.month.take();
    }
    fn panel_closed(&self) {
        self.nav.cancel();
    }
    fn text_field(&self) -> Option<TextField> {
        self.nav.field.borrow().clone()
    }
    fn editor_key(&self, event: Edit) -> bool {
        let Some(field) = self.nav.field.borrow().clone() else {
            return false;
        };
        let Some(today) = self.today.get() else {
            return false;
        };
        let selected = self.nav.cursor.get().selected.unwrap_or(today);
        let parsed = || navigation::parse(&field.value(), today, selected);
        match event {
            Edit::Cancel => {
                self.nav.cancel();
            }
            Edit::Confirm => match parsed() {
                Ok(date) => self.nav.choose(date),
                Err(_) => self.nav.error.set(Some(Instant::now())),
            },
            Edit::Cycle { .. } | Edit::Step(_) => {
                let mut value = field;
                if let Edit::Step(n) = event {
                    let m = if self.nav.year.get() { 12 } else { 1 };
                    let Ok(d) = navigation::shift(
                        navigation::parse(&value.value(), today, selected).unwrap_or(selected),
                        jiff::Span::new().months(m * n),
                    ) else {
                        self.nav.error.set(Some(Instant::now()));
                        return true;
                    };
                    value = TextField::editing(&d.strftime("%Y-%m").to_string());
                } else {
                    self.nav.year.set(!self.nav.year.get())
                }
                if self.nav.year.get() {
                    value.select_range(0, 4)
                } else {
                    value.select_range(5, 7)
                }
                self.nav.field.replace(Some(value));
            }
            _ => return false,
        }
        true
    }
    fn key(&self, event: Edit, _: bool) -> bool {
        let Some(today) = self.today.get() else {
            return false;
        };
        let days = match event {
            Edit::Confirm => 0,
            Edit::Previous => -1,
            Edit::Next => 1,
            Edit::Step(n) => -7 * n.signum(),
            _ => return false,
        };
        self.nav.step(today, 0, days);
        true
    }
}
impl Calendar {
    /// 同步当天摘要。没有额外事项时自然收短。
    fn sync(&self, d: Date) {
        if self.today.replace(Some(d)) == Some(d) {
            return;
        }
        let mut day = Day::new(d, &self.h);
        day.events.retain(|e| {
            if Some(e) == day.term.as_ref() {
                self.prefs.solar_terms
            } else {
                self.prefs.festivals
            }
        });
        let summary = if self.prefs.holidays {
            day.summary(&self.h)
        } else {
            day.events.first().cloned()
        };
        let main = if self.prefs.lunar {
            day.lunar
        } else {
            format!("星期{}", WEEK[d.weekday().to_monday_zero_offset() as usize])
        };
        self.line.replace((main, summary.unwrap_or_default()));
    }
    /// 月格标题优先级与底部完整信息分开处理。
    fn event<'a>(&self, day: &'a Day) -> Option<&'a str> {
        day.events
            .iter()
            .find(|e| {
                if Some(*e) == day.term.as_ref() {
                    self.prefs.solar_terms
                } else {
                    self.prefs.festivals
                }
            })
            .map(String::as_str)
    }
}
impl Compact for Calendar {
    fn measure(&self, _: &Window, _: &Theme) -> f32 {
        match self.prefs.style {
            Style::English => 68.,
            Style::Chinese => 96.,
            Style::Date => 48.,
            Style::Weekday => 34.,
            Style::Lunar => 86.,
        }
    }
    fn render_compact(&self, cx: &RenderContext<'_>) -> AnyElement {
        let d = cx.date();
        self.sync(d);
        let weekday = format!("周{}", WEEK[d.weekday().to_monday_zero_offset() as usize]);
        let (main, sub) = match self.prefs.style {
            Style::English => (
                d.strftime("%m.%d").to_string(),
                Some(d.strftime("%a").to_string()),
            ),
            Style::Chinese => (format!("{}月{}日", d.month(), d.day()), Some(weekday)),
            Style::Date => (d.strftime("%m.%d").to_string(), None),
            Style::Weekday => (weekday, None),
            Style::Lunar => (
                if self.prefs.lunar {
                    self.line.borrow().0.clone()
                } else {
                    Day::new(d, &self.h).lunar
                },
                None,
            ),
        };
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(14.))
            .child(main)
            .children(sub.map(|s| {
                div()
                    .text_size(px(10.))
                    .text_color(rgb(cx.theme.secondary))
                    .child(s)
            }))
            .into_any_element()
    }
    fn refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        if !cx.ticking() {
            return Refresh::Idle;
        }
        let delay = cx
            .date()
            .tomorrow()
            .ok()
            .and_then(|d| {
                d.at(0, 0, 0, 0)
                    .to_zoned_datetime(cx.now().time_zone().clone())
                    .ok()
            })
            .map_or(60000, |d| {
                d.timestamp().as_millisecond() - cx.now().timestamp().as_millisecond()
            });
        Refresh::After(Duration::from_millis(delay.max(1) as u64))
    }
}
impl Focus for Calendar {
    fn focus_width(&self, _: &Window, _: &Theme) -> f32 {
        if self.prefs.lunar { 216. } else { 132. }
    }
    fn focus_refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        self.refresh(cx)
    }
    fn render_focus(&self, cx: &RenderContext<'_>) -> AnyElement {
        self.sync(cx.date());
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .text_size(px(14.))
            .child(cx.date().strftime("%Y.%m.%d %a").to_string())
            .when(self.prefs.lunar, |v| {
                v.child(
                    div()
                        .text_color(rgb(cx.theme.secondary))
                        .child(self.line.borrow().0.clone()),
                )
            })
            .into_any_element()
    }
}
impl Preview for Calendar {
    fn opens_panel(&self) -> bool {
        true
    }
    fn minimum_delay(&self) -> Duration {
        Duration::from_millis(650)
    }
    fn preferred_size(&self) -> (f32, f32) {
        let (a, b) = &*self.line.borrow();
        let width = |s: &str| {
            s.chars()
                .map(|c| if c.is_ascii() { 7. } else { 12.5 })
                .sum::<f32>()
        };
        (
            width(a) + width(b) + if b.is_empty() { 36. } else { 54. },
            44.,
        )
    }
    fn render_preview(&self, cx: &RenderContext<'_>) -> AnyElement {
        self.sync(cx.date());
        let (a, b) = self.line.borrow().clone();
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(16.))
            .whitespace_nowrap()
            .text_size(px(12.))
            .child(a)
            .when(!b.is_empty(), |v| {
                v.child(div().text_color(rgb(0xb8b8bf)).truncate().child(b))
            })
            .into_any_element()
    }
}
impl Panel for Calendar {
    fn panel_size(&self) -> (f32, f32) {
        (300., 298.)
    }
    fn panel_refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        let now = cx.frame.ui_now;
        if cx.animate
            && self.transition.get().is_some_and(|(at, _)| {
                now.saturating_duration_since(at) < Duration::from_millis(160)
            })
        {
            return Refresh::Frame;
        }
        let hint = self
            .nav
            .error
            .get()
            .and_then(|at| (at + Duration::from_secs(2)).checked_duration_since(now))
            .map_or(Refresh::Idle, Refresh::After);
        hint.merge(self.copy.refresh(now))
    }
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let t = cx.theme;
        let today = cx.date();
        self.sync(today);
        let date = self.nav.cursor.get().selected.unwrap_or(today);
        let mut month = self.month.borrow_mut();
        let sunday = self.prefs.week_start == WeekStart::Sunday;
        if month
            .as_ref()
            .is_none_or(|(first, _)| *first != date.first_of_month())
        {
            self.transition.set(
                month
                    .as_ref()
                    .map(|(old, _)| (cx.frame.ui_now, if date > *old { 1. } else { -1. })),
            );
            *month = Some((date.first_of_month(), grid_start(date, &self.h, sunday)));
        }
        let Some((_, days)) = month.as_ref() else {
            return div().into_any_element();
        };
        let nav = self.nav.clone();
        let mut header = div()
            .w_full()
            .flex()
            .items_center()
            .h(px(27.))
            .child(if let Some(field) = nav.field.borrow().as_ref() {
                let n = nav.clone();
                field
                    .render(t, "年月或日期")
                    .on_mouse_down_out(move |_, w, _| {
                        n.cancel();
                        w.refresh();
                    })
                    .into_any_element()
            } else {
                let n = nav.clone();
                button("edit-month", move || {
                    n.field.replace(Some(TextField::editing(
                        &date.strftime("%Y-%m").to_string(),
                    )));
                    n.year.set(false)
                })
                .text_size(px(14.))
                .child(format!("{}年{}月", date.year(), date.month()))
                .into_any_element()
            })
            .child(div().flex_1().min_w(px(3.)));
        for (i, (label, m, d)) in [
            ("«", -1, 0),
            ("‹", 0, -1),
            ("今天", 0, 0),
            ("›", 0, 1),
            ("»", 1, 0),
        ]
        .into_iter()
        .enumerate()
        {
            let n = self.nav.clone();
            header = header.child(
                icon_button(("browse", i), label, move || n.step(today, m, d))
                    .w(px(if i == 2 { 36. } else { 21. }))
                    .text_size(px(if i == 2 { 11. } else { 16. }))
                    .text_color(rgb(t.secondary)),
            );
        }
        let (x, alpha) =
            self.transition
                .get()
                .filter(|_| cx.animate)
                .map_or((0., 1.), |(at, dir)| {
                    isola_ui::motion::page_entry(cx.frame.ui_now.saturating_duration_since(at), dir)
                });
        let mut grid = div()
            .relative()
            .left(px(x))
            .opacity(alpha)
            .flex()
            .flex_col()
            .w_full();
        let mut detail = div()
            .flex()
            .items_center()
            .h(px(28.))
            .w_full()
            .text_size(px(11.))
            .border_t_1()
            .border_color(rgb(t.control));
        for (r, week) in days.chunks(7).enumerate() {
            let mut row = div().flex().w_full().h(px(33.));
            for (col, d) in week.iter().enumerate() {
                let value = d.date;
                let n = self.nav.clone();
                let mark = if self.prefs.holidays {
                    match d.kind {
                        DayKind::Rest { .. } => "休",
                        DayKind::Makeup => "班",
                        _ => "",
                    }
                } else {
                    ""
                };
                let event = self.event(d);
                let sub = event.unwrap_or(if self.prefs.lunar { &d.phase } else { "" });
                if value == date {
                    detail = detail
                        .child(self.copy.render(
                            "solar",
                            format!("{}月{}日", date.month(), date.day()),
                            date.to_string(),
                            62.,
                            t,
                        ))
                        .when(self.prefs.lunar, |v| {
                            v.child(div().w(px(74.)).truncate().child(d.lunar.clone()))
                        })
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .text_color(rgb(t.accent))
                                .child(format!("{} {mark}", event.unwrap_or(""))),
                        );
                    if nav
                        .error
                        .get()
                        .is_some_and(|at| at.elapsed() < Duration::from_secs(2))
                    {
                        detail =
                            detail.child(div().text_color(rgb(t.severity(4))).child("日期无效"))
                    } else if self.prefs.holidays
                        && (d.kind == DayKind::Unknown || self.h.invalid.contains(&date.year()))
                    {
                        let invalid = self.h.invalid.contains(&date.year());
                        let unknown = d.kind == DayKind::Unknown;
                        detail = detail.child(
                            div()
                                .id("unknown-year")
                                .text_color(rgb(t.severity(if invalid { 4 } else { 2 })))
                                .child("⚠")
                                .tooltip(move |_, cx| {
                                    cx.new(|_| {
                                        Hint(format!(
                                            "{} 年{}",
                                            date.year(),
                                            match (invalid, unknown) {
                                                (true, true) => "班休文件异常，暂按星期判断",
                                                (true, false) => "班休文件异常，沿用上次有效数据",
                                                _ => "缺少班休数据，暂按星期判断",
                                            }
                                        ))
                                    })
                                    .into()
                                }),
                        )
                    }
                }
                row = row.child(
                    button(("day", r * 7 + col), move || n.choose(value))
                        .flex_1()
                        .relative()
                        .flex_col()
                        .justify_center()
                        .rounded(px(8.))
                        .hover(|v| v.bg(rgba(0xffffff0e)))
                        .when(value.month() != date.month(), |v| v.opacity(0.46))
                        .child(
                            div()
                                .size(px(19.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.))
                                .rounded_full()
                                .when(value == today, |v| {
                                    v.bg(rgb(t.foreground)).text_color(rgb(t.surface))
                                })
                                .when(value == date && value != today, |v| v.bg(rgb(0x414145)))
                                .child(value.day().to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(9.))
                                .line_height(px(11.))
                                .text_color(rgb(if event.is_some() {
                                    0xe5be76
                                } else {
                                    t.secondary
                                }))
                                .child(sub.to_owned()),
                        )
                        .when(!mark.is_empty(), |v| {
                            v.child(
                                div()
                                    .absolute()
                                    .right(px(0.))
                                    .top(px(1.))
                                    .text_size(px(8.))
                                    .text_color(rgb(if mark == "休" {
                                        t.success
                                    } else {
                                        t.accent
                                    }))
                                    .child(mark),
                            )
                        }),
                );
            }
            grid = grid.child(row);
        }
        div()
            .size_full()
            .px(px(18.))
            .py(px(10.))
            .flex()
            .flex_col()
            .justify_between()
            .child(header)
            .child(
                div()
                    .flex()
                    .w_full()
                    .text_size(px(10.))
                    .text_color(rgb(t.secondary))
                    .children((0..7).map(|i| {
                        div()
                            .flex_1()
                            .text_center()
                            .child(WEEK[(i + if sunday { 6 } else { 0 }) % 7])
                    })),
            )
            .child(grid)
            .child(detail)
            .on_scroll(move |e, w, _| {
                if nav.field.borrow().is_some()
                    || nav
                        .wheel
                        .get()
                        .is_some_and(|at| at.elapsed() < Duration::from_millis(180))
                {
                    return;
                }
                let delta = f32::from(e.delta.pixel_delta(px(20.)).y);
                if delta.abs() >= 1. {
                    nav.wheel.set(Some(Instant::now()));
                    nav.step(today, if delta > 0. { -1 } else { 1 }, 0);
                    w.refresh();
                }
            })
            .into_any_element()
    }
}
/// 状态详情不占用底栏布局。
struct Hint(
    /// 年份及错误说明。
    String,
);
impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(rgb(0x222225))
            .rounded(px(8.))
            .p(px(8.))
            .text_size(px(11.))
            .text_color(rgb(0xeeeeee))
            .child(self.0.clone())
    }
}

#[test]
fn cancel_releases_field_and_preserves_selection() {
    let nav = Browse::default();
    let day = "2026-12-31".parse::<Date>().unwrap();
    nav.choose(day);
    let field = TextField::editing("2027-02");
    nav.field.replace(Some(field.clone()));
    nav.error.set(Some(Instant::now()));
    nav.cancel();
    assert!(!field.active());
    assert!(nav.field.borrow().is_none() && nav.error.get().is_none());
    assert_eq!(nav.cursor.get().selected, Some(day));
}
