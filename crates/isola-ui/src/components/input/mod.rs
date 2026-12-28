//! 公用单行输入框。绘制、鼠标命中和输入法候选定位共享实际字形测量。
mod buffer;
use crate::*;
pub(crate) use buffer::Buffer;
use gpui::{
    Bounds, ClipboardItem, Div, ElementInputHandler, Pixels, Stateful, canvas, fill, point, size,
};
use std::{cell::Cell, rc::Rc};

impl Buffer {
    /// 标签字符交给 Windows 输入法，日期只接受 ASCII 表达式。
    pub fn key(&mut self, e: &KeyDownEvent, date: bool, cx: &mut Context<Island>) -> bool {
        let k = &e.keystroke;
        let key = k.key.as_str();
        if k.modifiers.control {
            match key {
                "a" => self.point(0, 3, false),
                "c" | "x" if !self.range().is_empty() => {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        self.current.text[self.range()].to_owned(),
                    ));
                    if key == "x" {
                        return self.insert("", date);
                    }
                }
                "v" => {
                    if let Some(s) = cx.read_from_clipboard().and_then(|v| v.text()) {
                        return self.insert(s.trim(), date);
                    }
                }
                "z" if !k.modifiers.shift => self.command("undo", false),
                "z" | "y" => self.command("redo", false),
                _ => {}
            }
        } else if date && key == "=" && k.modifiers.shift {
            return self.insert("+", true);
        } else if date && k.key_char.as_deref().unwrap_or(key).len() == 1 {
            return self.insert(k.key_char.as_deref().unwrap_or(key), true);
        } else {
            self.command(key, k.modifiers.shift);
        }
        true
    }
}
/// 业务只提供当前编辑器，不在通用组件里执行日期跳转或保存。
pub(crate) type Access = fn(&mut Island) -> Option<&mut Buffer>;
impl Island {
    /// 活动输入按光标位置水平滚动，选区与文字使用同一条排版结果。
    pub(crate) fn input_line(
        &self,
        buffer: &Buffer,
        marked: &str,
        date: bool,
        access: Access,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let mut value = buffer.current.text.clone();
        let mut selection = buffer.range();
        let mut cursor = buffer.current.cursor;
        if !marked.is_empty() {
            value.replace_range(selection.clone(), marked);
            cursor = selection.start + marked.len();
            selection.end = cursor;
        }
        let line = Rc::new(self.shape(&value, 12.));
        let origin = Rc::new(Cell::new(px(0.)));
        let hit = {
            let line = line.clone();
            let origin = origin.clone();
            move |x: Pixels| line.closest_index_for_x(x - origin.get())
        };
        let drag = hit.clone();
        let focus = self.focus.clone();
        let entity = cx.entity();
        let caret = self.caret;
        let ime = self.ime_origin.clone();
        let h = if date { 25. } else { 29. };
        div()
            .id(if date { "date-input" } else { "label-input" })
            .relative()
            .h(px(h))
            .rounded(px(8.))
            .bg(rgba(if date { 0xffffff06 } else { 0xffffff10 }))
            .cursor_text()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    w.focus(&this.focus, cx);
                    if let Some(b) = access(this) {
                        b.point(hit(e.position.x), e.click_count, e.modifiers.shift);
                        this.caret = true;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &gpui::MouseMoveEvent, _, cx| {
                if e.dragging()
                    && let Some(b) = access(this)
                {
                    b.point(drag(e.position.x), 1, true);
                    cx.notify();
                }
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        let available = (bounds.size.width - px(14.)).max(px(1.));
                        let x = line.x_for_index(cursor);
                        let offset = (x - available).max(px(0.));
                        let left = bounds.origin.x + px(6.) - offset;
                        origin.set(left);
                        let pos = point(left, bounds.origin.y);
                        let top = bounds.center().y - px(8.);
                        let start = line.x_for_index(selection.start);
                        let end = line.x_for_index(selection.end);
                        if !selection.is_empty() {
                            window.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(left + start, top),
                                        size(end - start, px(16.)),
                                    ),
                                    rgba(0xffffff29),
                                )
                                .corner_radii(px(3.)),
                            );
                        } else if caret {
                            window.paint_quad(fill(
                                Bounds::new(point(left + x, top), size(px(1.), px(16.))),
                                rgb(0xfafafa),
                            ));
                        }
                        let _ = line.paint(
                            pos,
                            bounds.size.height,
                            gpui::TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                        if !date {
                            ime.set(point(left + x, top));
                            window.handle_input(
                                &focus,
                                ElementInputHandler::new(bounds, entity),
                                cx,
                            );
                        }
                    },
                )
                .size_full(),
            )
    }
    /// 只有输入框可见且未被提醒接管时才调度闪烁。
    pub(crate) fn blink(&mut self, cx: &mut Context<Self>) {
        let active = self.presented
            && self.interaction.expanded
            && !self.alert.active()
            && !self.reduced
            && match self.interaction.page {
                Calendar => self.calendar.editing(),
                Alarm => self.alarms.edit.as_ref().is_some_and(|e| e.typing),
                _ => false,
            };
        if !active {
            self.blink_task = None;
            self.caret = true;
        } else if self.blink_task.is_none() {
            self.blink_task = Some(cx.spawn(async move |view, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(530))
                        .await;
                    if view
                        .update(cx, |s, cx| {
                            s.caret = !s.caret;
                            cx.notify();
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }));
        }
    }
}
