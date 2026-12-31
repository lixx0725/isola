//! 托盘设置窗口。只读注册表描述，后台在文件锁内合并单项变更。
use super::runtime::Signal;
use crate::settings::{self, Edit, Editor, Preferences, Setting};
use gpui::{
    Bounds, FocusHandle, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use isola_ui::{controls::TextField, theme::Theme};
use serde_json::Value;
use std::sync::mpsc::Sender;
/// 导航与业务键分离。隐藏字段不会生成控件。
const GROUPS: [&str; 8] = [
    "通用", "外观", "动效", "提醒", "时间", "日历", "天气", "诊断",
];
/// 同一时间只允许一个文本草稿接收输入。
pub(super) struct SettingsWindow {
    /// 与岛内列表共用隐式滚动条。
    scroll: isola_ui::controls::RowScroll,
    /// 后台已确认的值。
    pub prefs: Preferences,
    /// 逻辑分组。
    tab: usize,
    /// 窗口独立的焦点。
    focus: FocusHandle,
    /// 文字编辑期间保留草稿。
    draft: Option<(&'static Setting, TextField)>,
    /// 提交给现有运行线程。
    tx: Sender<Signal>,
    /// 明确显示写入结果。
    status: &'static str,
    /// 共享字体与颜色。
    theme: Theme,
}
/// 只按规范键分组，不另建设置定义。
fn group(key: &str) -> usize {
    if key.starts_with("calendar.") {
        5
    } else if key.starts_with("weather.") {
        6
    } else if key.starts_with("log.") {
        7
    } else if key.starts_with("appearance.") {
        1
    } else if key.starts_with("motion.") {
        2
    } else if key.starts_with("notification.")
        || key.starts_with("time.alarm.")
        || key.starts_with("time.timer.notification.")
    {
        3
    } else if key.starts_with("time.") {
        4
    } else {
        0
    }
}
/// 列表使用逗号分隔，空值代表空列表。
fn label(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", "),
        _ => v.to_string(),
    }
}
impl SettingsWindow {
    /// 系统标题栏负责移动、缩放与关闭。
    pub fn options(cx: &gpui::App) -> WindowOptions {
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(760.), px(560.)),
                cx,
            ))),
            window_min_size: Some(size(px(620.), px(410.))),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("Isola 设置".into()),
                ..Default::default()
            }),
            ..Default::default()
        }
    }
    /// 关闭窗口时从应用释放，托盘下次打开使用最新配置。
    pub fn new(
        prefs: Preferences,
        tx: Sender<Signal>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        let theme = Theme::new(cx, &prefs.appearance.font.family);
        Self {
            prefs,
            tx,
            focus,
            theme,
            tab: 0,
            scroll: Default::default(),
            status: "更改自动保存",
            draft: None,
        }
    }
    /// 写失败保留草稿，磁盘中的有效值继续驱动界面。
    fn apply(&mut self, f: &'static Setting, value: Option<Value>, cx: &mut Context<Self>) {
        let edit = Edit { id: f.id, value };
        if settings::candidate(
            &self.prefs,
            settings::Source::Settings,
            std::slice::from_ref(&edit),
        )
        .is_err()
        {
            self.status = "值无效，请检查格式或范围";
            cx.notify();
            return;
        }
        let (tx, rx) = async_channel::bounded(1);
        if self.tx.send(Signal::Configure(edit, tx)).is_err() {
            self.status = "运行服务不可用";
            cx.notify();
            return;
        }
        self.status = "保存中…";
        cx.notify();
        cx.spawn(async move |this, cx| {
            let ok = rx.recv().await.unwrap_or(false);
            let _ = this.update(cx, |v, cx| {
                v.status = if ok {
                    "已保存"
                } else {
                    "保存失败，请检查配置文件"
                };
                if ok && v.draft.as_ref().is_some_and(|(s, _)| s.id == f.id) {
                    v.draft = None;
                }
                cx.notify()
            });
        })
        .detach();
    }
    /// 回车或显式点击保存。
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some((f, field)) = &self.draft else {
            return;
        };
        if field.composing() {
            return;
        }
        let s = field.value();
        let value = if f.editor == Editor::List {
            Value::Array(
                s.split([',', '，'])
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(Value::from)
                    .collect(),
            )
        } else {
            Value::String(s)
        };
        self.apply(f, Some(value), cx);
    }
    /// 选择项按注册表中的参数范围展开，震动强度和枚举共用一套操作。
    fn row(&self, f: &'static Setting, cx: &mut Context<Self>) -> gpui::Div {
        let value = f.value(&self.prefs);
        let mut actions = div().flex().items_center().gap(px(5.));
        let choice = |idx: usize, name: String, next: Value, cx: &mut Context<Self>| {
            let on = value == next;
            div()
                .id((f.key, idx))
                .cursor_pointer()
                .rounded(px(8.))
                .px(px(9.))
                .py(px(6.))
                .text_size(px(12.))
                .bg(rgb(if on { 0x47351d } else { 0x29292d }))
                .text_color(rgb(if on { 0xffb449 } else { 0xcacace }))
                .hover(|s| s.opacity(0.8))
                .child(name)
                .on_click(cx.listener(move |v, _, _, cx| v.apply(f, Some(next.clone()), cx)))
        };
        match f.editor {
            Editor::Toggle => {
                let on = value == true;
                actions = actions.child(
                    div()
                        .id((f.key, 0usize))
                        .cursor_pointer()
                        .rounded_full()
                        .p(px(2.))
                        .w(px(34.))
                        .bg(rgb(if on { 0x35bd75 } else { 0x49494f }))
                        .child(
                            div()
                                .size(px(15.))
                                .rounded_full()
                                .bg(rgb(0xffffff))
                                .ml(px(if on { 15. } else { 0. })),
                        )
                        .on_click(
                            cx.listener(move |s, _, _, cx| s.apply(f, Some(Value::Bool(!on)), cx)),
                        ),
                );
            }
            Editor::Choice(options) => {
                let mut idx = 0;
                for o in options {
                    if let Some(n) = o.number {
                        for i in n.min..=n.max {
                            actions = actions.child(choice(
                                idx,
                                i.to_string(),
                                serde_json::json!({(o.name):i}),
                                cx,
                            ));
                            idx += 1;
                        }
                    } else {
                        actions =
                            actions.child(choice(idx, o.label.into(), Value::from(o.name), cx));
                        idx += 1;
                    }
                }
            }
            _ => {
                if let Some((_, field)) = self.draft.as_ref().filter(|(s, _)| s.id == f.id) {
                    actions = actions
                        .child(
                            div()
                                .flex()
                                .w(px(198.))
                                .child(field.render(&self.theme, "输入设置值")),
                        )
                        .child(
                            div()
                                .id("save-field")
                                .text_color(rgb(0xffb449))
                                .cursor_pointer()
                                .child("保存")
                                .on_click(cx.listener(|s, _, _, cx| s.save(cx))),
                        );
                } else {
                    let text = label(&value);
                    actions = actions.child(
                        div()
                            .id((f.key, 0usize))
                            .cursor_pointer()
                            .max_w(px(230.))
                            .truncate()
                            .px(px(10.))
                            .py(px(6.))
                            .rounded(px(8.))
                            .bg(rgb(0x29292d))
                            .child(if text.is_empty() {
                                "编辑".into()
                            } else {
                                text.clone()
                            })
                            .on_click(cx.listener(move |v, _, w, cx| {
                                w.focus(&v.focus, cx);
                                v.draft = Some((f, TextField::editing(&text)));
                                v.status = "回车保存 · Esc 取消";
                                cx.notify()
                            })),
                    );
                }
            }
        }
        let title = if f.key.starts_with("time.timer.notification.") {
            format!("倒计时 · {}", f.title)
        } else {
            f.title.into()
        };
        div()
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .py(px(14.))
            .border_b_1()
            .border_color(rgb(0x2b2b30))
            .child(
                div().flex_1().min_w_0().child(title).child(
                    div()
                        .mt(px(4.))
                        .text_size(px(11.))
                        .text_color(rgb(0x99999f))
                        .child(f.description),
                ),
            )
            .child(actions)
            .child(
                div()
                    .id((gpui::ElementId::from("reset"), f.key))
                    .cursor_pointer()
                    .text_color(rgb(0xabaeb6))
                    .text_size(px(12.))
                    .hover(|s| s.text_color(rgb(0xffffff)))
                    .child("重置")
                    .on_click(cx.listener(move |s, _, _, cx| s.apply(f, None, cx))),
            )
    }
}
impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut nav = div()
            .w(px(135.))
            .flex_none()
            .h_full()
            .bg(rgb(0x18181c))
            .p(px(12.))
            .child(div().p(px(12.)).text_size(px(19.)).child("Isola"));
        for (i, title) in GROUPS.iter().enumerate() {
            nav = nav.child(
                div()
                    .id(("category", i))
                    .mt(px(5.))
                    .rounded(px(9.))
                    .px(px(13.))
                    .py(px(9.))
                    .cursor_pointer()
                    .when(i == self.tab, |s| {
                        s.bg(rgb(0x323237)).text_color(rgb(0xffb449))
                    })
                    .hover(|s| s.bg(rgb(0x29292d)))
                    .child(*title)
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.tab = i;
                        v.scroll.reset();
                        v.draft = None;
                        v.status = "更改自动保存";
                        cx.notify()
                    })),
            );
        }
        let mut list = div().w_full().pr(px(8.));
        for f in settings::registry()
            .iter()
            .filter(|f| f.ui && !f.sensitive && group(f.key) == self.tab)
        {
            list = list.child(self.row(f, cx));
        }
        if self.tab == 7 {
            list = list.child(
                isola_ui::controls::button("open-logs", || {
                    if let Some(home) = std::env::home_dir() {
                        let _ = crate::cli::logs::open(&home.join(".lixx/isola/logs"));
                    }
                })
                .p(px(14.))
                .child("打开日志目录"),
            );
        }
        let now = std::time::Instant::now();
        let height = (f32::from(window.viewport_size().height) - 95.).max(120.);
        let list = self.scroll.content("fields", height, now, list);
        match self.scroll.refresh(now) {
            isola_core::component::Refresh::Frame => window.request_animation_frame(),
            isola_core::component::Refresh::After(delay) => {
                let timer = cx.background_executor().timer(delay);
                cx.spawn(async move |this, cx| {
                    timer.await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
            _ => {}
        }
        div()
            .size_full()
            .flex()
            .track_focus(&self.focus)
            .text_size(px(14.))
            .text_color(rgb(0xf4f4f6))
            .bg(rgb(0x101012))
            .on_key_down(cx.listener(|v, e: &gpui::KeyDownEvent, _, cx| {
                if let Some((_, field)) = &v.draft {
                    match e.keystroke.key.as_str() {
                        "enter" => v.save(cx),
                        "escape" if !field.composing() => {
                            v.draft = None;
                            v.status = "已取消"
                        }
                        _ => {
                            field.key(e, cx);
                        }
                    }
                    cx.notify()
                }
            }))
            .child(nav)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .p(px(22.))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .mb(px(14.))
                            .text_size(px(22.))
                            .child(GROUPS[self.tab])
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(0xb6b6bb))
                                    .child(self.status),
                            ),
                    )
                    .child(list),
            )
    }
}
