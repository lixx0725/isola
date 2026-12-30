//! 倒计时只定义时长范围和单位，输入状态由通用分段编辑器维护。
use isola_core::input::Segments;
/// 最大输入为 99:59:59。
pub const MAX: u32 = 359999;
/// 小时、分钟、秒按段输入，独立于闹钟的 24 小时约束。
pub type Draft = Segments<3>;
/// 从合法的进程内草稿初始化。
pub fn draft(seconds: u32) -> Draft {
    let s = seconds.min(MAX);
    Segments::new([s / 3600, s / 60 % 60, s % 60], [99, 59, 59])
}
/// 提交给后台的时长以秒为单位。
pub fn total(d: &Draft) -> u32 {
    let [h, m, s] = *d.parts();
    h * 3600 + m * 60 + s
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
    let mut d = draft(600);
    use isola_core::input::Edit;
    d.select(1);
    d.handle(Edit::Digit(5));
    d.handle(Edit::Digit(9));
    d.handle(Edit::Step(90));
    assert_eq!(display(total(&d)), "59:59");
    assert!(d.handle(Edit::Cancel));
    assert_eq!(total(&d), 600);
}
