//! 秒表页。滚轮按行查看已完成的分段，只创建三条可见记录。
use crate::*;
use components::button;
use gpui::{Div, ScrollEvent};
use isola_core::stopwatch::{Speed, display};
/// 列表与页脚之间保留空隙，避免半行裁切。
const ROWS: usize = 3;
/// 秒表主操作色。
const GREEN: u32 = 0x70dfad;

impl Island {
    /// 详情与悬停条复用同一组动作，重置只在暂停后出现。
    pub(crate) fn watch_actions(&self, cx: &mut Context<Self>) -> Div {
        let running = self.watch.running();
        let active = self.watch.active();
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .when(active, |d| {
                d.child(
                    button("split", if running { "计次" } else { "重置" }, false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if running != this.watch.running() {
                                return;
                            }
                            if running {
                                this.watch.lap(Instant::now());
                            } else {
                                this.watch.reset();tracing::info!(target: "time.watch", "Stopwatch reset");
                                this.interaction.release(Watch);
                                this.clear_hover(Watch);
                                if this.quick_page == Watch {
                                    this.hide_preview();
                                }
                            }
                            this.lap_offset = 0;
                            cx.notify();
                        }),
                    ),
                )
            })
            .child(
                button(
                    "watch-play",
                    if running {
                        "暂停"
                    } else if active {
                        "继续"
                    } else {
                        "开始"
                    },
                    true,
                )
                .bg(rgb(GREEN))
                .hover(|s| s.bg(rgb(0x8deac0)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if running != this.watch.running() || active != this.watch.active() {
                        return;
                    }
                    this.watch.toggle(Instant::now());tracing::info!(target: "time.watch", running = this.watch.running(), "Stopwatch state changed");
                    this.wake = None;
                    cx.notify();
                })),
            )
    }
    /// 左列为序号和最快/最慢，中列为单段，右列为累计时间。
    fn laps(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let laps = self.watch.laps();
        let limit = laps.len().saturating_sub(ROWS);
        div()
            .id("laps")
            .relative()
            .h(px(66.))
            .w_full()
            .on_scroll(cx.listener(move |this, e: &ScrollEvent, _, cx| {
                let delta = f32::from(e.delta.pixel_delta(px(22.)).y);
                if delta != 0. {
                    this.lap_offset = this
                        .lap_offset
                        .saturating_add_signed(if delta < 0. { 1 } else { -1 })
                        .min(limit);
                    cx.notify();
                }
            }))
            .children(
                laps.iter()
                    .enumerate()
                    .rev()
                    .skip(self.lap_offset)
                    .take(ROWS)
                    .map(|(i, lap)| {
                        let (label, color) = match self.watch.rank(*lap) {
                            Some(Speed::Fastest) => ("最快", GREEN),
                            Some(Speed::Slowest) => ("最慢", 0xff9089),
                            None => ("", 0xe5e5ea),
                        };
                        div()
                            .flex()
                            .h(px(22.))
                            .items_center()
                            .pr(px(8.))
                            .text_size(crate::theme::text(11.))
                            .text_color(rgb(color))
                            .child(div().w(px(64.)).child(format!("{:02} {}", i + 1, label)))
                            .child(div().w(px(100.)).text_right().child(display(lap.duration)))
                            .child(
                                div()
                                    .flex_1()
                                    .text_right()
                                    .text_color(rgb(0xa2a2aa))
                                    .child(display(lap.total)),
                            )
                    }),
            )
            .when(limit > 0, |d| {
                d.child(
                    div()
                        .absolute()
                        .right_0()
                        .top(px(46. * self.lap_offset as f32 / limit as f32))
                        .w(px(2.))
                        .h(px(20.))
                        .rounded_full()
                        .bg(rgba(0xffffff44)),
                )
            })
    }
    /// 计次前居中显示大读数，有记录后让出三行空间。
    pub(crate) fn watch_face(&self, now: Instant, cx: &mut Context<Self>) -> Div {
        let text = display(self.watch.elapsed(now));
        let progress = self.splits.sample(now);
        let has_laps = progress > 0.;
        let size = 36. - 10. * progress;
        let size = f32::min(size, 450. / text.len() as f32);
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .w(px(PANEL_WIDTH))
            .h(px(PANEL - 39.))
            .px(px(17.))
            .pt(px(16. * (1. - progress)))
            .gap(px(0.))
            .child(
                div()
                    .text_size(crate::theme::text(size))
                    .line_height(px(size + 7.))
                    .child(text),
            )
            .child(div().h(px(17. - 11. * progress)))
            .child(self.watch_actions(cx))
            .when(has_laps, |d| {
                d.child(
                    div()
                        .w_full()
                        .h(px(72. * progress))
                        .overflow_hidden()
                        .pt(px(6. * progress))
                        .opacity(progress)
                        .child(self.laps(cx)),
                )
            })
    }
}
