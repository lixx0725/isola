//! 短标签编辑器。平台按 UTF-16 寻址，内部按标量移动，避免截断代理对。
use gpui::{
    App, Bounds, InputHandler, Pixels, Point, UTF16Selection, Window, div, prelude::*, px, rgb,
};
use std::{cell::RefCell, ops::Range, rc::Rc};
/// 编辑状态只属于当前草稿。
#[derive(Default)]
struct Buffer {
    /// 标签使用 24 个标量上限，设置草稿可单独指定。
    limit: Option<usize>,
    /// 单行内容。
    text: String,
    /// UTF-16 选择区。
    range: Range<usize>,
    /// 输入法暂存区。
    marked: Option<Range<usize>>,
    /// 当前接受文字。
    active: bool,
    /// 输入法候选框定位。
    bounds: Bounds<Pixels>,
}
impl Buffer {
    /// 平台给出的越界位置向前收敛到完整字符。
    fn clamp(&self, index: usize) -> usize {
        self.text
            .chars()
            .scan(0, |n, c| {
                *n += c.len_utf16();
                Some(*n)
            })
            .take_while(|n| *n <= index)
            .last()
            .unwrap_or(0)
    }
    /// 返回合法半开区间。
    fn normalize(&self, r: Range<usize>) -> Range<usize> {
        self.clamp(r.start)..self.clamp(r.end.max(r.start))
    }
    /// 选区复制和输入法查询共用。
    fn part(&self, r: Range<usize>) -> String {
        String::from_utf16_lossy(&self.text.encode_utf16().collect::<Vec<_>>()[self.normalize(r)])
    }
    /// 替换上次合成区，绝不把逐键拼音累加到标签中。
    fn insert(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        mark: bool,
        selection: Option<Range<usize>>,
    ) {
        let replace = r
            .or(self.marked.take())
            .unwrap_or_else(|| self.range.clone());
        let r = self.normalize(replace);
        let mut text = self.part(0..r.start);
        let rest = self.part(r.end..usize::MAX);
        let limit = self.limit.unwrap_or(24) + if mark { 72 } else { 0 };
        text.extend(
            s.chars()
                .filter(|c| !c.is_control())
                .take(limit.saturating_sub(text.chars().count() + rest.chars().count())),
        );
        let end = text.encode_utf16().count();
        text.push_str(&rest);
        self.text = text;
        self.marked = mark.then_some(r.start..end);
        self.range = selection.map_or(end..end, |sel| {
            self.normalize(
                (r.start.saturating_add(sel.start)).min(end)
                    ..(r.start.saturating_add(sel.end)).min(end),
            )
        });
    }
}
/// 可在任意面板中绑定的单行输入框。
#[derive(Clone, Default)]
pub struct TextField(Rc<RefCell<Buffer>>);
impl TextField {
    /// 初始化时光标放在末尾。
    pub fn new(s: &str) -> Self {
        let out = Self::default();
        out.0.borrow_mut().insert(None, s, false, None);
        out
    }
    /// 设置草稿容纳完整列表，自动选中原值，避免静默截断已有配置。
    pub fn editing(s: &str) -> Self {
        let out = Self::default();
        {
            let mut b = out.0.borrow_mut();
            b.limit = Some(s.chars().count().max(1024));
            b.insert(None, s, false, None);
            b.active = true;
            b.range.start = 0;
        }
        out
    }
    /// 日期等分段字段共用平台输入与粘贴。选择范围按 UTF-16 单位表示。
    pub fn select_range(&self, start: usize, end: usize) {
        let mut b = self.0.borrow_mut();
        b.active = true;
        b.range = b.clamp(start)..b.clamp(end);
    }
    /// 外部可在失焦后清除草稿。
    pub fn active(&self) -> bool {
        self.0.borrow().active
    }
    /// 读取已确认内容。
    pub fn value(&self) -> String {
        self.0.borrow().text.clone()
    }
    /// 切换到其他控件时结束文字路由。
    pub fn blur(&self) {
        let mut b = self.0.borrow_mut();
        if b.marked.is_some() {
            b.insert(None, "", false, None);
        }
        b.active = false;
    }
    /// 草稿提交前必须结束输入法合成。
    pub fn composing(&self) -> bool {
        self.0.borrow().marked.is_some()
    }
    /// 活跃输入框优先于时间分段和页签快捷键。普通字符交给平台。
    pub fn key(&self, e: &gpui::KeyDownEvent, cx: &mut App) -> bool {
        let mut b = self.0.borrow_mut();
        if !b.active {
            return false;
        }
        if b.marked.is_some() {
            return true;
        }
        let k = e.keystroke.key.as_str();
        let ctrl = e.keystroke.modifiers.control || e.keystroke.modifiers.platform;
        let end = b.text.encode_utf16().count();
        let r = b.range.clone();
        let prev = b.clamp(r.start.saturating_sub(1));
        let next = (r.end + 1..=end).find(|&i| b.clamp(i) == i).unwrap_or(end);
        match k {
            "enter" => return false,
            "escape" | "tab" => b.active = false,
            "a" if ctrl => b.range = 0..end,
            "v" if ctrl => {
                if let Some(s) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    b.insert(None, &s, false, None)
                }
            }
            "c" | "x" if ctrl => {
                if !r.is_empty() {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(b.part(r)));
                    if k == "x" {
                        b.insert(None, "", false, None)
                    }
                }
            }
            "left" | "right" | "home" | "end" => {
                let n = match k {
                    "home" => 0,
                    "end" => end,
                    "left" if r.is_empty() => prev,
                    "left" => r.start,
                    _ if r.is_empty() => next,
                    _ => r.end,
                };
                b.range = n..n
            }
            "delete" | "backspace" => {
                let cut = if !r.is_empty() {
                    r
                } else if k == "delete" {
                    r.start..next
                } else {
                    prev..r.end
                };
                b.insert(Some(cut), "", false, None)
            }
            _ => {}
        }
        true
    }
    /// 使用窗口已有的焦点句柄，隐藏面板后自动解除输入注册。
    pub fn render(
        &self,
        theme: &crate::theme::Theme,
        placeholder: &'static str,
    ) -> gpui::Stateful<gpui::Div> {
        let b = self.0.borrow();
        let field = self.clone();
        let input = self.clone();
        let mut line = div()
            .id("text-field")
            .relative()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .h(px(28.))
            .px(px(10.))
            .rounded(px(9.))
            .bg(rgb(theme.control))
            .overflow_hidden()
            .whitespace_nowrap()
            .cursor_text()
            .text_size(px(12.))
            .on_click(move |_, w, _| {
                field.0.borrow_mut().active = true;
                w.refresh()
            });
        if !b.active {
            return line
                .text_color(rgb(if b.text.is_empty() {
                    theme.secondary
                } else {
                    theme.foreground
                }))
                .child(if b.text.is_empty() {
                    placeholder.to_owned()
                } else {
                    b.text.clone()
                });
        }
        let r = b.range.clone();
        line = line
            .child(div().flex_none().child(b.part(0..r.start)))
            .child(div().flex_none().bg(rgb(theme.accent)).w(px(1.)).h(px(15.)))
            .child(
                div()
                    .flex_none()
                    .text_color(rgb(theme.accent))
                    .child(b.part(r.clone())),
            )
            .child(div().flex_none().child(b.part(r.end..usize::MAX)));
        line.child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, w, cx| {
                    input.0.borrow_mut().bounds = bounds;
                    if let Some(focus) = w.focused(cx) {
                        w.handle_input(&focus, input, cx)
                    }
                },
            )
            .absolute()
            .size_full(),
        )
    }
}
impl InputHandler for TextField {
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut App,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.0.borrow().range.clone(),
            reversed: false,
        })
    }
    fn marked_text_range(&mut self, _: &mut Window, _: &mut App) -> Option<Range<usize>> {
        self.0.borrow().marked.clone()
    }
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        adjust: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<String> {
        let b = self.0.borrow();
        *adjust = Some(b.normalize(r.clone()));
        Some(b.part(r))
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        w: &mut Window,
        _: &mut App,
    ) {
        self.0.borrow_mut().insert(r, s, false, None);
        w.refresh()
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        sel: Option<Range<usize>>,
        w: &mut Window,
        _: &mut App,
    ) {
        self.0.borrow_mut().insert(r, s, true, sel);
        w.refresh()
    }
    fn unmark_text(&mut self, w: &mut Window, _: &mut App) {
        let mut b = self.0.borrow_mut();
        if let Some(r) = b.marked.clone() {
            let s = b.part(r);
            b.insert(None, &s, false, None);
        }
        w.refresh()
    }
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<Bounds<Pixels>> {
        Some(self.0.borrow().bounds)
    }
    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<usize> {
        None
    }
}
#[test]
fn replacement_respects_utf16_and_composition() {
    let mut b = Buffer::default();
    b.insert(None, "早🌅", false, None);
    assert_eq!(b.clamp(2), 1);
    b.insert(None, "hui", true, None);
    b.insert(None, "会议", false, None);
    assert_eq!(b.text, "早🌅会议");
    assert!(b.marked.is_none());
    b.insert(Some(1..3), "\n", false, None);
    assert_eq!(b.text, "早会议");
}
