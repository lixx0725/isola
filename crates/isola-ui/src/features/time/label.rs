//! 单行标签通过 GPUI 接收 Windows 输入法文本，组合串不写入数据库。
use crate::*;
use gpui::{Bounds, EntityInputHandler, Pixels, Point, UTF16Selection};
use std::ops::Range;

impl Island {
    /// 非活动时展示占位文本，激活时复用带选区的单行控件。
    pub(crate) fn label_input(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let edit = self.alarms.edit.as_ref().expect("editor visible");
        if edit.typing && self.interaction.expanded {
            return self
                .input_line(
                    &edit.buffer,
                    &edit.marked,
                    false,
                    |s| Some(&mut s.alarms.edit.as_mut()?.buffer),
                    cx,
                )
                .flex_1()
                .min_w_0();
        }
        let value = &edit.buffer.current.text;
        div()
            .id("label")
            .flex_1()
            .min_w_0()
            .h(px(29.))
            .line_height(px(29.))
            .px(px(10.))
            .rounded(px(9.))
            .bg(rgba(0xffffff0d))
            .cursor_text()
            .text_color(rgb(if value.is_empty() { 0x99999d } else { 0xeaeaea }))
            .child(div().truncate().child(if value.is_empty() {
                "标签".to_owned()
            } else {
                value.clone()
            }))
            .on_click(cx.listener(|this, _, w, cx| {
                if let Some(e) = this.alarms.edit.as_mut() {
                    e.typing = true;
                    w.focus(&this.focus, cx);
                    cx.notify();
                }
            }))
    }
    /// 系统使用 UTF-16 位置，组合串在选区内临时替换原值。
    fn input_units(&self) -> Vec<u16> {
        let Some(e) = &self.alarms.edit else {
            return vec![];
        };
        let mut value = e.buffer.current.text.clone();
        if !e.marked.is_empty() {
            value.replace_range(e.buffer.range(), &e.marked);
        }
        value.encode_utf16().collect()
    }
}
impl alarm::Editor {
    /// 将 Windows 范围映射到已提交文本，拒绝拆开代理对的偏移。
    fn select_units(&mut self, r: Range<usize>) {
        let units: Vec<_> = self.buffer.current.text.encode_utf16().collect();
        let index = |i| String::from_utf16(units.get(..i)?).ok().map(|s| s.len());
        if let (Some(a), Some(b)) = (index(r.start), index(r.end)) {
            self.buffer.point(a, 1, false);
            self.buffer.point(b, 1, true);
        }
    }
    /// 读取当前选区的系统位置。
    fn units(&self) -> Range<usize> {
        let range = self.buffer.range();
        let text = &self.buffer.current.text;
        text[..range.start].encode_utf16().count()..text[..range.end].encode_utf16().count()
    }
}
impl EntityInputHandler for Island {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let units = self.input_units();
        let part = units.get(r.clone())?;
        *actual = Some(r);
        String::from_utf16(part).ok()
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let e = self.alarms.edit.as_ref()?;
        let mut range = e.units();
        if !e.marked.is_empty() {
            let n = range.start + e.marked.encode_utf16().count();
            range = n..n;
        }
        Some(UTF16Selection {
            range,
            reversed: e.buffer.current.cursor < e.buffer.current.anchor,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let e = self.alarms.edit.as_ref()?;
        let n = e.units().start;
        (!e.marked.is_empty()).then(|| n..n + e.marked.encode_utf16().count())
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(e) = self.alarms.edit.as_mut() {
            let s = std::mem::take(&mut e.marked);
            if !s.is_empty() {
                e.buffer.insert(&s, false);
            }
            cx.notify()
        }
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(e) = self.alarms.edit.as_mut()
            && e.typing
        {
            if let Some(r) = range
                && e.marked.is_empty()
            {
                e.select_units(r);
            }
            e.marked.clear();
            e.buffer.insert(text, false);
            w.notify_text_input_changed(&self.focus);
            cx.notify();
        }
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(e) = self.alarms.edit.as_mut()
            && e.typing
        {
            if let Some(r) = range
                && e.marked.is_empty()
            {
                e.select_units(r);
            }
            e.marked = text.chars().filter(|c| !c.is_control()).take(128).collect();
            w.notify_text_input_changed(&self.focus);
            cx.notify();
        }
    }
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(Bounds::new(
            self.ime_origin.get(),
            gpui::size(px(1.), bounds.size.height),
        ))
    }
    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        self.alarms.edit.as_ref().map(|e| e.units().end)
    }
}
