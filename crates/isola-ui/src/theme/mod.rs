//! 单主岛的逻辑尺寸。GPUI 的系统 DPI 由框架处理，这里只叠加用户倍率。
use std::cell::Cell;
thread_local! {
    static SCALE:Cell<f32>=const{Cell::new(1.)};
    static FONT:Cell<f32>=const{Cell::new(1.)};
    static SHADOW:Cell<bool>=const{Cell::new(true)};
}
/// 仅在 UI 线程接收新偏好时更新，无需逐帧查表。
pub fn apply(p: &isola_core::Preferences) {
    SCALE.set(p.island.scale);
    FONT.set(p.appearance.font_scale);
    SHADOW.set(p.appearance.shadow);
    crate::motion::speed(p.animation.speed);
}
/// 原生区域和逻辑像素共用倍率。
pub fn scale() -> f32 {
    SCALE.get()
}
/// 是否绘制投影。
pub fn shadow() -> bool {
    SHADOW.get()
}
/// 布局坐标转 GPUI 逻辑像素。
pub fn px(n: f32) -> gpui::Pixels {
    gpui::px(n * SCALE.get())
}
/// 文字缩放独立于容器。
pub fn text(n: f32) -> gpui::Pixels {
    px(n * FONT.get())
}

pub(crate) mod surface;

pub(crate) mod layout;
