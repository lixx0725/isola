//! 天气图标使用统一的 20 单位画布，避免系统表情字体和位图缩放。
use gpui::{Div, linear_color_stop, linear_gradient};
use gpui::{div, prelude::*, px, rgb};
/// 依据气象描述组合日月、云层和降水。
pub(super) fn symbol(text: &str, night: bool, size: f32) -> Div {
    let u = size / 20.;
    let shape = |x: f32, y: f32, w: f32, h: f32, c| {
        div()
            .absolute()
            .left(px(x * u))
            .top(px(y * u))
            .w(px(w * u))
            .h(px(h * u))
            .rounded_full()
            .bg(rgb(c))
    };
    let mut icon = div().relative().size(px(size)).flex_none();
    let wet = text.contains(['雨', '雪']);
    let snow = text.contains('雪');
    if text.is_empty() || text.contains("未知") {
        return icon.child(shape(4., 9., 12., 2., 0x808085));
    }
    if text.contains(['雾', '霾', '沙', '尘', '风']) && !wet {
        for (i, (x, width)) in [(3., 13.), (1., 18.), (5., 12.)].into_iter().enumerate() {
            icon = icon.child(shape(
                x,
                5. + i as f32 * 4.,
                width,
                1.7,
                if text.contains(['沙', '尘']) {
                    0xeac998
                } else {
                    0xbccee3
                },
            ))
        }
        return icon;
    }
    let clear = text == "晴";
    if text.contains('晴') || text.contains("多云") {
        let (x, d) = if clear { (2., 16.) } else { (1., 11.) };
        let (a, b) = if night {
            (0xf3f7ff, 0xa0bfea)
        } else {
            (0xffdf69, 0xff9a23)
        };
        icon = icon.child(shape(x, 2., d, d, a).bg(linear_gradient(
            180.,
            linear_color_stop(rgb(a), 0.),
            linear_color_stop(rgb(b), 1.),
        )));
        if night {
            icon = icon.child(shape(x + d * 0.32, 1., d * 0.8, d * 0.8, 0x121319))
        }
        if clear {
            return icon;
        }
    }
    let y = if wet { 0. } else { 3. };
    let c = if wet { 0xb3c7df } else { 0xdceafe };
    icon = icon
        .child(shape(4., 6. + y, 7., 7., c))
        .child(shape(8., 3. + y, 9., 10., c))
        .child(shape(1., 8. + y, 18., 6., c).bg(linear_gradient(
            180.,
            linear_color_stop(rgb(c), 0.),
            linear_color_stop(rgb(if wet { 0x829fbf } else { 0xb3cfea }), 1.),
        )));
    if wet {
        let n = if text.contains(['大', '暴']) { 5 } else { 3 };
        for i in 0..n {
            let x = 4. + 12. * i as f32 / (n - 1) as f32;
            icon = icon.child(shape(
                x - 0.8,
                15. + (i % 2) as f32,
                1.7,
                if snow { 1.7 } else { 3. },
                if snow { 0xf1fbff } else { 0x67bdff },
            ));
        }
    }
    if text.contains('雷') {
        icon = icon
            .child(shape(9., 10., 2.5, 5., 0xffd359))
            .child(shape(7.5, 14., 2.5, 4., 0xffd359))
    }
    icon
}

/// 固定线宽和留白，避免预警符号回退成彩色表情或改变温度基线。
pub(super) fn triangle(color: u32) -> Div {
    div().size(px(16.)).flex_none().child(
        gpui::canvas(
            |_, _, _| (),
            move |b, _, w, _| {
                let p = |x, y| gpui::point(b.left() + px(x), b.top() + px(y));
                let mut line = gpui::PathBuilder::stroke(px(1.35));
                line.move_to(p(8., 1.6));
                line.line_to(p(15., 14.));
                line.line_to(p(1., 14.));
                line.line_to(p(8., 1.6));
                line.move_to(p(8., 5.8));
                line.line_to(p(8., 9.5));
                line.move_to(p(8., 10.8));
                line.line_to(p(8., 12.));
                if let Ok(path) = line.build() {
                    w.paint_path(path, rgb(color));
                }
            },
        )
        .size_full(),
    )
}
