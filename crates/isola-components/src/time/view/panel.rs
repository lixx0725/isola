//! 时间详情。数字、日期、刻度严格来自同一次采样，不为面板另设定时器。
use super::TimeComponent;
use gpui::{AnyElement, div, prelude::*, px, rgb};
use isola_ui::components::{Panel, RenderContext};
use isola_ui::{controls::Switch, theme::TextStyleExt};

impl Panel for TimeComponent {
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let now = cx.now();
        let precise = self.readout.milliseconds;
        let toggle = self.toggle.clone();
        let switch = Switch::new("milliseconds", "显示毫秒", precise).render(move || toggle());
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .caption(cx.theme)
            .child(now.strftime("%m月%d日  %a").to_string())
            .child(switch);
        let ticks = div()
            .w(px(244.))
            .h(px(16.))
            .flex()
            .items_center()
            .justify_between()
            .children((0..60).map(|n| {
                let current = i32::from(now.second());
                div()
                    .w(px(1.))
                    .h(px(if n == current {
                        14.
                    } else if n % 5 == 0 {
                        10.
                    } else {
                        5.
                    }))
                    .bg(rgb(if n <= current {
                        cx.theme.accent
                    } else {
                        0x46464b
                    }))
            }));
        div()
            .w(px(320.))
            .h(px(202.))
            .rounded(px(22.))
            .bg(rgb(cx.theme.surface))
            .px(px(19.))
            .pt(px(17.))
            .child(header)
            .child(
                div()
                    .mt(px(22.))
                    .flex()
                    .justify_center()
                    .headline(if precise { 34. } else { 46. })
                    .child(self.readout.readout(now.time())),
            )
            .child(div().mt(px(20.)).flex().justify_center().child(ticks))
            .into_any_element()
    }
}
