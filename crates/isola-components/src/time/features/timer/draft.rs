//! 分段输入只维护本轮草稿，确认后由宿主调度。
/// 两位小时允许的最长时长。
pub const MAX: u32 = 359999;
/// 每个分段对应的秒数。
const UNITS: [u32; 3] = [3600, 60, 1];
/// 时长输入草稿。选中一段后首次键入会替换该段。
pub struct Draft {
    /// 小时、分钟、秒。
    pub parts: [u32; 3],
    /// 当前选中的段。
    pub selected: Option<usize>,
    /// 等待第二位数字。
    pending: bool,
    /// 开始编辑之前的值，供取消时还原。
    original: [u32; 3],
}
impl Draft {
    /// 初始化草稿，不自动开始。
    pub fn new(seconds: u32) -> Self {
        let s = seconds.min(MAX);
        let parts = [s / 3600, s / 60 % 60, s % 60];
        Self {
            parts,
            original: parts,
            selected: None,
            pending: false,
        }
    }
    /// 当前输入的总秒数。
    pub fn seconds(&self) -> u32 {
        self.parts.iter().zip(UNITS).map(|(p, u)| p * u).sum()
    }
    /// 切换输入位置，首次选中时保存整个草稿。
    pub fn select(&mut self, index: usize) {
        if self.selected.is_none() {
            self.original = self.parts;
        }
        self.selected = Some(index.min(2));
        self.pending = false;
    }
    /// 撤销本次连续编辑。
    pub fn cancel(&mut self) -> bool {
        if self.selected.take().is_none() {
            return false;
        }
        self.parts = self.original;
        self.pending = false;
        true
    }
    /// 分段调整，边界处停止，避免意外进位。
    pub fn step(&mut self, index: usize, delta: i32) {
        self.select(index);
        let i = index.min(2);
        self.parts[i] =
            self.parts[i]
                .saturating_add_signed(delta)
                .min(if i == 0 { 99 } else { 59 });
    }
    /// 输入两位后自动移到下一段，超出分秒范围的第二位不生效。
    pub fn digit(&mut self, n: u32) {
        let Some(i) = self.selected else { return };
        if n > 9 {
            return;
        }
        if !self.pending {
            self.parts[i] = n;
            self.pending = true;
            return;
        }
        let value = self.parts[i] * 10 + n;
        if i > 0 && value > 59 {
            return;
        }
        self.parts[i] = value;
        self.select(i + 1);
    }
}
/// 小于一小时的常驻读数省略小时。
pub fn display(s: u32) -> String {
    let short = format!("{:02}:{:02}", s / 60 % 60, s % 60);
    if s >= 3600 {
        format!("{:02}:{short}", s / 3600)
    } else {
        short
    }
}
#[test]
fn undo_and_limits() {
    let mut d = Draft::new(600);
    d.select(1);
    d.digit(5);
    d.digit(9);
    d.step(2, 90);
    assert_eq!(display(d.seconds()), "59:59");
    assert!(d.cancel());
    assert_eq!(d.seconds(), 600);
}
