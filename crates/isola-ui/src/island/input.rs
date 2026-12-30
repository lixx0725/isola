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
        let previous = self.pending.take().map(|(key, _)| key);
        let Some(view) = self.owner(id) else { return };
        let focusable = self.prefs.focus_enabled() && view.focus(id.source).is_some();
        let panel = view.has_panel(id.source);
        match crate::input::gesture(previous, id, double, focusable, panel) {
            crate::input::Gesture::Focus => {
                if self.solo.toggle(id, focusable) {
                    self.opened = None;
                    window.activate_window();
                    window.focus(&self.focus, cx);
                    self.relayout(window);
                }
            }
            crate::input::Gesture::Wait => {
                // 设计约定：首击不能提前选择页签或抢键盘焦点。隐藏、换源和第二击都取消待办。
                let delay = cx.background_executor().timer((self.double_click)());
                self.pending = Some((
                    id,
                    cx.spawn_in(window, async move |this, cx| {
                        delay.await;
                        let _ = this.update_in(cx, |s, w, cx| {
                            s.pending = None;
                            s.open_panel(id, w, cx);
                            cx.notify();
                        });
                    }),
                ));
            }
            crate::input::Gesture::Panel => self.open_panel(id, window, cx),
            crate::input::Gesture::Ignore => {}
        }
        cx.notify();
    }
    /// 首击确认时重新检查来源，避免误开已被收纳或停用的页面。
    fn open_panel(&mut self, id: Target, window: &mut Window, cx: &mut Context<Self>) {
        if !self.visible(id) {
            return;
        }
        let Some(view) = self.owner(id).filter(|v| v.has_panel(id.source)) else {
            return;
        };
        let session = isola_core::presentation::PanelSession { origin: id };
        let show = self.opened != Some(session);
        if show {
            view.select(id.source);
            window.activate_window();
            window.focus(&self.focus, cx);
        }
        self.opened = show.then_some(session);
    }
    /// 跨越岛与摘要的间隙时用同一个可取消任务，防止晚到的回调重新打开。
    pub(super) fn hover(&mut self, id: Target, inside: bool, cx: &mut Context<Self>) {
        let options = self.prefs.preview_options();
        if self.pending.is_some() || self.opened.is_some() || !options.enabled {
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
                if s.visible(id) && s.opened.is_none() && s.prefs.preview_options().enabled {
                    s.preview = inside.then_some(id);
                    cx.notify();
                }
            });
        }));
    }
    /// 退出编辑、关闭弹出层、解除聚焦按顺序处理。
    pub(super) fn key(&mut self, e: &gpui::KeyDownEvent, w: &Window, cx: &mut Context<Self>) {
        let mods = &e.keystroke.modifiers;
        if mods.control || mods.platform || mods.alt || mods.function {
            return;
        }
        let Some(action) = crate::input::edit(&e.keystroke.key, mods.shift) else {
            return;
        };
        if let Some(session) = self.opened
            && self
                .owner(session.origin)
                .is_some_and(|v| v.key(action, self.services.time().frozen))
        {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if action == isola_core::input::Edit::Cancel {
            self.hover = None;
            if self.pending.take().is_none()
                && self.opened.take().is_none()
                && self.preview.take().is_none()
            {
                if self.solo.active().is_none() {
                    return;
                }
                self.solo.clear();
                self.relayout(w);
            }
            cx.stop_propagation();
            cx.notify();
        }
    }
}
