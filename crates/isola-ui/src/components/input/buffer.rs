//! 单行编辑缓冲。下标统一为字节偏移，移动和删除始终对齐完整字素。
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// 一次编辑对应的文本和方向性选择。
#[derive(Clone, Default)]
pub(crate) struct Selection {
    /// 已经确认的值。
    pub text: String,
    /// 固定端。
    pub anchor: usize,
    /// 活动端。
    pub cursor: usize,
}
/// 仅在编辑期间保留最近 32 步，不写入配置或日志。
#[derive(Default)]
pub(crate) struct Buffer {
    /// 当前文本及选区。
    pub current: Selection,
    /// 已经完成的操作。
    undo: Vec<Selection>,
    /// 可重做的操作。
    redo: Vec<Selection>,
}
impl Buffer {
    /// 首次开始日期编辑时全选，标签默认定位到末尾。
    pub fn new(text: String, select: bool) -> Self {
        let cursor = text.len();
        Self {
            current: Selection {
                text,
                cursor,
                anchor: if select { 0 } else { cursor },
            },
            ..Default::default()
        }
    }
    /// 排序后的半开区间。
    pub fn range(&self) -> Range<usize> {
        let s = &self.current;
        s.cursor.min(s.anchor)..s.cursor.max(s.anchor)
    }
    /// 选择端点不能落在组合字素中间。
    fn edges(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.current
            .text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain([self.current.text.len()])
    }
    /// 单击定位、双击分段、三击整行，拖动保留锚点。
    pub fn point(&mut self, index: usize, clicks: usize, extend: bool) {
        let i = self.edges().rfind(|x| *x <= index).unwrap_or(0);
        let s = &mut self.current;
        if clicks >= 3 {
            s.anchor = 0;
            s.cursor = s.text.len();
        } else if clicks == 2 {
            let mut fields = s.text.split_word_bound_indices();
            let (a, part) = fields
                .find(|(a, v)| *a + v.len() > i)
                .or_else(|| s.text.split_word_bound_indices().next_back())
                .unwrap_or((0, ""));
            s.anchor = a;
            s.cursor = a + part.len();
        } else {
            s.cursor = i;
            if !extend {
                s.anchor = i;
            }
        }
    }
    /// 超限时拒绝整个改动，避免粘贴截断已有内容。
    pub fn insert(&mut self, value: &str, date: bool) -> bool {
        if value.len() > 1024
            || value.chars().any(char::is_control)
            || date
                && !value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"+-./".contains(&b))
        {
            return false;
        }
        let range = self.range();
        let mut next = self.current.text.clone();
        next.replace_range(range.clone(), value);
        if next.len() > 1024 || next.graphemes(true).count() > 16 {
            return false;
        }
        if self.undo.len() == 32 {
            self.undo.remove(0);
        }
        self.redo.clear();
        let target = range.start + value.len();
        let cursor = next
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .find(|i| *i >= target)
            .unwrap_or(next.len());
        self.undo.push(std::mem::replace(
            &mut self.current,
            Selection {
                text: next,
                cursor,
                anchor: cursor,
            },
        ));
        true
    }
    /// 键盘移动、删除与撤销重做。
    pub fn command(&mut self, key: &str, shift: bool) {
        let i = self.current.cursor;
        let prev = self.edges().rfind(|n| *n < i).unwrap_or(0);
        let end = self.current.text.len();
        let next = self.edges().find(|n| *n > i).unwrap_or(end);
        let range = self.range();
        let pos = match key {
            "undo" | "redo" => {
                let (a, b) = if key == "undo" {
                    (&mut self.undo, &mut self.redo)
                } else {
                    (&mut self.redo, &mut self.undo)
                };
                if let Some(other) = a.pop() {
                    b.push(std::mem::replace(&mut self.current, other));
                }
                return;
            }
            "backspace" | "delete" => {
                if range.is_empty() {
                    self.current.anchor = if key == "delete" { next } else { prev };
                }
                if !self.range().is_empty() {
                    self.insert("", false);
                }
                return;
            }
            "home" => 0,
            "end" => end,
            "left" if !shift && !range.is_empty() => range.start,
            "right" if !shift && !range.is_empty() => range.end,
            "left" => prev,
            "right" => next,
            _ => return,
        };
        self.point(pos, 1, shift);
    }
}
#[test]
fn selection_and_history() {
    let mut b = Buffer::new("2026-12-28".into(), true);
    b.point(6, 1, false);
    assert_eq!(b.range(), 6..6);
    b.point(6, 2, false);
    assert_eq!(b.range(), 5..7);
    assert!(b.insert("02", true));
    assert_eq!(b.current.text, "2026-02-28");
    b.command("undo", false);
    assert_eq!(b.current.text, "2026-12-28");
    b.command("redo", false);
    assert_eq!(b.current.text, "2026-02-28");
    assert!(!b.insert("日期", true));
}
#[test]
fn emoji_and_reverse_drag() {
    let mut b = Buffer::new("a👩‍💻舟".into(), false);
    b.command("left", false);
    b.command("backspace", false);
    assert_eq!(b.current.text, "a舟");
    b.point(4, 1, false);
    b.point(0, 1, true);
    assert_eq!(b.range(), 0..4);
    assert!(!b.insert(&"舟".repeat(17), false));
    assert_eq!(b.current.text, "a舟");
}
