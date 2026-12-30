//! 单行测量，仅在布局输入改变时计算。过宽时保留完整组件前缀。
//! 预留设计：P3 收纳后仍须保留系统入口。空行没有命中区域，Launcher 快捷键不能依赖已有槽位。
/// 缓存可见宽度与各项实际占位。
#[derive(Default)]
pub(crate) struct Row {
    /// 胶囊宽度，含两端留白。
    pub width: f32,
    /// 与注册表的活动项顺序对应。
    pub slots: Vec<f32>,
}
/// 主体与胶囊两端的安全距离。
pub(crate) const INSET: f32 = 18.;
/// 一级组件之间的逻辑像素。
pub(crate) const GAP: f32 = 6.;
impl Row {
    /// 保留能放下的连续组件，不缩放读数。首项宽度受原生窗口上限约束。
    pub fn measure(widths: impl Iterator<Item = f32>, limit: f32) -> Self {
        let mut row = Self::default();
        for width in widths {
            let width = width.min(limit - 2. * INSET);
            let next = if row.slots.is_empty() {
                2. * INSET + width
            } else {
                row.width + GAP + width
            };
            if next > limit {
                break;
            }
            row.slots.push(width);
            row.width = next;
        }
        row
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_empty_insets_or_trailing_gap() {
        assert_eq!(Row::measure([].into_iter(), 228.).width, 0.);
        let row = Row::measure([76., 60., 100.].into_iter(), 228.);
        assert_eq!(row.slots, [76., 60.]);
        assert_eq!(row.width, 178.);
    }
}
