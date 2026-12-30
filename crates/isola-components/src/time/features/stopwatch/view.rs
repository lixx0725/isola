//! 秒表的读数和计次是局部反馈，不申请整岛外圈，也不生成消息。
use super::{Action, Watch};
use gpui::{AnyElement, div, prelude::*, px, rgb, uniform_list};
use isola_core::component::Refresh;
use isola_ui::{
    controls::{Pill, pill},
    theme::Theme,
    view::{Compact, Focus, Panel, Preview, RenderContext},
};
use std::{cell::RefCell, rc::Rc, time::Duration};
/// 共享操作快照，列表只为可见记录构造元素。
pub struct Stopwatch {
    /// 后台仅在用户操作后替换数据。
    pub state: Rc<RefCell<Watch>>,
    /// 将动作交给运行时。
    pub send: Rc<dyn Fn(Action)>,
}
/// 小时随时长出现，分秒保留两位。
fn format_time(d: Duration, precise: bool) -> String {
    let n = d.as_secs();
    let mut s = format!("{:02}:{:02}", n / 60 % 60, n % 60);
    if n >= 3600 {
        s = format!("{:02}:{s}", n / 3600);
    }
    if precise {
        s = format!("{s}.{:02}", d.subsec_millis() / 10);
    }
    s
}
impl Stopwatch {
    /// 组件停用或重置后移除附属项。
    pub fn visible(&self) -> bool {
        self.state.borrow().active
    }
    /// 仅大读数跟随帧，减少动效时以十分之一秒刷新。
    pub fn detail_refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        if !self.state.borrow().running() {
            Refresh::Idle
        } else if cx.animate {
            Refresh::Frame
        } else {
            Refresh::After(Duration::from_millis(100))
        }
    }
    /// 同一操作组可用于预览和面板。
    fn actions(&self, cx: &RenderContext<'_>) -> gpui::Div {
        let w = self.state.borrow();
        let button = |text: &'static str, action, primary| {
            let send = self.send.clone();
            pill(
                text,
                cx.theme,
                Pill {
                    primary,
                    ..Default::default()
                },
                move || send(action),
            )
            .w(px(68.))
            .child(
                if matches!(action, Action::Lap) && w.confirmation(cx.frame.ui_now).is_some() {
                    format!("#{}", w.laps.len())
                } else {
                    text.to_owned()
                },
            )
        };
        let row = div().flex().justify_center().gap(px(10.));
        if w.running() {
            row.child(button("计次", Action::Lap, false))
                .child(button("暂停", Action::Pause, true))
        } else if w.active {
            row.child(button("重置", Action::Reset, false))
                .child(button("继续", Action::Start, true))
        } else {
            row.child(button("开始", Action::Start, true))
        }
    }
}
impl Compact for Stopwatch {
    fn measure(&self, _: &gpui::Window, _: &Theme) -> f32 {
        76.
    }
    fn render_compact(&self, cx: &RenderContext<'_>) -> AnyElement {
        let w = self.state.borrow();
        div()
            .text_color(rgb(cx.theme.success))
            .text_size(px(14.))
            .opacity(if w.running() { 1. } else { 0.6 })
            .child(format_time(w.elapsed(cx.frame.ui_now), false))
            .into_any_element()
    }
    fn refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        let w = self.state.borrow();
        if w.running() {
            Refresh::After(Duration::from_nanos(
                1_000_000_000 - u64::from(w.elapsed(cx.frame.ui_now).subsec_nanos()),
            ))
            .merge(
                w.confirmation(cx.frame.ui_now)
                    .map_or(Refresh::Idle, Refresh::After),
            )
        } else {
            Refresh::Idle
        }
    }
}
impl Focus for Stopwatch {
    fn focus_width(&self, _: &gpui::Window, _: &Theme) -> f32 {
        150.
    }
    fn render_focus(&self, cx: &RenderContext<'_>) -> AnyElement {
        div()
            .text_size(px(20.))
            .child(format_time(
                self.state.borrow().elapsed(cx.frame.ui_now),
                true,
            ))
            .into_any_element()
    }
    fn focus_refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        self.detail_refresh(cx)
    }
}
impl Preview for Stopwatch {
    fn render_preview(&self, cx: &RenderContext<'_>) -> AnyElement {
        isola_ui::templates::centered(self.actions(cx)).into_any_element()
    }
}
impl Panel for Stopwatch {
    fn panel_refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        self.detail_refresh(cx)
    }
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let elapsed = self.state.borrow().elapsed(cx.frame.ui_now);
        let count = self.state.borrow().laps.len();
        let state = self.state.clone();
        let muted = cx.theme.secondary;
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(7.))
            .child(
                div()
                    .text_size(px(if count > 0 { 26. } else { 36. }))
                    .line_height(px(42.))
                    .child(format_time(elapsed, true)),
            )
            .child(self.actions(cx))
            .when(count > 0, |d| {
                d.child(
                    uniform_list("laps", count, move |range, _, _| {
                        let w = state.borrow();
                        range
                            .map(|j| count - 1 - j)
                            .filter_map(|i| {
                                let split = w.split(i)?;
                                Some(
                                    div()
                                        .flex()
                                        .h(px(21.))
                                        .text_size(px(11.))
                                        .justify_between()
                                        .child(format!("#{:02}", i + 1))
                                        .child(
                                            div()
                                                .text_color(rgb(muted))
                                                .child(format!("+{}", format_time(split, true))),
                                        )
                                        .child(format_time(w.laps[i], true)),
                                )
                            })
                            .collect()
                    })
                    .w(px(266.))
                    .h(px(63.)),
                )
            })
            .into_any_element()
    }
}
