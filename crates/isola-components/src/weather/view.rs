//! 天气三页共享一份本地只读快照。预览点击只预选详情，真正的窗口切换由岛路由。
mod chart;
use super::{Action, Forecast, Snapshot, Warning, WeatherSettings, icon::symbol};
use gpui::{AnyElement, Div, Window, div, prelude::*, px, rgb, rgba};
use isola_core::component::{
    Component, ComponentContext, ComponentDescriptor, ComponentId, Refresh,
};
use isola_ui::{
    controls::{RowScroll, button, icon_button, tab_bar},
    theme::Theme,
    view::{Compact, Focus, Panel, Preview, RenderContext, View},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};
/// 每页独立滚动。阅读记录到期后只保留当前正在看的副本。
#[derive(Default)]
struct Pages {
    /// 当前页签。
    tab: Cell<usize>,
    /// 与时间组件共用可中断的导航缓动。
    slide: RefCell<Option<isola_ui::Tween>>,
    /// 内容只渲染新页，导航条连续过渡。
    entry: Cell<Option<(std::time::Instant, f32)>>,
    /// 用户正在阅读的预警。
    detail: RefCell<Option<Warning>>,
    /// 点击预览的导航意图。
    route: RefCell<Option<Option<Warning>>>,
    /// 列表位置。
    alerts: RowScroll,
    /// 详情位置。
    body: RowScroll,
    /// 各种趋势共用同一块空间。
    chart: chart::Chart,
    /// 只在本次组件生命周期记住已读。
    seen: RefCell<super::model::ReadAlerts>,
}
impl Pages {
    /// 点击切页立即交接输入，动效从当前采样值接续。
    fn go(&self, target: usize) {
        let from = self.tab.replace(target);
        if from == target {
            return;
        }
        let now = std::time::Instant::now();
        self.entry
            .set(Some((now, if target > from { 1. } else { -1. })));
        self.slide
            .borrow_mut()
            .get_or_insert_with(|| isola_ui::Tween::new(from as f32))
            .target(target as f32, isola_ui::motion::TAB_MS, now);
    }
    /// 在预警列表与详情间切换时只重置正文滚动位置。
    fn read(&self, data: &Snapshot, item: Option<Warning>) {
        self.seen
            .borrow_mut()
            .visit(&data.data.alerts, item.as_ref(), now());
        self.chart.leave();
        self.go(2);
        self.detail.replace(item);
        self.body.reset()
    }
}
/// 由宿主提供快照写端和业务命令出口。
pub struct Weather {
    /// 当前有效配置。
    prefs: WeatherSettings,
    /// 共享缓存，不在绘制时读数据库。
    data: Rc<RefCell<Snapshot>>,
    /// 异步传递操作。
    send: Rc<dyn Fn(Action)>,
    /// 页面状态与数据源独立。
    page: Rc<Pages>,
}
/// 天气属于真实来源，不受时钟模拟影响。
fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}
/// 预警标题固定，只有小图标跟随级别。
fn warning(t: &Theme, w: &Warning) -> Div {
    super::icon::triangle(t.severity(w.rank))
}
/// 发布与截止的绝对时间必须带日期，避免跨日同一时刻歧义。
fn stamp(sec: i64) -> String {
    jiff::Timestamp::from_second(sec)
        .map(|s| {
            s.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%m月%d日 %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}
/// 无到期时间时绝不展示本地缓存上限为官方截止时间。
fn expiry(w: &Warning, time: i64) -> String {
    if !w.known_end {
        return "未提供到期时间".into();
    }
    if w.expires <= time {
        return "已到期".into();
    }
    format!("{} 到期", stamp(w.expires))
}
/// 过期时间独立于网络更新，倒计时跨过边界时及时重新绘制。
fn wake(s: &Snapshot) -> Refresh {
    let time = now();
    let seconds = s
        .data
        .alerts
        .iter()
        .filter(|w| w.expires > time)
        .map(|w| w.expires - time)
        .chain((s.data.rain_until > time).then(|| s.data.rain_until - time))
        .min()
        .unwrap_or(60)
        .min(60);
    Refresh::After(Duration::from_secs(seconds as u64))
}
/// 空数据保留稳定宽度。
fn temp(data: &Forecast) -> String {
    data.temperature
        .map_or_else(|| "–°".into(), |n| format!("{n}°"))
}
/// 行内的提示不抢占 Focus。
fn muted(t: &Theme, text: impl Into<gpui::SharedString>) -> Div {
    div()
        .text_color(rgb(t.secondary))
        .text_size(px(11.))
        .whitespace_nowrap()
        .truncate()
        .child(text.into())
}
impl Weather {
    /// 注册一次，停用和切换城市时重置浏览位置。
    pub fn new(data: Rc<RefCell<Snapshot>>, send: impl Fn(Action) + 'static) -> Self {
        Self {
            prefs: Default::default(),
            data,
            send: Rc::new(send),
            page: Default::default(),
        }
    }
    /// 点击时只确认本次看到的预警，不跨地点或跨等级确认。
    fn visibility(&self, items: Vec<(String, u8)>) -> impl Fn() + 'static {
        let cmd = Action::Visibility(
            self.data.borrow().data.location.clone(),
            items,
            self.data.borrow().sequence.wrapping_add(1),
        );
        let data = self.data.clone();
        let send = self.send.clone();
        move || {
            data.borrow_mut().apply(&cmd, now());
            send(cmd.clone())
        }
    }
}
impl<P: AsRef<WeatherSettings>> Component<P> for Weather {
    fn descriptor(&self) -> ComponentDescriptor<P> {
        ComponentDescriptor {
            id: ComponentId("weather"),
            name: "天气",
            enabled: |p| p.as_ref().enabled,
        }
    }
    fn activate(&mut self, cx: &ComponentContext<'_, P>) {
        self.update(cx)
    }
    fn update(&mut self, cx: &ComponentContext<'_, P>) {
        let prefs = cx.preferences.as_ref();
        if prefs.location != self.prefs.location || prefs.demo != self.prefs.demo {
            self.page = Default::default();
            let mut s = self.data.borrow_mut();
            if s.data.simulated != prefs.demo || (!prefs.demo && s.data.location != prefs.location)
            {
                *s = Default::default()
            }
        }
        self.prefs = prefs.clone();
    }
    fn deactivate(&mut self) {
        self.page = Default::default();
        self.data.take();
    }
}
impl<P: AsRef<WeatherSettings>> View<P> for Weather {
    fn compact(&self) -> Option<&dyn Compact> {
        Some(self)
    }
    fn preview(&self, _: Option<&str>) -> Option<&dyn Preview> {
        self.prefs.preview.then_some(self)
    }
    fn panel(&self) -> Option<&dyn Panel> {
        Some(self)
    }
    fn focus(&self, _: Option<&str>) -> Option<&dyn Focus> {
        Some(self)
    }
    fn select(&self, _: Option<&'static str>) {
        self.page.chart.reset();
        if let Some(w) = self.page.route.take() {
            self.page.read(&self.data.borrow(), w)
        } else {
            self.page.tab.set(0);
            self.page.detail.take();
        }
        self.page.slide.take();
        self.page.entry.take();
    }
    fn key(&self, e: isola_core::input::Edit, _: bool) -> bool {
        if e == isola_core::input::Edit::Cancel
            && self.page.tab.get() == 2
            && self.page.detail.borrow().is_some()
        {
            self.page.read(&self.data.borrow(), None);
            return true;
        }
        false
    }
}
impl Compact for Weather {
    fn measure(&self, w: &Window, t: &Theme) -> f32 {
        // 设计约定：普通天气与预警图标等宽，数字按位数预留。
        let pattern = if self
            .data
            .borrow()
            .data
            .temperature
            .is_some_and(|n| n <= -10 || n >= 100)
        {
            "-00°"
        } else {
            "00°"
        };
        26. + isola_ui::controls::readout_width(w, t, pattern, 14.)
    }
    fn refresh(&self, _: &RenderContext<'_>) -> Refresh {
        wake(&self.data.borrow())
    }
    fn render_compact(&self, cx: &RenderContext<'_>) -> AnyElement {
        let s = self.data.borrow();
        let f = &s.data;
        let icon = s.visible(now()).next().map_or_else(
            || symbol(&f.condition, f.night, 17.),
            |w| warning(cx.theme, w),
        );
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(div().w(px(17.)).flex().justify_center().child(icon))
            .text_size(px(14.))
            .child(temp(f))
            .into_any_element()
    }
}
impl Focus for Weather {
    fn focus_width(&self, _: &Window, _: &Theme) -> f32 {
        190.
    }
    fn focus_refresh(&self, _: &RenderContext<'_>) -> Refresh {
        wake(&self.data.borrow())
    }
    fn render_focus(&self, cx: &RenderContext<'_>) -> AnyElement {
        let s = self.data.borrow();
        let f = &s.data;
        div()
            .flex()
            .items_center()
            .gap(px(9.))
            .child(symbol(&f.condition, f.night, 20.))
            .child(temp(f))
            .child(div().truncate().child(f.condition.clone()))
            .children(
                f.days
                    .first()
                    .map(|d| muted(cx.theme, format!("{}° – {}°", d.low, d.high))),
            )
            .into_any_element()
    }
}
impl Preview for Weather {
    fn opens_panel(&self) -> bool {
        true
    }
    fn preferred_size(&self) -> (f32, f32) {
        let s = self.data.borrow();
        let mut alerts = s.visible(now());
        let width = if let Some(w) = alerts.next() {
            (w.title.chars().count() as f32 * 13.
                + if alerts.next().is_some() { 118. } else { 92. })
            .clamp(174., 310.)
        } else {
            224.
        };
        (width, 44.)
    }
    fn render_preview(&self, cx: &RenderContext<'_>) -> AnyElement {
        let s = self.data.borrow();
        let time = now();
        let list: Vec<_> = s.visible(time).collect();
        let row = div()
            .size_full()
            .px(px(12.))
            .flex()
            .gap(px(7.))
            .items_center()
            .justify_center()
            .text_size(px(12.));
        if let Some(&w) = list.first() {
            let page = self.page.clone();
            let selected = w.clone();
            let hide = self.visibility(list.iter().map(|w| (w.origin.clone(), w.rank)).collect());
            row.child(
                div()
                    .id("open-warning")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .items_center()
                    .gap(px(7.))
                    .child(warning(cx.theme, w))
                    .child(div().truncate().child(w.title.clone()))
                    .on_click(move |_, _, _| {
                        page.route.replace(Some(Some(selected.clone())));
                    }),
            )
            .when(list.len() > 1, |r| {
                let p = self.page.clone();
                r.child(
                    button("all-warnings", move || {
                        p.route.replace(Some(None));
                    })
                    .text_color(rgb(cx.theme.secondary))
                    .child(format!("+{}", list.len() - 1)),
                )
            })
            .child(
                div()
                    .id("dismiss-weather")
                    .size(px(23.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(rgba(0xffffff16)))
                    .text_size(px(16.))
                    .child("×")
                    .on_click(move |_, w, cx| {
                        cx.stop_propagation();
                        hide();
                        w.refresh()
                    }),
            )
            .into_any_element()
        } else {
            let f = &s.data;
            row.child(symbol(&f.condition, f.night, 17.))
                .child(div().truncate().child(f.summary(time)))
                .children(
                    f.days
                        .first()
                        .map(|d| muted(cx.theme, format!("{}° / {}°", d.low, d.high))),
                )
                .into_any_element()
        }
    }
}
impl Weather {
    /// 头部只展示有效上下文，刷新入口始终固定。
    fn header(&self, s: &Snapshot, t: &Theme) -> Div {
        let send = self.send.clone();
        let title = if s.data.name.is_empty() {
            "天气".to_string()
        } else {
            s.data.name.clone()
        };
        let status = if s.data.simulated {
            "离线演示".into()
        } else if !s.status.is_empty() {
            s.status.into()
        } else if s.updated > 0 {
            format!(
                "{}{}",
                if s.data.cached(now()) { "缓存 " } else { "" },
                stamp(s.updated).split_whitespace().last().unwrap_or("")
            )
        } else {
            "更新中".into()
        };
        let time = now();
        let active = s.data.alerts.iter().filter(|w| w.expires > time).count();
        let nav = self.page.clone();
        let data = self.data.clone();
        div()
            .w_full()
            .h(px(30.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(div().min_w_0().truncate().child(title))
            .when_some(
                s.data.primary(time).filter(|_| self.page.tab.get() != 2),
                |d, item| {
                    d.child(
                        button("weather-alerts", move || nav.read(&data.borrow(), None))
                            .gap(px(3.))
                            .text_size(px(11.))
                            .text_color(rgb(t.secondary))
                            .child(warning(t, item))
                            .child(active.to_string()),
                    )
                },
            )
            .child(div().flex_1())
            .when(
                self.page.tab.get() == 2
                    && s.hidden.keys().any(|id| {
                        s.data
                            .alerts
                            .iter()
                            .any(|a| a.origin == *id && a.expires > time)
                    }),
                |v| {
                    v.child(
                        button("restore", self.visibility(vec![]))
                            .text_size(px(10.))
                            .text_color(rgb(t.secondary))
                            .child("恢复提示"),
                    )
                },
            )
            .when(!s.data.simulated, |v| v.child(source(&s.data, t)))
            .child(muted(t, status))
            .child(icon_button("weather-refresh", "↻", move || {
                send(Action::Refresh)
            }))
    }
    /// 今日数据以温度为视觉中心，附加信息只显示已有字段。
    fn current(&self, s: &Snapshot, t: &Theme) -> Div {
        let f = &s.data;
        if f.temperature.is_none() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(muted(
                    t,
                    if s.status.is_empty() {
                        "等待天气数据"
                    } else {
                        s.status
                    },
                ));
        }
        let mut details = vec![];
        if let Some(h) = f.humidity {
            details.push(format!("湿度 {h}%"))
        }
        if !f.wind.is_empty() {
            details.push(f.wind.clone())
        }
        if let Some(a) = &f.air {
            details.push(format!("空气 {a}"))
        }
        let time = now();
        let date = jiff::ZonedDateTime::now().date().to_string();
        let today = f.days.iter().find(|day| day.label == date);
        let mut extra = vec![];
        if f.raining(time) {
            if let Some(rate) = f.intensity {
                extra.push(format!("{rate:.1} mm/h"))
            }
            if let Some(mm) = f.amount {
                extra.push(format!("近1小时 {mm:.1} mm"))
            }
        }
        if extra.is_empty()
            && let Some(day) = today
        {
            if let Some(rise) = &day.sunrise {
                extra.push(format!("日出 {rise}"))
            }
            if let Some(set) = &day.sunset {
                extra.push(format!("日落 {set}"))
            }
        }
        let mut text = vec![f.condition.clone()];
        if let Some(day) = today {
            text.push(format!("{}° – {}°", day.low, day.high))
        }
        if let Some(value) = f.feels {
            text.push(format!("体感 {value}°"))
        }
        div()
            .flex()
            .flex_col()
            .h(px(156.))
            .justify_between()
            .child(
                div()
                    .flex()
                    .h(px(53.))
                    .items_center()
                    .gap(px(9.))
                    .child(symbol(&f.condition, f.night, 37.))
                    .child(div().text_size(px(32.)).line_height(px(42.)).child(temp(f)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .line_height(px(17.))
                            .gap(px(2.))
                            .child(div().truncate().text_size(px(11.)).child(text.join("  ")))
                            .when(!extra.is_empty(), |d| d.child(muted(t, extra.join("  ")))),
                    ),
            )
            .child(muted(t, details.join("   ")))
            .child(self.trend(f, t, time))
    }
    /// 列表始终包含已收起但未失效的记录。
    fn listing(&self, s: &Snapshot, list: &[&Warning], cx: &RenderContext<'_>) -> Div {
        let t = cx.theme;
        let head = self.header(s, t);
        let body = div().flex_1().flex().flex_col().child(head);
        if list.is_empty() {
            return body.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(muted(
                        t,
                        if !self.prefs.alerts {
                            "预警已关闭"
                        } else if s.data.expiry[3] <= now() && !s.data.simulated {
                            "暂无有效预警数据"
                        } else {
                            "当前无预警"
                        },
                    )),
            );
        }
        body.child(
            self.page
                .alerts
                .rows("alerts", list.len(), 51., 156., cx.frame.ui_now, |i| {
                    let w = list[i];
                    let page = self.page.clone();
                    let item = w.clone();
                    let data = self.data.clone();
                    div().py(px(1.)).child(
                        button(("alert", i), move || {
                            page.read(&data.borrow(), Some(item.clone()))
                        })
                        .w_full()
                        .h_full()
                        .px(px(10.))
                        .rounded(px(10.))
                        .hover(|v| v.bg(rgba(0xffffff0c)))
                        .gap(px(9.))
                        .child(warning(t, w))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .line_height(px(17.))
                                .child(div().truncate().child(w.title.clone()))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(muted(t, w.sender.clone()).flex_1().min_w_0())
                                        .child(muted(t, short_end(w, now())).flex_none()),
                                ),
                        )
                        .child(muted(t, "›")),
                    )
                }),
        )
    }
    /// 保留当前阅读副本，过期绝不自动将用户切换到另一条公告。
    fn detail(&self, f: &Forecast, w: &Warning, list: &[&Warning], cx: &RenderContext<'_>) -> Div {
        let t = cx.theme;
        let nav = self.page.clone();
        let data = self.data.clone();
        let time = now();
        let index = list.iter().position(|item| item.origin == w.origin);
        let item = index.map_or(w, |i| list[i]);
        let mut head = div()
            .w_full()
            .flex()
            .items_center()
            .h(px(29.))
            .gap(px(5.))
            .child(icon_button("back", "‹", move || {
                nav.read(&data.borrow(), None)
            }))
            .child(warning(t, item))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(rgb(t.secondary))
                    .child(if index.is_some() {
                        short_end(item, time)
                    } else {
                        "已解除或过期".to_owned()
                    }),
            )
            .when(!f.simulated, |v| v.child(source(f, t)));
        if let Some(i) = index
            && list.len() > 1
        {
            head = head.child(muted(t, format!("{}/{}", i + 1, list.len())));
            for (name, label, next) in [
                ("prev", "‹", (i + list.len() - 1) % list.len()),
                ("next", "›", (i + 1) % list.len()),
            ] {
                let nav = self.page.clone();
                let next = list[next].clone();
                let data = self.data.clone();
                head = head.child(
                    icon_button(name, label, move || {
                        nav.read(&data.borrow(), Some(next.clone()))
                    })
                    .size(px(20.)),
                );
            }
        }
        let end = if index.is_none() {
            "已到期或解除".into()
        } else {
            expiry(item, time)
        };
        // 设计约定：长标题、出处和日期与正文一起滚动，短导航始终可达。
        let content = div()
            .w_full()
            .flex()
            .flex_col()
            .flex_none()
            .pr(px(9.))
            .gap(px(4.))
            .line_height(px(16.))
            .text_size(px(11.))
            .text_color(rgb(t.secondary))
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(rgb(t.foreground))
                    .child(item.title.clone()),
            )
            .child(item.sender.clone());
        let timing = if let Some(at) = item.issued {
            format!("{} 发布   {end}", stamp(at))
        } else {
            end
        };
        let content = content.child(div().text_size(px(10.)).child(timing)).child(
            div()
                .pt(px(5.))
                .text_size(px(12.))
                .line_height(px(20.))
                .text_color(rgb(0xdadade))
                .child(item.detail.clone()),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(head)
            .child(
                self.page
                    .body
                    .content("alert-body", 153., cx.frame.ui_now, content),
            )
    }
}
impl Panel for Weather {
    fn panel_size(&self) -> (f32, f32) {
        (320., 244.)
    }
    fn panel_refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        if cx.animate
            && self
                .page
                .slide
                .borrow()
                .as_ref()
                .is_some_and(|v| v.sample(cx.frame.ui_now).1)
        {
            return Refresh::Frame;
        }
        [&self.page.alerts, &self.page.body]
            .iter()
            .fold(wake(&self.data.borrow()), |r, s| {
                r.merge(s.refresh(cx.frame.ui_now))
            })
    }
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let s = self.data.borrow();
        let nav = self.page.clone();
        let tab = nav.tab.get();
        let (position, moving) = nav
            .slide
            .borrow()
            .as_ref()
            .filter(|_| cx.animate)
            .map_or((tab as f32, false), |slide| slide.sample(cx.frame.ui_now));
        let (x, opacity) = nav
            .entry
            .get()
            .filter(|_| moving)
            .map_or((0., 1.), |(at, dir)| {
                isola_ui::motion::page_entry(cx.frame.ui_now.saturating_duration_since(at), dir)
            });
        let t = cx.theme;
        let time = now();
        let list = s
            .data
            .alerts
            .iter()
            .filter(|w| w.expires > time)
            .collect::<Vec<_>>();
        let body = if tab == 2 {
            if let Some(w) = nav.detail.borrow().as_ref() {
                self.detail(&s.data, w, &list, cx)
            } else {
                self.listing(&s, &list, cx)
            }
        } else {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .child(self.header(&s, t))
                .child(if tab == 0 {
                    self.current(&s, t)
                } else {
                    self.forecast(&s.data, cx)
                })
        };
        let unread = list
            .iter()
            .find(|w| nav.seen.borrow().unread(w))
            .map(|w| w.rank);
        let items = ["实况", "预报", "预警"]
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                div()
                    .flex()
                    .gap(px(4.))
                    .items_center()
                    .child(label)
                    .when(i == 2 && unread.is_some(), |v| {
                        v.child(
                            div()
                                .rounded_full()
                                .size(px(4.))
                                .bg(rgb(t.severity(unread.unwrap_or_default()))),
                        )
                    })
                    .into_any_element()
            })
            .collect();
        let data = self.data.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .relative()
                    .left(px(x))
                    .opacity(opacity)
                    .h(px(204.))
                    .pt(px(9.))
                    .px(px(17.))
                    .flex()
                    .flex_col()
                    .text_size(px(13.))
                    .child(body),
            )
            .child(tab_bar("weather-tabs", t, items, tab, position, move |i| {
                nav.chart.leave();
                if i == 2 {
                    nav.read(&data.borrow(), None);
                } else {
                    nav.go(i);
                    nav.detail.take();
                }
            }))
            .into_any_element()
    }
}
/// 列表给出相对时间，详情保留原始日期和时刻。
fn short_end(w: &Warning, time: i64) -> String {
    if !w.known_end {
        return "生效中".into();
    }
    let left = (w.expires - time + 59) / 60;
    if left < 60 {
        format!("{left} 分钟后到期")
    } else if left < 1440 {
        format!("约 {} 小时后到期", (left + 30) / 60)
    } else {
        format!(
            "{} 到期",
            stamp(w.expires).split_whitespace().next().unwrap_or("")
        )
    }
}
/// 归因入口跟随页头，长链接不占用导航上方的阅读空间。
fn source(f: &Forecast, t: &Theme) -> impl IntoElement {
    let credits = f
        .credits
        .iter()
        .flatten()
        .map(String::as_str)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join("\n");
    div()
        .id("weather-credit")
        .text_size(px(10.))
        .text_color(rgb(t.secondary))
        .child("和风天气")
        .tooltip(move |_, cx| cx.new(|_| Credits(format!("和风天气\n{credits}"))).into())
}
/// 来源声明过长时允许查看全文，不挤压正文。
struct Credits(
    /// 服务响应中返回的归因信息。
    String,
);
impl Render for Credits {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(370.))
            .p(px(10.))
            .rounded(px(8.))
            .text_size(px(11.))
            .bg(rgb(0x242426))
            .text_color(rgb(0xeaeaea))
            .child(self.0.clone())
    }
}
