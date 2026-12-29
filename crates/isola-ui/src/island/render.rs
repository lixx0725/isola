//! 每帧只采样一次。弹出层固定，整岛反馈作用于胶囊和其中所有文字。
use super::{Appearance, BAR, Island, PAD, WIDTH, surface};
use crate::{components::RenderContext, layout::GAP, motion, theme::TextStyleExt};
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
            .map(|id| (id, false))
            .or_else(|| self.preview.map(|id| (id, true)));
        if target.is_some() {
            self.popup = target;
        }
        if self
            .popup
            .is_some_and(|(id, _)| !self.items().any(|(key, ..)| key == id))
        {
            self.popup = None;
        }
        let duration = if !self.animate {
            0.
        } else if target.is_none() {
            150.
        } else {
            180.
        };
        self.fade
            .target(if target.is_some() { 1. } else { 0. }, duration, now);
        let (alpha, fading) = self.fade.sample(now);
        if alpha == 0. && target.is_none() {
            self.popup = None
        }
        self.extent
            .target(self.row.width, if self.animate { 240. } else { 0. }, now);
        let (width, resizing) = self.extent.sample(now);
        self.clip_width = if resizing {
            self.clip_width.max(self.row.width)
        } else {
            self.row.width
        };
        let (offset, shaking) = self
            .shake
            .filter(|_| self.animate)
            .map_or((0., false), |(start, n)| motion::shake(start, now, n));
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
            .h(px(BAR))
            .flex()
            .gap(px(GAP))
            .items_center()
            .justify_center()
            .child(surface::capsule());
        for (index, ((id, view, compact), slot)) in self
            .items()
            .filter(|(id, ..)| self.in_row(*id))
            .zip(&self.row.slots)
            .enumerate()
        {
            next = next.merge(compact.refresh(&context));
            let mut item = div()
                .id(("slot", index))
                .w(px(*slot))
                .h(px(28.))
                .rounded_full()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(rgba(0xffffff10)))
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
                        .child(compact.render_compact(&context)),
                )
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |s, e: &gpui::MouseDownEvent, w, cx| {
                        s.press(id, e.click_count.is_multiple_of(2), w, cx)
                    }),
                );
            if view.preview(id.1).is_some() {
                item = item
                    .on_hover(cx.listener(move |s, inside: &bool, _, cx| s.hover(id, *inside, cx)));
            }
            if self.solo == Some(id)
                && let Some(color) = compact.focus_color()
            {
                shell = shell.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_full()
                        .border_2()
                        .border_color(rgb(color)),
                );
            }
            shell = shell.child(item);
            if let Some((opened, summary)) = self.popup
                && opened == id
            {
                let content = if summary {
                    view.preview(id.1).map(|p| p.render_preview(&context))
                } else {
                    view.panel().map(|p| {
                        next = next.merge(p.panel_refresh(&context));
                        p.render_panel(&context)
                    })
                };
                if let Some(content) = content {
                    let (width, height) = if summary { (252., 50.) } else { (320., 202.) };
                    let mut layer = div()
                        .id("popup")
                        .absolute()
                        .left(px((WIDTH - width) / 2.))
                        .top(px(PAD + BAR + 6. + (1. - alpha) * 3.))
                        .w(px(width))
                        .h(px(height))
                        .rounded(px(22.))
                        .bg(rgb(self.theme.surface))
                        .opacity(alpha)
                        .child(content);
                    if summary && target.is_some() {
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
