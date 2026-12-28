//! 独立日历面板。缓存今日摘要和当前六周，秒表或毫秒刷新时不重复计算农历。
mod input;
use crate::*;
use gpui::Div;
use isola_core::calendar::Birthday;
use isola_core::calendar::navigation::{self, JumpError, distance};
use isola_core::calendar::{Day, DayKind, Holidays, grid};
use jiff::civil::Date;

/// 假期和补班共用的次级强调色。
const REST: u32 = 0x79dcb4;
/// 补班沿用闹钟暖色，避免与红色警告混淆。
const WORK: u32 = 0xffb55c;
/// 每列占 41 个逻辑像素，居中排列七列。
const CELL: f32 = 41.;

/// 日期页保留自己的选中日期，闹钟接管期间不重置。
pub(crate) struct CalendarState {
    /// 本次庆祝的单调起点。
    pub greeting: Option<Instant>,
    /// 月份切换时交叉淡化网格，不缩放面板。
    pub turn: Motion,
    /// 今天圆形的轻量反馈。
    pub pulse: Motion,
    /// 旧月份仅在过渡中绘制，不参与点击。
    previous: Vec<Day>,
    /// 切换方向，直接输入时为零。
    direction: f32,
    /// 标题输入草稿。
    edit: Option<input::Jump>,
    /// 复制提示，true 表示农历。
    copied: Option<bool>,
    /// 再次复制时撤销旧提示。
    feedback: Option<Task<()>>,
    /// 触控板累计距离。
    wheel: f32,
    /// 最近一次指针滚动。
    last_delta: Instant,
    /// 上次完成翻月的时刻。
    last_scroll: Option<Instant>,
    /// 最近有效的年度索引。
    data: Holidays,
    /// 今天的信息，与用户选中日期分开。
    today: Day,
    /// 按日更新的月日文字，不随毫秒时钟重复格式化。
    stamp: gpui::SharedString,
    /// 系统区域设置不影响英文缩写。
    weekday: gpui::SharedString,
    /// 下方悬停卡片的第二段，可为空。
    summary: Option<String>,
    /// 按当前字体测量的逻辑宽度，零表示失效。
    pub preview_width: f32,
    /// 生日与节假日倒数范围。
    limits: (u16, u16),
    /// 仅在日期或有效隐私偏好改变时重算。
    birthday: Option<Birthday>,
    /// 当前浏览日期。
    selected: Date,
    /// 当前月的完整六周。
    cells: Vec<Day>,
}
impl CalendarState {
    /// 先计算今天，首次展开时才准备月视图。
    pub fn new(data: Holidays) -> Self {
        let selected = jiff::ZonedDateTime::now().date();
        let today = Day::new(selected, &data);
        let summary = today.summary(&data);
        Self {
            pulse: Motion::new(1., FEEDBACK),
            previous: vec![],
            direction: 0.,
            edit: None,
            copied: None,
            feedback: None,
            wheel: 0.,
            last_delta: Instant::now(),
            last_scroll: None,
            greeting: None,
            turn: Motion::new(1., FEEDBACK),
            stamp: selected.strftime("%m.%d").to_string().into(),
            weekday: selected.strftime("%a").to_string().into(),
            today,
            summary,
            preview_width: 0.,
            limits: (7, 7),
            birthday: None,
            data,
            selected,
            cells: vec![],
        }
    }
    /// 每次只流动一圈。
    pub fn glow(&self, now: Instant) -> Option<f32> {
        let t = now.saturating_duration_since(self.greeting?).as_secs_f32() / 1.6;
        (t < 1.).then_some(t)
    }
    /// 更新日历缓存，不改变选中状态。
    pub fn replace(&mut self, data: Holidays) {
        self.today = Day::new(self.today.date, &data);
        self.preview_width = 0.;
        self.summary = self
            .today
            .summary_with_limits(&data, self.birthday, self.limits);
        if !self.cells.is_empty() {
            self.cells = grid(self.selected, &data);
        }
        self.data = data;
    }
    /// 午夜切换或系统调时，只有此前跟随今天的光标一起移动。
    pub fn refresh(&mut self, date: Date, birthday: Option<Birthday>, limits: (u16, u16)) {
        if self.birthday != birthday || self.limits != limits {
            self.limits = limits;
            self.birthday = birthday;
            self.preview_width = 0.;
            self.summary = self.today.summary_with_limits(&self.data, birthday, limits);
        }
        if date == self.today.date {
            return;
        }
        let follow = self.selected == self.today.date;
        self.today = Day::new(date, &self.data);
        self.stamp = date.strftime("%m.%d").to_string().into();
        self.weekday = date.strftime("%a").to_string().into();
        self.preview_width = 0.;
        self.summary = self.today.summary_with_limits(&self.data, birthday, limits);
        if follow {
            let edit = self.edit.take();
            self.select(date);
            self.edit = edit;
        }
    }
    /// 相邻月淡色日期可以直接点击。只在月份变化时重建网格。
    fn select(&mut self, date: Date) {
        if !(1900..=2100).contains(&date.year()) {
            return;
        }
        self.cancel_edit();
        if self.cells.is_empty() || date.first_of_month() != self.selected.first_of_month() {
            if !self.cells.is_empty() {
                let now = Instant::now();
                let start = if self.turn.running(now) {
                    1. - self.turn.sample(now)
                } else {
                    0.
                };
                self.direction = if date > self.selected { 1. } else { -1. };
                self.turn = Motion::new(start, FEEDBACK);
                self.turn.target(1., Instant::now());
            }
            self.previous = std::mem::replace(&mut self.cells, grid(date, &self.data));
        }
        self.selected = date;
    }
    /// 退出编辑，同时清除与此前选择绑定的复制反馈。
    pub fn cancel_edit(&mut self) {
        self.edit = None;
        self.copied = None;
        self.feedback = None;
    }
    /// 选中日期的摘要和复制功能读取同一份数据。
    fn chosen(&self) -> &Day {
        self.cells
            .iter()
            .find(|day| day.date == self.selected)
            .unwrap_or(&self.today)
    }
    /// 返回今天不展示经过的中间月份。
    pub fn home(&mut self) {
        self.select(self.today.date);
        self.direction = 0.;
        self.pulse = Motion::new(0., Duration::from_millis(210));
        self.pulse.target(1., Instant::now());
    }
}
impl Island {
    /// 展示前先检查隐私，月历、预览和常驻共用此入口。
    pub(crate) fn birthday(&self) -> Option<Birthday> {
        self.prefs
            .calendar
            .birthday
            .filter(|_| self.calendar_visible() && self.privacy().preview(true))
    }
    /// 仅保留一项附加信息。班休变化优先于普通生日倒数。
    pub(crate) fn date_summary(&self) -> Option<&str> {
        self.calendar.summary.as_deref()
    }
    /// 常驻只给调休例外着色，空间紧张时优先保留日期数字。
    pub(crate) fn date_readout(&self, width: f32) -> Div {
        let day = &self.calendar.today;
        let show = ((width - 60.) / 24.).clamp(0., 1.);
        let color = match day.kind {
            DayKind::Rest { .. } => REST,
            DayKind::Makeup => WORK,
            _ => 0xa5a5ac,
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4. * show))
            .line_height(px(18.))
            .child(
                div()
                    .text_size(crate::theme::text(14.))
                    .child(self.calendar.stamp.clone()),
            )
            .when(show > 0., |d| {
                d.child(
                    div()
                        .relative()
                        .bottom(px(2.))
                        .flex()
                        .justify_center()
                        .text_size(crate::theme::text(9.5))
                        .text_color(rgb(color))
                        .w(crate::theme::text(19. * show))
                        .overflow_hidden()
                        .opacity(show)
                        .when_else(
                            self.birthday().and_then(|b| b.age_on(day.date)).is_some(),
                            |v| v.child(surface::cake()),
                            |v| v.child(self.calendar.weekday.clone()),
                        ),
                )
            })
    }
    /// 按真实字形预留两侧各 18 像素，字体、内容变化才重新测量。
    pub(crate) fn measure_preview(&mut self) {
        if self.calendar.preview_width > 0. {
            return;
        }
        let measure = |v: &str, size| f32::from(self.shape(v, size).width) / theme::scale();
        let width = 36.
            + measure(&self.calendar.today.lunar, 12.)
            + self.date_summary().map_or(0., |s| 16. + measure(s, 11.));
        self.calendar.preview_width = width.ceil().clamp(108., 260.);
    }
    /// 一条摘要，倒数数字比辅助文字稍亮。
    pub(crate) fn date_preview(&self) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .px(px(18.))
            .max_w(px(self.calendar.preview_width))
            .whitespace_nowrap()
            .text_size(crate::theme::text(12.))
            .child(div().flex_none().child(self.calendar.today.lunar.clone()))
            .when_some(self.date_summary(), |v, s| {
                let tint = if s.contains("补班") {
                    WORK
                } else if s.contains("生日") {
                    0xffcc80
                } else if s.contains("放假") {
                    REST
                } else {
                    0xb8b8bf
                };
                let line = div()
                    .flex()
                    .min_w_0()
                    .overflow_hidden()
                    .text_size(crate::theme::text(11.))
                    .text_color(rgb(tint));
                v.child(
                    if let Some((what, n)) = s.strip_suffix(" 天").and_then(|s| s.rsplit_once(' '))
                    {
                        line.child(what.to_owned())
                            .child(div().text_color(rgb(0xf5f5f7)).child(format!(" {n} ")))
                            .child("天")
                    } else {
                        line.child(div().truncate().child(s.to_owned()))
                    },
                )
            })
    }
    /// 整格响应指针。今天实心，其他选中日期仅使用柔和底色。
    fn calendar_cell(
        &self,
        i: usize,
        day: &Day,
        old: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let date = day.date;
        let selected = date == self.calendar.selected;
        let today = date == self.calendar.today.date;
        let outside = date.month()
            != if old {
                self.calendar.previous[15].date.month()
            } else {
                self.calendar.selected.month()
            };
        let size = if today && !self.reduced {
            20. + 1.6 * (self.calendar.pulse.sample(Instant::now()) * std::f32::consts::PI).sin()
        } else {
            20.
        };
        let mark = match day.kind {
            DayKind::Rest { .. } => Some(("休", REST)),
            DayKind::Makeup => Some(("班", WORK)),
            _ => None,
        };
        let birthday = self.birthday().and_then(|b| b.age_on(date)).is_some();
        let tint = if birthday || !day.events.is_empty() {
            0xffbd73
        } else {
            0x86868f
        };
        div()
            .id(("date", i + if old { 42 } else { 0 }))
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .w(px(CELL))
            .h(px(35.))
            .rounded(px(10.))
            .opacity(if outside { 0.54 } else { 1. })
            .when(selected && !today, |d| d.bg(rgba(0xffffff16)))
            .when(!today, |d| d.hover(|s| s.bg(rgba(0xffffff20))))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(size))
                    .rounded_full()
                    .text_size(crate::theme::text(11.5))
                    .line_height(px(17.))
                    .when(today, |d| d.bg(rgb(0xf6f6f8)).text_color(rgb(0x111114)))
                    .child(date.day().to_string()),
            )
            .child(
                div()
                    .text_size(crate::theme::text(9.))
                    .line_height(px(13.))
                    .text_color(rgb(tint))
                    .child(if birthday {
                        "生日".to_owned()
                    } else {
                        day.short.clone()
                    }),
            )
            .when_some(mark, |d, (label, color)| {
                d.child(
                    div()
                        .absolute()
                        .right(px(2.))
                        .top(px(2.))
                        .text_size(crate::theme::text(8.))
                        .line_height(px(10.))
                        .text_color(rgb(color))
                        .child(label),
                )
            })
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                if old || !(1900..=2100).contains(&date.year()) {
                    return;
                }
                let copy = e.click_count() == 2 && this.calendar.selected == date;
                this.calendar.select(date);
                if copy {
                    this.copy_date(false, cx)
                }
                cx.notify();
            }))
    }
    /// 独立日历没有时间页签。底行展示所选日期，未覆盖年份不猜测调休。
    pub(crate) fn calendar_face(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let state = &self.calendar;
        let date = state.selected;
        let chosen = state.chosen();
        let info = match &chosen.kind {
            DayKind::Makeup => "补班".to_owned(),
            DayKind::Rest { name, index, total } => format!("{name}假期 {index}/{total}"),
            _ if !chosen.events.is_empty() => chosen.events.join(" · "),
            _ => distance(state.today.date, date),
        };
        let error = state.edit.as_ref().and_then(|edit| edit.error);
        let info = match error {
            Some(JumpError::Invalid) => "日期无效".to_owned(),
            Some(JumpError::Range) => "支持 1900–2100 年".to_owned(),
            None => {
                if let Some(age) = self.birthday().and_then(|b| b.age_on(date)) {
                    format!("生日 · {age} 岁")
                } else {
                    info
                }
            }
        };
        let info = if let Some(edit) = &state.edit
            && error.is_none()
        {
            navigation::parse(&edit.buffer.current.text, state.today.date, date)
                .ok()
                .filter(|d| *d != date)
                .map(|d| d.to_string())
                .unwrap_or_default()
        } else {
            info
        };
        let fade = if self.reduced {
            1.
        } else {
            state.turn.sample(Instant::now())
        };
        let same_month = date.first_of_month() == state.today.date.first_of_month();
        let is_today = date == state.today.date;
        let nav = |id, label, step: i32, cx: &mut Context<Self>| {
            components::button(id, label, false)
                .when(step != 0, |d| {
                    d.bg(rgba(0)).text_size(crate::theme::text(16.))
                })
                .when(step == 0 && same_month, |d| d.bg(rgba(0)))
                .when(step == 0 && is_today, |d| d.text_color(rgb(0x92929b)))
                .h(px(24.))
                .px(px(9.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if step == 0 {
                        this.calendar.home()
                    } else {
                        this.calendar.step(jiff::Span::new().months(step))
                    }
                    cx.notify();
                }))
        };
        let copy_button = |id, lunar: bool, text: String, cx: &mut Context<Self>| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .h(px(23.))
                .w(px(if lunar { 86. } else { 59. }))
                .cursor_pointer()
                .rounded(px(6.))
                .hover(|s| s.bg(rgba(0xffffff0b)))
                .when_else(
                    state.copied == Some(lunar),
                    |v| v.child(surface::check(1.)),
                    |v| v.child(text),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.copy_date(lunar, cx)))
        };
        div()
            .id("calendar-panel")
            .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, _, cx| {
                this.calendar.scroll(e);
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.calendar.edit.take().is_some() {
                        cx.notify()
                    }
                }),
            )
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .pt(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .w(px(280.))
                    .h(px(28.))
                    .gap(px(5.))
                    .child(self.calendar_title(cx))
                    .child(div().flex_1())
                    .child(nav("previous-month", "‹", -1, cx))
                    .child(nav("today", "今天", 0, cx))
                    .child(nav("next-month", "›", 1, cx)),
            )
            .child(div().flex().h(px(22.)).items_center().children(
                ["一", "二", "三", "四", "五", "六", "日"].map(|name| {
                    div()
                        .flex()
                        .justify_center()
                        .w(px(CELL))
                        .text_size(crate::theme::text(10.))
                        .text_color(rgb(0x95959f))
                        .child(name)
                }),
            ))
            .child(
                div()
                    .relative()
                    .w(px(303.))
                    .h(px(210.))
                    .overflow_hidden()
                    .when(fade < 1. && !state.previous.is_empty(), |v| {
                        v.child(self.month_grid(
                            &state.previous,
                            true,
                            1. - fade,
                            -state.direction * 8. * fade,
                            cx,
                        ))
                    })
                    .child(self.month_grid(
                        &state.cells,
                        false,
                        fade,
                        state.direction * 8. * (1. - fade),
                        cx,
                    )),
            )
            .child(
                div()
                    .mt(px(6.))
                    .border_t_1()
                    .border_color(rgba(0xffffff11))
                    .w(px(278.))
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .text_size(crate::theme::text(11.))
                    .child(copy_button(
                        "copy-solar",
                        false,
                        format!("{}月{}日", date.month(), date.day()),
                        cx,
                    ))
                    .child(copy_button("copy-lunar", true, chosen.lunar.clone(), cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_right()
                            .truncate()
                            .text_color(rgb(if error.is_some() { 0xff988c } else { 0xb5b5be }))
                            .child(info),
                    ),
            )
    }

    /// 新旧网格重叠过渡，保留固定六行。退场层遮断事件。
    fn month_grid(
        &self,
        days: &[Day],
        old: bool,
        alpha: f32,
        offset: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .absolute()
            .top_0()
            .left(px(8. + offset))
            .w(px(287.))
            .h(px(210.))
            .opacity(alpha)
            .children(days.chunks(7).enumerate().map(|(row, week)| {
                div().flex().children(
                    week.iter()
                        .enumerate()
                        .map(|(col, d)| self.calendar_cell(row * 7 + col, d, old, cx)),
                )
            }))
            .when(old, |v| {
                v.child(div().absolute().top_0().left_0().size_full().occlude())
            })
    }
}
