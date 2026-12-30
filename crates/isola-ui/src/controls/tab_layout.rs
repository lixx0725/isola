//! 独立验证页签归一化位置。
/// 指示器的中心相对导航内容区计算，切换过程中允许小数索引。
pub(crate) fn tab_center(count: usize, position: f32) -> f32 {
    let n = count.max(1) as f32;
    (position.clamp(0., n - 1.) + 0.5) / n
}
#[test]
fn navigation_centers_survive_reordering() {
    assert_eq!(tab_center(2, 0.), 0.25);
    assert_eq!(tab_center(2, 0.5), 0.5);
    assert_eq!(tab_center(3, 1.), 0.5);
    assert_eq!(tab_center(1, 3.), 0.5);
}
