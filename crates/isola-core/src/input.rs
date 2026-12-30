//! 分段数字编辑的纯状态。平台按键和滚轮由 UI 翻译，业务层决定各段上限与提交条件。
//! 设计约定：一次连续编辑只留一个撤销点，跨段、步进和清空都不能重置它。

/// 当前控件可消费的动作。方向键的含义限定在编辑器内。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// 交由业务页面确认。
    Confirm,
    /// 撤销本次编辑。
    Cancel,
    /// 移到前一段。
    Previous,
    /// Tab 循环切段，反向时从首段回到末段。
    Cycle {
        /// Shift 修饰键决定方向。
        reverse: bool,
    },
    /// 移到后一段。
    Next,
    /// 调整当前段，带符号且不向邻段进位。
    Step(i32),
    /// 清空当前段。
    Clear,
    /// 输入一个十进制数字。
    Digit(u8),
}

/// 固定数量的两位数字段。零段也可安全忽略所有编辑。
pub struct Segments<const N: usize> {
    /// 当前显示的各段。
    parts: [u32; N],
    /// 每段独立的闭区间上限。
    limits: [u32; N],
    /// 当前编辑位置，空值允许外壳接收 Esc。
    selected: Option<usize>,
    /// 已键入一位，等待第二位。
    pending: bool,
    /// 进入编辑时的完整值。
    original: [u32; N],
}

impl<const N: usize> Segments<N> {
    /// 初值按列裁到合法范围。只处理十进制两位段。
    pub fn new(mut parts: [u32; N], limits: [u32; N]) -> Self {
        let limits = limits.map(|v| v.min(99));
        for (part, limit) in parts.iter_mut().zip(limits) {
            *part = (*part).min(limit);
        }
        Self {
            parts,
            limits,
            original: parts,
            selected: None,
            pending: false,
        }
    }

    /// 只读数值，供排版与业务换算共用。
    pub fn parts(&self) -> &[u32; N] {
        &self.parts
    }

    /// 当前高亮的段。
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// 首次选中时保存草稿。失效的鼠标目标不能落到相邻段。
    pub fn select(&mut self, index: usize) {
        if index >= N {
            return;
        }
        if self.selected.is_none() {
            self.original = self.parts;
        }
        self.selected = Some(index);
        self.pending = false;
    }

    /// 返回是否已消费。未选中时让系统处理导航和逐级退出。
    pub fn handle(&mut self, action: Edit) -> bool {
        let Some(i) = self.selected else { return false };
        match action {
            Edit::Confirm => return false,
            Edit::Cancel => {
                self.parts = self.original;
                self.selected = None;
                self.pending = false;
            }
            Edit::Cycle { reverse } => self.select(if reverse {
                i.checked_sub(1).unwrap_or(N.saturating_sub(1))
            } else if i + 1 == N {
                0
            } else {
                i + 1
            }),
            Edit::Previous => self.select(i.saturating_sub(1)),
            Edit::Next => self.select((i + 1).min(N.saturating_sub(1))),
            Edit::Clear => {
                self.parts[i] = 0;
                self.pending = false;
            }
            Edit::Step(delta) => {
                self.parts[i] = self.parts[i]
                    .saturating_add_signed(delta)
                    .min(self.limits[i]);
                self.pending = false;
            }
            Edit::Digit(n) => {
                if n > 9 {
                    return false;
                }
                let value = if self.pending { self.parts[i] * 10 } else { 0 } + u32::from(n);
                if value <= self.limits[i] {
                    self.parts[i] = value;
                    if self.pending {
                        self.select((i + 1).min(N.saturating_sub(1)));
                    } else {
                        self.pending = true;
                    }
                }
            }
        }
        true
    }
}

#[test]
fn clock_fields_share_one_undo_point() {
    let mut d = Segments::new([12, 34], [23, 59]);
    assert!(!d.handle(Edit::Next));
    d.select(0);
    for a in [
        Edit::Digit(2),
        Edit::Digit(9),
        Edit::Digit(3),
        Edit::Step(50),
    ] {
        assert!(d.handle(a));
    }
    assert_eq!(d.parts(), &[23, 59]);
    d.handle(Edit::Clear);
    d.handle(Edit::Previous);
    d.handle(Edit::Step(-100));
    assert_eq!(d.parts(), &[0, 0]);
    assert!(d.handle(Edit::Cancel));
    assert_eq!(d.parts(), &[12, 34]);
    assert!(!d.handle(Edit::Cancel));
}

#[test]
fn tab_wraps_only_during_editing() {
    let mut d = Segments::new([0, 5, 0], [99, 59, 59]);
    let cycle = Edit::Cycle { reverse: false };
    assert!(!d.handle(cycle));
    d.select(0);
    d.handle(Edit::Cycle { reverse: true });
    assert_eq!(d.selected(), Some(2));
    d.handle(Edit::Digit(3));
    d.handle(cycle);
    assert_eq!(d.selected(), Some(0));
    d.handle(Edit::Cancel);
    assert_eq!(d.parts(), &[0, 5, 0]);
}
