//! V21 主岛表面。阴影和高光在同一画布内绘制，不参与文字排版。
use gpui::{
    Bounds, BoxShadow, ContentMask, Pixels, Window, canvas, fill, linear_color_stop,
    linear_gradient, prelude::*, px, rgb, rgba,
};

/// GPUI 的线性渐变仅支持两个色标。以同一条水平线分区，保持完整的圆弧端点。
fn gradient(window: &mut Window, bounds: Bounds<Pixels>, mid: f32, colors: [u32; 3]) {
    // 遮罩向外取整，交界处先对齐物理像素，避免两个半透明边缘叠印。
    let scale = window.scale_factor();
    let y = f32::from(bounds.origin.y + bounds.size.height * mid);
    let split = px((y * scale).round() / scale) - bounds.origin.y;
    let mut upper = bounds;
    upper.size.height = split;
    let mut lower = bounds;
    lower.origin.y += split;
    lower.size.height -= split;

    for (mask, start, end, from, to) in [
        (upper, 0., mid, colors[0], colors[1]),
        (lower, mid, 1., colors[1], colors[2]),
    ] {
        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            let background = linear_gradient(
                180.,
                linear_color_stop(rgb(from), start),
                linear_color_stop(rgb(to), end),
            );
            window.paint_quad(fill(bounds, background).corner_radii(bounds.size.height / 2.));
        });
    }
}

/// 外圈使用高光与底色预混后的颜色，内圈按物理像素等量收进，避免两端粗细不同。
pub fn capsule() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |bounds, _, window, _| {
            let shadows = [
                BoxShadow::new(px(0.), px(1.), rgba(0x080d1b38).into()).blur_radius(px(1.4)),
                BoxShadow::new(px(0.), px(7.), rgba(0x09133038).into()).blur_radius(px(9.)),
            ];
            window.paint_drop_shadows(bounds, (bounds.size.height / 2.).into(), &shadows);
            gradient(window, bounds, 0.42, [0x414143, 0x161618, 0x181819]);
            let scale = window.scale_factor();
            let rim = px((0.8 * scale).round().max(1.) / scale);
            gradient(
                window,
                bounds.inset(rim),
                0.53,
                [0x151517, 0x0c0c0e, 0x09090a],
            );
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// 面板外形按进度轻微缩放，投影不受原生面板边缘裁切。
pub fn panel(progress: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let k = 1. - progress;
            let mut shape = bounds;
            shape.origin.x += px(6.4 * k);
            shape.size.width -= px(12.8 * k);
            shape.size.height -= px(8. * k);
            let corners = px(26.).into();
            window.paint_drop_shadows(
                shape,
                corners,
                &[
                    BoxShadow::new(px(0.), px(2.), rgba(0x0610281c).into()).blur_radius(px(2.5)),
                    BoxShadow::new(px(0.), px(10.), rgba(0x09122a33).into()).blur_radius(px(12.)),
                ],
            );
            window.paint_quad(
                fill(shape, rgb(0x101011))
                    .corner_radii(corners)
                    .border_widths(px(0.8))
                    .border_color(rgba(0xffffff17)),
            );
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// 从正上方顺时针沿两段直线和两段半圆描绘剩余进度。
pub fn progress(fraction: f32, color: u32, weight: f32) -> impl IntoElement {
    use gpui::{PathBuilder, point};
    use std::f32::consts::{FRAC_PI_2, PI};
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            if fraction <= 0. {
                return;
            }
            let r = f32::from(bounds.size.height) / 2. - 1.;
            let straight = f32::from(bounds.size.width - bounds.size.height);
            let half = straight + PI * r;
            let end = half * 2. * fraction;
            let center = bounds.center();
            let mut line = PathBuilder::stroke(px(weight));
            line.move_to(point(center.x, center.y - px(r)));
            let steps = (end / 2.).ceil() as usize;
            for i in 1..=steps {
                let d = end * i as f32 / steps as f32;
                let (s, sign) = if d <= half { (d, 1.) } else { (d - half, -1.) };
                let (x, y) = if s < straight / 2. {
                    (s, -r)
                } else if s > half - straight / 2. {
                    (half - s, r)
                } else {
                    let a = (s - straight / 2.) / r - FRAC_PI_2;
                    (straight / 2. + r * a.cos(), r * a.sin())
                };
                line.line_to(point(center.x + px(x * sign), center.y + px(y * sign)));
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, rgba(color));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// 完成标记由圆环和两段勾线组成，避免依赖字体的符号覆盖。
pub fn check(t: f32) -> impl IntoElement {
    use gpui::{PathBuilder, point};
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            let mut path = PathBuilder::stroke(px(1.45));
            let pos = |x, y| point(b.origin.x + px(x), b.origin.y + px(y));
            path.move_to(pos(4., 7.));
            let p = (t * 3.).min(1.);
            path.line_to(pos(4. + 2. * p, 7. + 2. * p));
            if t > 1. / 3. {
                let q = (t * 1.5 - 0.5).min(1.);
                path.line_to(pos(6. + 4.3 * q, 9. - 4.8 * q));
            }
            if let Ok(path) = path.build() {
                w.paint_path(path, rgb(0x79dfbd))
            }
        },
    )
    .size(px(14.))
}
