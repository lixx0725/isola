//! 胶囊视图只消费已校验的设置和同一帧的时间。
use crate::surface;
use gpui::{FontWeight, SharedString, Task, Window, div, prelude::*, px, rgb};
use isola_core::{Preferences, time::Refresh};

/// 原生透明窗口宽度，包含阴影余量。
pub const WIDTH: f32 = 260.;
/// 包含底部投影的原生窗口高度。
pub const HEIGHT: f32 = 78.;
/// 窗口原点与胶囊顶部之间的距离。
pub const PAD: f32 = 14.;
/// 与设计稿一致的逻辑高度。
const BAR: f32 = 38.;
/// 读数不随显示精度变化而缩小。
const SIZE: f32 = 15.;
/// 运行时注入平台裁剪，渲染层不持有窗口句柄。
type Clip = fn(&Window, &[[f32; 5]]) -> bool;
/// 视图拥有唯一的定时唤醒任务。
pub struct Island {
    /// 最后一次成功加载的设置。
    prefs: Preferences,
    /// 托盘显隐与组件启停互不覆盖。
    presented: bool,
    /// 已解析的本机字体。
    font: SharedString,
    /// 按格式预留的宽度，避免逐帧测量。
    width: f32,
    /// 隐藏、禁用和精度变化时释放。
    wake: Option<Task<()>>,
    /// 上次成功裁剪的宽度与 DPI。
    region: Option<(f32, f32)>,
    /// 由平台层维护原生命中区。
    clip: Clip,
}
/// 测量十种数字，兼容比例字体；仅在字体或格式变化时运行。
fn measure(window: &Window, name: &SharedString, precise: bool) -> f32 {
    let mut font = gpui::font(name.clone());
    font.weight = FontWeight(500.);
    let mut width = if precise { 148f32 } else { 112f32 };
    for digit in '0'..='9' {
        let pair = format!("{digit}{digit}");
        let mut label = format!("{pair}:{pair}:{pair}");
        if precise {
            label.push_str(&format!(".{pair}{digit}"));
        }
        let run = gpui::TextRun {
            font: font.clone(),
            len: label.len(),
            color: rgb(0xf8f8fa).into(),
            ..Default::default()
        };
        let line = window
            .text_system()
            .shape_line(label.into(), px(SIZE), &[run], None);
        width = width.max(f32::from(line.width).ceil() + 36.);
    }
    width.min(WIDTH - 32.)
}
impl Island {
    /// 建立首帧所需的度量缓存。
    pub fn new(prefs: Preferences, clip: Clip, window: &Window, cx: &Context<Self>) -> Self {
        let font = local_font(cx, &prefs.appearance.font.family);
        let width = measure(window, &font, prefs.time.milliseconds);
        Self {
            prefs,
            font,
            width,
            presented: true,
            wake: None,
            region: None,
            clip,
        }
    }
    /// 在托盘隐藏时立即取消延迟唤醒。
    pub fn set_presented(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.presented = shown;
        self.wake = None;
        cx.notify();
    }
    /// 同一快照的重复文件事件不引发重新排版。
    pub fn apply(&mut self, next: Preferences, window: &Window, cx: &mut Context<Self>) {
        if next == self.prefs {
            return;
        }
        let changed = self.prefs.appearance != next.appearance;
        if changed {
            self.font = local_font(cx, &next.appearance.font.family);
        }
        if changed || self.prefs.time.milliseconds != next.time.milliseconds {
            self.width = measure(window, &self.font, next.time.milliseconds);
        }
        self.prefs = next;
        // 空区域可能没有呈现回调，重新启用时在请求首帧前恢复区域。
        self.clip_surface(window);
        self.wake = None;
        cx.notify();
    }
    /// Windows 区域只在几何信息改变时提交，禁用时使用空区域。
    fn clip_surface(&mut self, window: &Window) {
        let width = if self.prefs.time.enabled {
            self.width
        } else {
            0.
        };
        let key = (width, window.scale_factor());
        if self.region == Some(key) {
            return;
        }
        let boxes = [[(WIDTH - width) / 2. - 12., 0., width + 24., HEIGHT, 62.]];
        if (self.clip)(window, &boxes[..usize::from(width > 0.)]) {
            self.region = Some(key);
        }
    }
    /// 同一时刻只保留一个秒边界唤醒或一个呈现帧请求。
    fn schedule(&mut self, next: Refresh, window: &Window, cx: &mut Context<Self>) {
        match next {
            Refresh::Idle => self.wake = None,
            Refresh::Frame => window.request_animation_frame(),
            Refresh::After(delay) if self.wake.is_none() => {
                let timer = cx
                    .background_executor()
                    .timer(delay.max(std::time::Duration::from_millis(1)));
                self.wake = Some(cx.spawn(async move |this, cx| {
                    timer.await;
                    let _ = this.update(cx, |s, cx| {
                        s.wake = None;
                        cx.notify();
                    });
                }));
            }
            Refresh::After(_) => {}
        }
    }
}
impl Render for Island {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.clip_surface(window);
        let now = jiff::ZonedDateTime::now().time();
        self.schedule(
            self.prefs
                .time
                .refresh(now, self.presented && window.is_visible()),
            window,
            cx,
        );
        div()
            .relative()
            .size_full()
            .when(self.prefs.time.enabled, |root| {
                root.child(
                    div()
                        .absolute()
                        .top(px(PAD))
                        .left(px((WIDTH - self.width) / 2.))
                        .w(px(self.width))
                        .h(px(BAR))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(surface::capsule())
                        .child(
                            div()
                                .font_family(self.font.clone())
                                .font_weight(FontWeight(500.))
                                .text_size(px(SIZE))
                                .line_height(px(20.))
                                .text_color(rgb(0xf8f8fa))
                                .child(self.prefs.time.readout(now)),
                        ),
                )
            })
    }
}
/// 只查询本地已安装字体。
fn local_font(cx: &Context<Island>, requested: &str) -> gpui::SharedString {
    let names = cx.text_system().all_font_names();
    if let Some(name) = names.iter().find(|s| s.eq_ignore_ascii_case(requested)) {
        return name.to_string().into();
    }
    if requested == "Maple Mono NF CN" && names.iter().any(|s| s == "Maple Mono NF CN Medium") {
        return "Maple Mono NF CN Medium".into();
    }
    tracing::warn!(target:"time.clock","Requested font unavailable, using system font");
    ".SystemUIFont".into()
}
