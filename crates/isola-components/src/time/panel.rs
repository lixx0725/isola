//! 时间详情。数字、日期、刻度严格来自同一次采样，不为面板另设定时器。
use super::TimeComponent;
use gpui::{AnyElement, div, prelude::*, px, rgb};
use isola_ui::components::{Panel, RenderContext};

impl Panel for TimeComponent {
    fn render_panel(&self, cx: &RenderContext<'_>) -> AnyElement {
        let now = &cx.frame.business.now;
        let precise = self.readout.milliseconds;
        let toggle = self.toggle.clone();
        let switch = div()
            .id("milliseconds")
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(9.))
            .child("显示毫秒")
            .child(
                div()
                    .w(px(30.))
                    .h(px(17.))
                    .rounded_full()
                    .relative()
                    .bg(rgb(if precise { 0x36bf66 } else { 0x414145 }))
                    .child(
                        div()
                            .absolute()
                            .top(px(2.))
                            .left(px(if precise { 15. } else { 2. }))
                            .size(px(13.))
                            .rounded_full()
                            .bg(rgb(0xffffff)),
                    ),
            )
            .on_click(move |_, _, _| toggle());
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(12.))
            .text_color(rgb(0xaaaab0))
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
                    .bg(rgb(if n <= current { 0xffb141 } else { 0x46464b }))
            }));
        div()
            .w(px(320.))
            .h(px(202.))
            .rounded(px(22.))
            .bg(rgb(0x101012))
            .font_family(cx.theme.font.clone())
            .px(px(19.))
            .pt(px(17.))
            .child(header)
            .child(
                div()
                    .mt(px(22.))
                    .flex()
                    .justify_center()
                    .text_color(rgb(0xf8f8fa))
                    .text_size(px(if precise { 34. } else { 46. }))
                    .line_height(px(56.))
                    .child(self.readout.readout(now.time())),
            )
            .child(div().mt(px(20.)).flex().justify_center().child(ticks))
            .into_any_element()
    }
}
