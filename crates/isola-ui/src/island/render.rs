//! 每帧只采样一次。弹出层固定，整岛反馈作用于胶囊和其中所有文字。
//! 性能约定：只合并实际可见形态的刷新需求。render 禁止提交业务动作，任务到期由宿主结算。
use super::{Appearance, Island, PAD, Popup, WIDTH, surface};
use crate::{layout::GAP, motion, theme::TextStyleExt, view::RenderContext};
use gpui::{Window, div, prelude::*, px, rgb, rgba};
use isola_core::component::Refresh;
impl<P: Appearance> Render for Island<P> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div()
            .body_style(&self.theme)
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, e, w, cx| s.key(e, w, cx)));
        if !self.presented || self.row.slots.is_empty() {
            self.ring = Default::default();
            self.wake = None;
            self.popup = None;
            self.clip_surface(window);
            return root;
        }
        let frame = self.services.frame();
        let now = frame.ui_now;
        let context = RenderContext {
            animate: self.animate,
            theme: &self.theme,
            frame: &frame,
        };
        let target = self
            .opened
            .map(Popup::Panel)
            .or_else(|| self.preview.map(Popup::Preview));
        if let Some(active) = target {
            self.popup = Some(active);
        }
        if self.popup.is_some_and(|popup| match popup {
            Popup::Preview(id) => !self.visible(id),
            Popup::Panel(session) => !self.owner(session.origin).is_some_and(|v| v.keep_panel()),
        }) {
            self.popup = None;
        }
        let duration = if !self.animate {
            0.
        } else if target.is_none() {
            motion::EXIT_MS
        } else {
            motion::ENTER_MS
        };
        self.fade
            .target(if target.is_some() { 1. } else { 0. }, duration, now);
        let (alpha, fading) = self.fade.sample(now);
        if alpha == 0. && target.is_none() {
            self.popup = None
        }
        self.extent.target(
            self.row.width,
            if self.animate { motion::RESIZE_MS } else { 0. },
            now,
        );
        let (width, resizing) = self.extent.sample(now);
        self.clip_width = if resizing {
            self.clip_width.max(self.row.width)
        } else {
            self.row.width
        };
        let (offset, shaking) = self
            .shake
            .as_mut()
            .filter(|_| self.animate)
            .map_or((0., false), |(start, n, ms)| {
                motion::shake(*start.get_or_insert(now), now, *n, *ms)
            });
        if !shaking {
            self.shake = None
        }
        let mut next = if fading || resizing || shaking {
            Refresh::Frame
        } else {
            Refresh::Idle
        };
        let mut shell = div()
            .absolute()
            .top(px(PAD))
            .left(px((WIDTH - width) / 2. + offset))
            .w(px(width))
            .h(px(self.height))
            .flex()
            .gap(px(GAP))
            .items_center()
            .justify_center()
            .child(surface::capsule());
        let mut winner = None;
        for ((id, view, compact), slot) in self
            .items()
            .filter(|(id, ..)| self.in_row(*id))
            .zip(&self.row.slots)
        {
            if self.prefs.progress_enabled() {
                self.ring
                    .consider(&mut winner, id, view.outline(id.source, &context));
            }
            let content = if self.solo.active() == Some(id)
                && let Some(f) = view.focus(id.source)
            {
                next = next.merge(f.focus_refresh(&context));
                f.render_focus(&context)
            } else {
                next = next.merge(compact.refresh(&context));
                compact.render_compact(&context)
            };
            let mut item = div()
                .id((gpui::ElementId::from(id.owner.0), id.source.unwrap_or("")))
                .w(px(*slot))
                .h(px(self.height - 10.))
                .rounded_full()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .active(|s| s.bg(rgba(0xffffff20)))
                .when(self.solo.active().is_none(), |s| {
                    s.hover(|s| s.bg(rgba(0xffffff10)))
                })
                .child(
                    div()
                        .size_full()
                        .flex()
                        .justify_center()
                        .items_center()
                        .opacity(if resizing && width < self.row.width {
                            ((width - *slot) / 36.).clamp(0., 1.)
                        } else {
                            1.
                        })
                        .child(content),
                )
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |s, e: &gpui::MouseDownEvent, w, cx| {
                        s.press(id, e.click_count.is_multiple_of(2), w, cx)
                    }),
                );
            if view.preview(id.source).is_some() {
                item = item
                    .on_hover(cx.listener(move |s, inside: &bool, _, cx| s.hover(id, *inside, cx)));
            }
            shell = shell.child(item);
        }
        let (sample, changing) = self.ring.update(
            winner,
            now,
            self.animate && self.prefs.progress_enabled() && self.solo.active().is_none(),
        );
        if changing {
            next = next.merge(Refresh::Frame);
        }
        if let Some((sample, opacity)) = sample {
            let alpha = if sample.paused { 112. } else { 255. };
            shell = shell.child(super::outline::outline(
                sample.remaining,
                (sample.color << 8) | ((alpha * opacity) as u32),
                1.6,
            ));
            next = next.merge(crate::motion::progress_refresh(
                sample.running && !sample.paused,
                self.animate,
                sample.remaining,
            ));
        }
        // 设计约定：分离层每帧只绘制一次，独立于触发项的排列与退场。
        if let Some(popup) = self.popup {
            let (id, summary) = match popup {
                Popup::Preview(id) => (id, true),
                Popup::Panel(session) => (session.origin, false),
            };
            if let Some(view) = self.owner(id) {
                let content = if summary {
                    view.preview(id.source).map(|p| p.render_preview(&context))
                } else {
                    view.panel().map(|p| {
                        next = next.merge(p.panel_refresh(&context));
                        p.render_panel(&context)
                    })
                };
                if let Some(content) = content {
                    let [x, y, width, height, diameter] = self.popup_bounds(popup);
                    let mut layer = div()
                        .id("popup")
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .w(px(width))
                        .h(px(height))
                        .rounded(px(diameter / 2.))
                        .shadow(vec![
                            gpui::BoxShadow::new(px(0.), px(1.), rgba(0x00000030).into())
                                .blur_radius(px(1.5)),
                        ])
                        .bg(rgb(self.theme.surface))
                        .overflow_hidden()
                        .opacity(alpha)
                        .child(content);
                    if summary && target.is_some() {
                        if view.preview(id.source).is_some_and(|p| p.opens_panel()) {
                            layer = layer.cursor_pointer().on_click(cx.listener(
                                move |s, _, window, cx| {
                                    if s.preview != Some(id) {
                                        return;
                                    }
                                    s.hover = None;
                                    s.preview = None;
                                    s.open_panel(id, window, cx);
                                    cx.notify();
                                },
                            ));
                        }
                        layer = layer
                            .on_hover(cx.listener(move |s, v: &bool, _, cx| s.hover(id, *v, cx)));
                    }
                    root = root.child(layer);
                }
            }
        }
        self.clip_surface(window);
        self.schedule(
            if window.is_visible() {
                next
            } else {
                Refresh::Idle
            },
            window,
            cx,
        );
        root.child(shell)
    }
}
