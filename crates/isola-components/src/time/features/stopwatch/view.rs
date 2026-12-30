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
    /// 左侧操作展开时，主按钮平滑移到右侧。
    pub buttons: RefCell<isola_ui::Tween>,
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
        self.buttons.borrow_mut().target(
            f32::from(self.visible()),
            200.,
            std::time::Instant::now(),
        );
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
            .w(px(56.))
            .flex_none()
            .when(primary, |s| s.bg(rgb(cx.theme.success)))
            .child(text)
        };
        let row = div().flex().justify_center().items_center();
        let p = if cx.animate {
            self.buttons.borrow().sample(cx.frame.ui_now).0
        } else {
            f32::from(w.active)
        };
        let side = |label, action| {
            div()
                .flex()
                .overflow_hidden()
                .w(px(66. * p))
                .opacity(p)
                .child(button(label, action, false))
        };
        if w.running() {
            row.child(side("计次", Action::Lap))
                .child(button("暂停", Action::Pause, true))
        } else if w.active {
            row.child(side("重置", Action::Reset))
                .child(button("继续", Action::Start, true))
        } else {
            row.child(div().w(px(66. * p)))
                .child(button("开始", Action::Start, true))
        }
    }
}
impl Compact for Stopwatch {
    fn measure(&self, w: &gpui::Window, theme: &Theme) -> f32 {
        // 读数可能在不触发快照更新时跨小时，预留八位数字空间。
        isola_ui::controls::readout_width(w, theme, "00:00:00", 14.) + 9.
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
        154.
    }
    fn render_focus(&self, cx: &RenderContext<'_>) -> AnyElement {
        div()
            .text_color(rgb(cx.theme.success))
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
        if cx.animate
            && (self.buttons.borrow().sample(cx.frame.ui_now).1
                || self.expansion.borrow().sample(cx.frame.ui_now).1)
        {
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
        let digits =
            isola_ui::controls::readout(format_time(elapsed, true), size).h(px(48. - 10. * p));
        let insert = if n > 1 && cx.animate && !self.scroll.browsing() {
            w.confirmation(now).map_or(0., |d| {
                ((d.as_secs_f32() - 0.72) / 0.18).clamp(0., 1.).powi(3)
            })
        } else {
            0.
        };
        let scroll = self.scroll.clone();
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
                .ml(px(1.))
                .mt(px(-23. * insert))
                .opacity(if j == 0 { 1. - insert } else { 1. })
                .rounded(px(6.))
                .bg(gpui::rgba((cx.theme.success << 8) | ((flash * 32.) as u32)))
                .text_size(px(if elapsed.as_secs() >= 3600 { 10. } else { 11. }))
                .text_color(rgb(muted))
                .child(
                    div()
                        .w(px(23.))
                        .text_color(rgb(if badge.is_empty() {
                            cx.theme.foreground
                        } else {
                            color
                        }))
                        .child(format!("{:02}", i + 1)),
                )
                .child(
                    div()
                        .w(px(26.))
                        .text_size(px(9.))
                        .text_color(rgb(color))
                        .child(badge),
                )
                .child(col(format_time(split, true), 115.).text_color(rgb(color)))
                .child(col(format_time(w.laps[i], true), 115.))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .relative()
            .when(n > 3 && self.scroll.browsing(), |d| {
                d.child(
                    isola_ui::controls::button("latest", move || scroll.reset())
                        .absolute()
                        .top(px(12.))
                        .right(px(18.))
                        .text_size(px(11.))
                        .text_color(rgb(cx.theme.success))
                        .child("↑ 最新"),
                )
            })
            .child(digits)
            .child(div().mt(px(11. - 6. * p)).child(self.actions(cx)))
            .child(
                div()
                    .mt(px(9. * p))
                    .w(px(286.))
                    .h(px(69. * p))
                    .overflow_hidden()
                    .opacity(p)
                    .child(list),
            )
            .into_any_element()
    }
}
