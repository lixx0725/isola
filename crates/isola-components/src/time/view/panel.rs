//! 页面由时间组件装配。窗口负责外层定位、裁剪和收起。
//! 设计约定：页签切换只改变当前页面。正在计时的任务仍由宿主维护，不能依赖页签存活。
use super::{Tab, TimeComponent};
use crate::time::features::clock;
use gpui::{AnyElement, div, prelude::*, px, rgb};
use isola_ui::components::{Compact, Panel, RenderContext};
impl Panel for TimeComponent {
    fn panel_refresh(&self, cx: &RenderContext<'_>) -> isola_core::component::Refresh {
        use isola_core::component::Refresh;
        if cx.animate
            && self
                .transition
                .get()
                .is_some_and(|t| cx.frame.ui_now.saturating_duration_since(t).as_millis() < 180)
        {
            Refresh::Frame
        // 即使常驻读数单独聚焦，倒计时页仍需按自己的秒边界刷新。
        } else if self.selected.get() == Tab::Timer {
            self.timer.refresh(cx)
        } else {
            self.refresh(cx)
        }
    }
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let page = self.selected.get();
        let fade = if cx.animate {
            self.transition.get().map_or(1., |t| {
                let p = (cx.frame.ui_now.saturating_duration_since(t).as_secs_f32() / 0.18).min(1.);
                1. - (1. - p).powi(3)
            })
        } else {
            1.
        };
        let body = match page {
            Tab::Clock => clock::render(self.precision_at(cx).0, self.toggle.clone(), cx),
            Tab::Timer => self.timer.render_panel(cx),
        };
        let tabs = self.pages.len() > 1 && self.pages.contains(&page);
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .child(div().h(px(158.)).opacity(fade).child(body))
            .when(tabs, |d| {
                d.child(isola_ui::controls::tabs(self.pages.iter().enumerate().map(
                    |(index, tab)| {
                        let selected = self.selected.clone();
                        let transition = self.transition.clone();
                        let tab = *tab;
                        let label = match tab {
                            Tab::Clock => "时钟",
                            Tab::Timer => "倒计时",
                        };
                        div()
                            .id(("tab", index))
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .text_size(px(12.))
                            .text_color(rgb(if tab == page {
                                cx.theme.foreground
                            } else {
                                cx.theme.secondary
                            }))
                            .hover(|s| s.text_color(rgb(0xffffff)))
                            .child(label)
                            .when(tab == page, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .w(px(20.))
                                        .h(px(1.5))
                                        .bg(rgb(0xffffff)),
                                )
                            })
                            .on_click(move |_, w, _| {
                                if selected.replace(tab) != tab {
                                    transition.set(Some(std::time::Instant::now()));
                                }
                                w.refresh();
                            })
                    },
                )))
            })
            .into_any_element()
    }
}
