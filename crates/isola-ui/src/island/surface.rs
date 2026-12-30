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
    let split = gpui::px((y * scale).round() / scale) - bounds.origin.y;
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
            // 设计约定：避免大偏移投影被原生区域截成灰色硬边。绘制上限与布局测试共用。
            let shadows =
                [
                    BoxShadow::new(px(0.), px(crate::layout::SHADOW_Y), rgba(0x080d1b26).into())
                        .blur_radius(px(crate::layout::BLUR)),
                ];
            window.paint_drop_shadows(bounds, (bounds.size.height / 2.).into(), &shadows);
            gradient(window, bounds, 0.42, [0x414143, 0x161618, 0x181819]);
            let scale = window.scale_factor();
            let rim = gpui::px((0.8 * scale).round().max(1.) / scale);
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
