//! 页面内部自定布局，时间组件只固定导航。切页不改变计时任务。
use super::{Tab, TimeComponent};
use crate::time::features::clock;
use gpui::{AnyElement, div, prelude::*};
use isola_core::component::Refresh;
use isola_ui::{
    Tween,
    controls::tab_bar,
    templates::PanelTemplate,
    view::{Compact, Panel, RenderContext},
};

impl TimeComponent {
    /// 直接打开、重排或禁用页面时不能沿用旧索引。
    pub(super) fn reset_indicator(&self) {
        let i = self
            .pages
            .iter()
            .position(|v| *v == self.selected.get())
            .unwrap_or_default();
        self.transition.replace(Tween::new(i as f32));
    }
}
impl Panel for TimeComponent {
    fn panel_refresh(&self, cx: &RenderContext<'_>) -> Refresh {
        if cx.animate && self.transition.borrow().sample(cx.frame.ui_now).1 {
            Refresh::Frame
        } else if self.selected.get() == Tab::Stopwatch {
            self.watch.detail_refresh(cx)
        } else if self.selected.get() == Tab::Alarm {
            Refresh::Idle
        } else if self.selected.get() == Tab::Timer {
            self.timer.refresh(cx)
        } else {
            self.refresh(cx)
        }
    }
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let page = self.selected.get();
        let body = match page {
            Tab::Clock => clock::render(self.precision_at(cx).0, self.toggle.clone(), cx),
            Tab::Timer => self.timer.render_panel(cx),
            Tab::Alarm => self.alarms.render_panel(cx),
            Tab::Stopwatch => self.watch.render_panel(cx),
        };

        if self.pages.len() > 1
            && let Some(i) = self.pages.iter().position(|t| *t == page)
        {
            let pages = self.pages.clone();
            let selected = self.selected.clone();
            let indicator = self.transition.clone();
            let animate = cx.animate;
            let (position, moving) = indicator.borrow().sample(cx.frame.ui_now);
            let labels = pages
                .iter()
                .map(|tab| {
                    div()
                        .child(match tab {
                            Tab::Clock => "时钟",
                            Tab::Alarm => "闹钟",
                            Tab::Stopwatch => "秒表",
                            Tab::Timer => "倒计时",
                        })
                        .into_any_element()
                })
                .collect();
            let bar = tab_bar(
                "time-tab",
                cx.theme,
                labels,
                i,
                if animate { position } else { i as f32 },
                move |index| {
                    if selected.replace(pages[index]) != pages[index] {
                        indicator.borrow_mut().target(
                            index as f32,
                            if animate {
                                isola_ui::motion::TAB_MS
                            } else {
                                0.
                            },
                            std::time::Instant::now(),
                        );
                    }
                },
            );
            // 保留导航本身，只有新内容轻微淡入。
            let opacity = if animate && moving {
                1. - 0.25 * (position - i as f32).abs().min(1.)
            } else {
                1.
            };
            return PanelTemplate::new(div().size_full().opacity(opacity).child(body))
                .footer(bar)
                .render()
                .into_any_element();
        }
        PanelTemplate::new(body).render().into_any_element()
    }
}
