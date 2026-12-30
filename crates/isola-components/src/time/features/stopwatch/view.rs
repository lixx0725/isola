//! 秒表的读数和计次是局部反馈，不申请整岛外圈，也不生成消息。
use super::{Action, Watch};
use gpui::{AnyElement, div, prelude::*, px, rgb};
use isola_core::component::Refresh;
use isola_ui::{
    controls::{Pill, pill},
    theme::Theme,
    view::{Compact, Focus, Panel, Preview, RenderContext},
};
use std::{cell::RefCell, rc::Rc, time::Duration};
/// 共享操作快照，列表只为可见记录构造元素。
pub struct Stopwatch {
    /// 首次计次和清空反向使用相同过渡。
    pub expansion: RefCell<isola_ui::Tween>,
    /// 只在快照变更时比较计次，不在渲染期间改业务状态。
    pub previous: std::cell::Cell<usize>,
    /// 历史滚动与实时读数分离。
    pub scroll: isola_ui::controls::RowScroll,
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
    /// 新行放在最前，滚动中的历史记录不随新行跳动。
    pub fn reconcile(&self) {
        let n = self.state.borrow().laps.len();
        let before = self.previous.replace(n);
        if n == 0 {
            self.scroll.reset()
        } else if n > before {
            self.scroll.inserted((n - before) as f32 * 23.);
        }
        self.expansion
            .borrow_mut()
            .target(f32::from(n != 0), 260., std::time::Instant::now());
    }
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
                    disabled: matches!(action, Action::Lap) && !w.running(),
                    primary,
                    ..Default::default()
                },
                move || send(action),
            )
            .w(px(68.))
            .child(text)
        };
        let row = div().flex().justify_center().gap(px(10.));
        if w.running() {
            row.child(button("计次", Action::Lap, false))
                .child(button("暂停", Action::Pause, true))
        } else if w.active {
            row.child(button("重置", Action::Reset, false))
                .child(button("继续", Action::Start, true))
        } else {
            row.child(button("计次", Action::Lap, false))
                .child(button("开始", Action::Start, true))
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
        if cx.animate && self.expansion.borrow().sample(cx.frame.ui_now).1 {
            Refresh::Frame
        } else {
            self.detail_refresh(cx)
                .merge(self.scroll.refresh(cx.frame.ui_now))
        }
    }
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let w = self.state.borrow();
        let now = cx.frame.ui_now;
        let elapsed = w.elapsed(now);
        let n = w.laps.len();
        let p = if cx.animate {
            self.expansion.borrow().sample(now).0
        } else {
            f32::from(n > 0)
        };
        let size = if elapsed.as_secs() >= 3600 {
            30. - 5. * p
        } else {
            38. - 10. * p
        };
        let muted = cx.theme.secondary;
        let digits = div()
            .flex()
            .items_baseline()
            .justify_center()
            .h(px(48. - 10. * p))
            .child(
                div()
                    .text_size(px(size))
                    .line_height(px(size + 5.))
                    .child(format_time(elapsed, false)),
            )
            .child(
                div()
                    .text_color(rgb(muted))
                    .text_size(px(size * 0.66))
                    .child(format!(".{:02}", elapsed.subsec_millis() / 10)),
            );
        let list = self.scroll.rows("laps", n, 23., 69., now, |j| {
            let i = n - 1 - j;
            let split = w.split(i).unwrap_or_default();
            let value = split.as_millis() / 10;
            let (badge, color) = match w.extremes {
                Some((lo, hi)) if lo != hi && value == lo => ("最快", cx.theme.success),
                Some((lo, hi)) if lo != hi && value == hi => ("最慢", 0xff8585),
                _ => ("", cx.theme.foreground),
            };
            let flash = if j == 0 && cx.animate {
                w.confirmation(now).map_or(0., |d| d.as_secs_f32() / 0.9)
            } else {
                0.
            };
            let col = |s: String, width: f32| div().w(px(width)).flex_none().text_right().child(s);
            div()
                .flex()
                .items_center()
                .px(px(5.))
                .rounded(px(6.))
                .bg(gpui::rgba((cx.theme.success << 8) | ((flash * 32.) as u32)))
                .text_size(px(if elapsed.as_secs() >= 3600 { 10. } else { 11. }))
                .text_color(rgb(muted))
                .child(div().w(px(31.)).child(format!("{:02}", i + 1)))
                .child(
                    div()
                        .w(px(26.))
                        .text_size(px(9.))
                        .text_color(rgb(color))
                        .child(badge),
                )
                .child(col(format_time(split, true), 93.).text_color(rgb(color)))
                .child(col(format_time(w.laps[i], true), 101.))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(digits)
            .child(div().mt(px(11. - 6. * p)).child(self.actions(cx)))
            .child(
                div()
                    .mt(px(9. * p))
                    .w(px(268.))
                    .h(px(69. * p))
                    .overflow_hidden()
                    .opacity(p)
                    .child(list),
            )
            .into_any_element()
    }
}
