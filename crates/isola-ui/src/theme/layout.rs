//! 主岛、面板与窗口共用的逻辑像素尺寸。
use crate::motion;
/// 固定画布宽度，单位为逻辑像素。
pub const WIDTH: f32 = 576.;
/// 标准面板宽度，画布两侧另留投影。
pub(crate) const PANEL_WIDTH: f32 = 320.;
/// 主体高度，单位为逻辑像素。
pub(crate) const BAR: f32 = motion::height(0.);
/// 阴影预留空间，不影响可见主体的定位。
pub(crate) const PAD: f32 = 18.;
/// 面板与时钟的垂直间距。
pub(crate) const GAP: f32 = 6.;
/// 时钟面板高度。
pub(crate) const PANEL: f32 = 202.;
/// 天气页固定高度，切页时保持轮廓稳定。
pub(crate) const WEATHER_HEIGHT: f32 = 232.;

/// 月视图固定六周，不随月份改变高度。
pub(crate) const MONTH: f32 = 318.;
/// 画布包含顶部阴影、主体、间距及快捷面板。
pub const HEIGHT: f32 = PAD + motion::height(1.) + GAP + MONTH + 36.;
