//! 外壳只路由稳定身份。悬停、固定面板和聚焦互相独立。
use super::{Appearance, Island, Target};
use gpui::{Context, Window};

impl<P: Appearance> Island<P> {
    /// 设计约定：所有关闭路径共用会话出口，不等下次打开才释放草稿。
    pub(super) fn close_panel(&mut self) -> bool {
        let Some(session) = self.opened.take() else {
            return false;
        };
        if let Some(v) = self.owner(session.origin) {
            v.panel_closed();
        }
        true
    }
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
        self.pending = None;
        let previous = self.last_press.replace(id);
        let Some(view) = self.owner(id) else { return };
        let focusable = self.prefs.focus_enabled() && view.focus(id.source).is_some();
        let panel = view.has_panel(id.source);
        match crate::input::gesture(previous, id, double, focusable, panel) {
            crate::input::Gesture::Focus => {
                if self.solo.toggle(id, focusable) {
                    // 设计约定：首击可能已响应。双击成立后立即撤掉首击弹层，不再播放淡出。
                    self.last_press = None;
                    self.close_panel();
                    self.popup = None;
                    self.fade = crate::motion::Tween::new(0.);
                    window.activate_window();
                    window.focus(&self.focus, cx);
                    self.relayout(window);
                }
            }
            crate::input::Gesture::Wait => {
                let delay = cx.background_executor().timer(crate::input::CLICK_CONFIRM);
                self.pending = Some(cx.spawn_in(window, async move |this, cx| {
                    delay.await;
                    let _ = this.update_in(cx, |s, w, cx| {
                        s.pending = None;
                        if s.last_press == Some(id) && s.presented {
                            s.open_panel(id, w, cx);
                            cx.notify();
                        }
                    });
                }));
            }
            crate::input::Gesture::Panel => self.open_panel(id, window, cx),
            crate::input::Gesture::Ignore => {}
        }
        cx.notify();
    }
    /// 首击确认时重新检查来源，避免误开已被收纳或停用的页面。
    pub(super) fn open_panel(&mut self, id: Target, window: &mut Window, cx: &mut Context<Self>) {
        if !self.visible(id) {
            return;
        }
        if !self.owner(id).is_some_and(|v| v.has_panel(id.source)) {
            return;
        };
        let session = isola_core::presentation::PanelSession { origin: id };
        let show = self.opened != Some(session);
        self.close_panel();
        if show && let Some(view) = self.owner(id) {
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
        // 旧目标的离开事件可能晚于新目标的进入，不允许它关掉新摘要。
        if !inside
            && (self.preview.is_some_and(|active| active != id)
                || self.hover.as_ref().is_some_and(|(owner, _)| *owner != id))
        {
            return;
        }
        self.hover = None;
        if inside && self.preview.is_some() {
            if self.preview != Some(id) && self.visible(id) {
                self.preview = Some(id);
                cx.notify();
            }
            return;
        }
        if !inside && self.preview.is_none() {
            return;
        }
        let Some(preview) = self.owner(id).and_then(|v| v.preview(id.source)) else {
            return;
        };
        let mut delay = preview.timing().delay(inside, options);
        if inside {
            delay = delay.max(preview.minimum_delay());
        }
        let timer = cx.background_executor().timer(delay);
        self.hover = Some((
            id,
            cx.spawn(async move |this, cx| {
                timer.await;
                let _ = this.update(cx, |s, cx| {
                    s.hover = None;
                    if s.visible(id) && s.opened.is_none() && s.prefs.preview_options().enabled {
                        s.preview = inside.then_some(id);
                        cx.notify();
                    }
                });
            }),
        ));
    }
    /// 退出编辑、关闭弹出层、解除聚焦按顺序处理。
    pub(super) fn key(&mut self, e: &gpui::KeyDownEvent, w: &Window, cx: &mut Context<Self>) {
        if let Some(v) = self.opened.and_then(|s| self.owner(s.origin))
            && v.text_field().is_some_and(|f| !f.composing())
            && let Some(action) = crate::input::edit(&e.keystroke.key, e.keystroke.modifiers.shift)
            && v.editor_key(action)
        {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if let Some(field) = self
            .opened
            .and_then(|s| self.owner(s.origin))
            .and_then(|v| v.text_field())
            && field.key(e, cx)
        {
            cx.notify();
            return;
        }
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
            if let Some(id) = self.takeover
                && let Some(v) = self.owner(id)
            {
                v.release_takeover();
                self.preview = None;
                self.close_panel();
                cx.stop_propagation();
                cx.notify();
                return;
            }
            self.hover = None;
            self.last_press = None;
            if self.pending.take().is_none() && !self.close_panel() && self.preview.take().is_none()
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
