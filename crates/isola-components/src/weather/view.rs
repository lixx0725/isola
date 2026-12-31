//! 天气三页共享一份本地只读快照。预览点击只预选详情，真正的窗口切换由岛路由。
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
    /// 用户正在阅读的预警。
    detail: RefCell<Option<Warning>>,
    /// 点击预览的导航意图。
    route: RefCell<Option<Option<Warning>>>,
    /// 列表位置。
    alerts: RowScroll,
    /// 详情位置。
    body: RowScroll,
    /// 日期预报位置。
    days: RowScroll,
}
impl Pages {
    /// 在预警列表与详情间切换时只重置正文滚动位置。
    fn read(&self, item: Option<Warning>) {
        self.tab.set(2);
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
    div()
        .text_color(rgb(t.severity(w.rank)))
        .text_size(px(15.))
        .child("⚠")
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
        if let Some(w) = self.page.route.take() {
            self.page.read(w)
        } else {
            self.page.tab.set(0);
            self.page.detail.take();
        }
    }
    fn key(&self, e: isola_core::input::Edit, _: bool) -> bool {
        if e == isola_core::input::Edit::Cancel
            && self.page.tab.get() == 2
            && self.page.detail.borrow().is_some()
        {
            self.page.read(None);
            return true;
        }
        false
    }
}
impl Compact for Weather {
    fn measure(&self, _: &Window, _: &Theme) -> f32 {
        54.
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
            .child(icon)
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
        div()
            .w_full()
            .h(px(30.))
            .flex()
            .items_center()
            .gap(px(7.))
            .child(div().flex_1().truncate().child(title))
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
        let solar = f.days.first().and_then(|d| {
            Some(format!(
                "日出 {}   日落 {}",
                d.sunrise.as_ref()?,
                d.sunset.as_ref()?
            ))
        });
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(9.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(13.))
                    .child(symbol(&f.condition, f.night, 43.))
                    .child(div().text_size(px(39.)).child(temp(f)))
                    .children(
                        f.days
                            .first()
                            .map(|d| muted(t, format!("{}° / {}°", d.low, d.high))),
                    ),
            )
            .child(div().text_size(px(14.)).child(f.summary(now())))
            .child(muted(t, details.join("   ")))
            .children(solar.map(|text| muted(t, text)))
    }
    /// 小时条与日预报共用滚动区域，避免在狭窄岛上横向溢出。
    fn forecast(&self, f: &Forecast, cx: &RenderContext<'_>) -> Div {
        let t = cx.theme;
        if f.hours.is_empty() && f.days.is_empty() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(muted(t, "暂无预报"));
        }
        let mut content = div().flex().flex_col().pr(px(6.));
        for group in f.hours.chunks(4) {
            content = content.child(div().flex().w_full().h(px(62.)).items_center().children(
                group.iter().map(|h| {
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(3.))
                        .child(muted(t, h.label.clone()))
                        .child(symbol(
                            &h.text,
                            !matches!(
                                h.label.get(..2).and_then(|s| s.parse::<u8>().ok()),
                                Some(6..=17)
                            ),
                            16.,
                        ))
                        .child(format!("{}°", h.temp))
                }),
            ));
        }
        for day in &f.days {
            content = content.child(
                div()
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(muted(
                        t,
                        day.label.get(5..).unwrap_or(&day.label).to_owned(),
                    ))
                    .child(symbol(&day.text, false, 18.))
                    .child(div().flex_1().truncate().child(day.text.clone()))
                    .child(muted(t, format!("{}°", day.low)))
                    .child(format!("{}°", day.high)),
            );
        }
        self.page
            .days
            .content("forecast", 169., cx.frame.ui_now, content)
    }
    /// 列表始终包含已收起但未失效的记录。
    fn listing(&self, s: &Snapshot, list: &[&Warning], cx: &RenderContext<'_>) -> Div {
        let t = cx.theme;
        let restore = self.visibility(vec![]);
        let mut head = self.header(s, t);
        if !s.hidden.is_empty() {
            head = head.child(
                button("restore", restore)
                    .text_size(px(10.))
                    .text_color(rgb(t.secondary))
                    .child("恢复提示"),
            )
        }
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
                .rows("alerts", list.len(), 53., 169., cx.frame.ui_now, |i| {
                    let w = list[i];
                    let page = self.page.clone();
                    let item = w.clone();
                    div().pr(px(6.)).child(
                        button(("alert", i), move || page.read(Some(item.clone())))
                            .w_full()
                            .h_full()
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
                                    .gap(px(3.))
                                    .child(div().truncate().child(w.title.clone()))
                                    .child(muted(t, format!("{}  {}", w.sender, expiry(w, now())))),
                            )
                            .child(muted(t, "›")),
                    )
                }),
        )
    }
    /// 保留当前阅读副本，过期绝不自动将用户切换到另一条公告。
    fn detail(&self, w: &Warning, list: &[&Warning], cx: &RenderContext<'_>) -> Div {
        let t = cx.theme;
        let nav = self.page.clone();
        let time = now();
        let index = list.iter().position(|item| item.origin == w.origin);
        let item = index.map_or(w, |i| list[i]);
        let mut head = div()
            .w_full()
            .flex()
            .items_center()
            .h(px(29.))
            .gap(px(5.))
            .child(icon_button("back", "‹", move || nav.read(None)))
            .child(div().flex_1().truncate().child(item.title.clone()))
            .child(warning(t, item));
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
                head = head.child(
                    icon_button(name, label, move || nav.read(Some(next.clone()))).size(px(20.)),
                );
            }
        }
        let end = if index.is_none() {
            "已到期或解除".into()
        } else {
            expiry(item, time)
        };
        let source = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(muted(t, item.sender.clone()))
            .child(muted(
                t,
                format!(
                    "{}　{}",
                    item.issued
                        .map(|x| format!("{} 发布", stamp(x)))
                        .unwrap_or_default(),
                    end
                ),
            ));
        let content = div()
            .w_full()
            .pr(px(9.))
            .text_size(px(12.))
            .line_height(px(19.))
            .text_color(rgb(0xd1d1d6))
            .child(item.detail.clone());
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(head)
            .child(source)
            .child(
                self.page
                    .body
                    .content("alert-body", 122., cx.frame.ui_now, content),
            )
    }
}
impl Panel for Weather {
    fn panel_size(&self) -> (f32, f32) {
        (334., 266.)
    }
    fn panel_refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        [&self.page.alerts, &self.page.days, &self.page.body]
            .iter()
            .fold(wake(&self.data.borrow()), |r, s| {
                r.merge(s.refresh(cx.frame.ui_now))
            })
    }
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let s = self.data.borrow();
        let nav = self.page.clone();
        let tab = nav.tab.get();
        let t = cx.theme;
        let list = s
            .data
            .alerts
            .iter()
            .filter(|w| w.expires > now())
            .collect::<Vec<_>>();
        let body = if tab == 2 {
            if let Some(w) = nav.detail.borrow().as_ref() {
                self.detail(w, &list, cx)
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
        let items = ["实况", "预报", "预警"]
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                div()
                    .flex()
                    .gap(px(4.))
                    .items_center()
                    .child(label)
                    .when(i == 2 && !list.is_empty(), |v| {
                        v.child(
                            div()
                                .rounded_full()
                                .size(px(4.))
                                .bg(rgb(t.severity(list[0].rank))),
                        )
                    })
                    .into_any_element()
            })
            .collect();
        let credits = s
            .data
            .credits
            .iter()
            .flatten()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join("  ·  ");
        let credits = if credits.is_empty() {
            "和风天气".into()
        } else {
            credits
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(226.))
                    .pt(px(9.))
                    .px(px(17.))
                    .flex()
                    .flex_col()
                    .text_size(px(13.))
                    .child(body)
                    .when(!s.data.simulated, |v| {
                        v.child(
                            div()
                                .text_size(px(9.))
                                .text_color(rgb(0x898990))
                                .truncate()
                                .id("weather-credit")
                                .child(credits.clone())
                                .tooltip(move |_, cx| cx.new(|_| Credits(credits.clone())).into()),
                        )
                    }),
            )
            .child(tab_bar(
                "weather-tabs",
                t,
                items,
                tab,
                tab as f32,
                move |i| {
                    nav.tab.set(i);
                    nav.detail.take();
                },
            ))
            .into_any_element()
    }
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
