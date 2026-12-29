//! 外壳只路由稳定身份。悬停、固定面板和聚焦互相独立。
use super::{Appearance, Island, Target};
use gpui::{Context, Window};

impl<P: Appearance> Island<P> {
    /// 点击优先于尚未触发的悬停。双击仅在同一目标上成立。
    pub(super) fn press(
        &mut self,
        id: Target,
        double: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hover = None;
        self.preview = None;
        let repeat = self.last.replace(id) == Some(id);
        let Some((_, view, compact)) = self.items().find(|(target, ..)| *target == id) else {
            return;
        };
        if double && repeat && self.prefs.focus_enabled() && compact.focus_color().is_some() {
            self.solo = (self.solo != Some(id)).then_some(id);
            self.opened = None;
            self.rebuild(window);
        } else if view.has_panel(id.1) {
            let show = self.opened != Some(id);
            if show {
                view.select(id.1);
                window.activate_window();
                window.focus(&self.focus, cx);
            }
            self.opened = show.then_some(id);
        }
        cx.notify();
    }
    /// 跨越岛与摘要的间隙时用同一个可取消任务，防止晚到的回调重新打开。
    pub(super) fn hover(&mut self, id: Target, inside: bool, cx: &mut Context<Self>) {
        let options = self.prefs.preview_options();
        if self.opened.is_some() || !options.enabled {
            return;
        }
        self.hover = None;
        if inside && self.preview == Some(id) {
            return;
        }
        let delay = if inside {
            options.delay
        } else {
            options.dismiss_delay
        };
        let timer = cx.background_executor().timer(delay.get());
        self.hover = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |s, cx| {
                if s.presented && s.opened.is_none() && s.prefs.preview_options().enabled {
                    s.preview = inside.then_some(id);
                    cx.notify();
                }
            });
        }));
    }
    /// 退出编辑、关闭弹出层、解除聚焦按顺序处理。
    pub(super) fn key(&mut self, e: &gpui::KeyDownEvent, w: &Window, cx: &mut Context<Self>) {
        if let Some(id) = self.opened
            && self
                .components
                .active()
                .any(|v| v.descriptor().id == id.0 && v.key(e, self.services.time().frozen))
        {
            cx.notify();
            return;
        }
        if e.keystroke.key == "escape" {
            self.hover = None;
            if self.opened.take().is_none() && self.preview.take().is_none() {
                self.solo = None;
                self.rebuild(w);
            }
            cx.notify();
        }
    }
}
