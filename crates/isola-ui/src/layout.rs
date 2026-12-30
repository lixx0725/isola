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

/// GPUI 将阴影包络扩展三个模糊半径。底部仍需为分离面板留下间隙。
pub(crate) const BLUR: f32 = 1.6;
/// 垂直偏移保持在六个逻辑像素的底部余量内。
pub(crate) const SHADOW_Y: f32 = 0.8;
/// 预留两侧抖动与抗锯齿空间，底部不扩大现有命中范围。
pub(crate) fn body_region(width: f32, pad: f32, body: f32, height: f32) -> [f32; 5] {
    let margin = 6.;
    [
        (width - body) / 2. - 12.,
        pad - margin,
        body + 24.,
        height + 2. * margin,
        height + 2. * margin,
    ]
}
#[test]
fn shadow_envelope_fits_normal_and_focused_clip() {
    for h in [38., 44.] {
        let [_, top, _, height, diameter] = body_region(364., 14., 112., h);
        assert!(top <= 14. + SHADOW_Y - 3. * BLUR);
        assert!(top + height >= 14. + h + SHADOW_Y + 3. * BLUR);
        assert_eq!(diameter, height);
    }
}

/// 从顶部中心顺时针走过胶囊周长。直边只提交端点，圆弧使用固定采样点。
/// 设计约定：剩余量改变只移动最后一段，已绘制的圆角不能跟着总步数抖动。
pub(crate) fn trace_outline(
    width: f32,
    height: f32,
    fraction: f32,
    mut emit: impl FnMut(f32, f32),
) {
    use std::f32::consts::{FRAC_PI_2, PI};
    if width < height || height <= 2. || fraction <= 0. {
        return;
    }
    let radius = height / 2. - 1.;
    let span = (width - height) / 2.;
    let arc = PI * radius;
    let mut left = (4. * span + 2. * arc) * fraction.min(1.);
    emit(0., -radius);
    for sign in [1., -1.] {
        let straight = if sign > 0. { span } else { 2. * span };
        let origin = if sign > 0. { 0. } else { span };
        if straight > 0. {
            emit(origin + sign * left.min(straight), -sign * radius);
            if left <= straight {
                return;
            }
            left -= straight;
        }
        let angle = (left / radius).min(PI);
        for i in 1..=32 {
            let a = (PI * (i as f32 / 32.)).min(angle);
            let (sin, cos) = (a - FRAC_PI_2).sin_cos();
            emit(sign * (span + radius * cos), sign * radius * sin);
            if a >= angle {
                break;
            }
        }
        if left <= arc {
            return;
        }
        left -= arc;
    }
    if span > 0. {
        emit(-span + left.min(span), -radius);
    }
}

#[test]
fn perimeter_starts_at_top_and_closes_without_a_seam() {
    for (width, height) in [(116., 44.), (228., 38.), (332., 38.)] {
        let r = height / 2. - 1.;
        for (fraction, expected) in [
            (0.25, (width / 2. - 1., 0.)),
            (0.5, (0., r)),
            (0.75, (1. - width / 2., 0.)),
            (1., (0., -r)),
        ] {
            let mut points = Vec::new();
            trace_outline(width, height, fraction, |x, y| points.push((x, y)));
            assert_eq!(points.first(), Some(&(0., -r)));
            assert!(points.len() <= 68);
            let (x, y) = *points.last().unwrap();
            assert!((x - expected.0).abs() < 0.001 && (y - expected.1).abs() < 0.001);
        }
    }
    trace_outline(112., 38., 0., |_, _| panic!("empty progress"));
}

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
