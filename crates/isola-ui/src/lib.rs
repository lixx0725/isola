#![forbid(unsafe_code)]
//! 常驻时钟与分离面板。逻辑窗口固定居中，原生命中区域随可见内容变化。

mod components;
mod features;
mod island;
use features::{calendar, time::alarm};
use island::{bar, diagnostics, reminder};
use theme::{layout, surface};

mod motion;

use isola_core::reminder::{Priority, Surface};

use Page::{Alarm, Calendar, Clock, Timer as Countdown, Watch, Weather};
use gpui::{ClickEvent, MouseButton, MouseDownEvent, rgba};
use gpui::{Context, FocusHandle, FontWeight, KeyDownEvent, Task, Window, div, prelude::*, rgb};
use isola_core::config::{SettingId, Source};
use isola_core::countdown::{Draft, Timer, TimerId};
use isola_core::interaction::{Interaction, Page};
use isola_core::registry::{Preview, TIME, WIDGETS};
use isola_core::{Preferences, clock_text, until_next_second};
use motion::{FEEDBACK, Motion, SHAPE};
use std::time::{Duration, Instant};

mod theme;
use layout::*;
pub use layout::{HEIGHT, WIDTH};
/// 默认取主屏工作区高度的 7%，在底部为展开面板预留位置。
pub fn window_top(work_height: f32, p: &Preferences) -> f32 {
    (work_height * f32::from(p.island.top_percent) / 100.)
        .min((work_height - (HEIGHT - PAD) * p.island.scale).max(0.))
        - PAD * p.island.scale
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

/// 宿主提供的裁剪操作，视图不持有系统句柄。
type ClipWindow = fn(&Window, &[[f32; 5]]) -> bool;

/// 平台只报告其他窗口当前是否按下左键，不向视图暴露系统句柄。
type OutsidePress = fn(&Window) -> bool;

/// 仅提交本次修改的字段，避免覆盖并发写入。
type SavePreference = dyn Fn(SettingId, Source, &str) -> bool;

/// 宿主只注入运行时与系统偏好查询，不暴露数据库或窗口句柄。
pub struct Services {
    /// 将手动刷新交给后台工作线程。
    pub refresh_weather: Box<dyn Fn(bool)>,
    /// 本地加载的年度数据。
    pub holidays: isola_core::calendar::Holidays,
    /// 后台事件通道。
    pub client: isola_core::scheduler::Client,
    /// 当前 Windows 动画偏好。
    pub animations: fn() -> bool,
    /// 读取桌面忙碌和演示状态。
    pub quiet: fn() -> bool,
}

/// 时钟交互独立于动画。失焦、托盘隐藏和手动收起均可取消进行中的按压。
pub struct Island {
    /// 全岛共享的强调通道。
    emphasis: Option<island::effects::Emphasis>,
    /// 天气标签与时钟共享过渡模型。
    weather_tabs: motion::Tabs<2>,
    /// 刷新反馈起点。
    spinning: Option<Instant>,
    /// 最近一次预告目标和剩余秒数。
    bell_state: Option<(String, i64)>,
    /// 候选框在当前窗口内的插入点。
    ime_origin: std::rc::Rc<std::cell::Cell<gpui::Point<gpui::Pixels>>>,
    /// 光标可见性。
    caret: bool,
    /// 输入期间的低频唤醒。
    blink_task: Option<Task<()>>,
    /// 独立日历状态。
    calendar: calendar::CalendarState,
    /// 天气最近有效快照。
    weather: isola_core::weather::Forecast,
    /// 天气页签。
    weather_tab: usize,
    /// 次级视图只覆盖天气内容区。
    weather_info: Option<features::weather::Info>,
    /// 后台刷新入口。
    refresh_weather: Box<dyn Fn(bool)>,
    /// 降水趋势图当前选中的时间片。
    weather_point: Option<usize>,
    /// 悬停的预报行，临时展示具体月日。
    weather_day: Option<usize>,
    /// 过渡保留旧快照，避免数据跳变。
    weather_old: Option<isola_core::weather::Forecast>,
    /// 预报图标与降水柱过渡。
    weather_motion: Motion,
    /// 跨能力切换时的高度插值。
    month: Motion,
    /// 当前静默接管状态。
    alert: reminder::Takeover,
    /// 托盘隐私只在本次会话有效。
    private: bool,
    /// 当前轻扰策略。
    quiet: bool,
    /// 每秒至多一次的系统状态查询。
    read_quiet: fn() -> bool,
    /// 最近一次采样时刻。
    policy_at: Option<Instant>,
    /// 本机字体族。
    font: gpui::SharedString,
    /// 缓存当前窗口的文字测量器。
    text_system: std::rc::Rc<gpui::WindowTextSystem>,
    /// 当前解析后的组件和页签顺序。
    order: isola_core::registry::Layout,
    /// 常驻偏好，与聚焦状态分开保存。
    prefs: Preferences,
    /// 持久化请求。
    save: Box<SavePreference>,
    /// 写入失败提示。
    failed: bool,
    /// GPUI 键盘焦点，与时钟业务聚焦相互独立。
    focus: FocusHandle,
    /// 交互状态机。
    interaction: Interaction,
    /// 托盘是否允许显示。
    presented: bool,
    /// 面板显隐进度。
    panel: Motion,
    /// 聚焦形态进度。
    zoom: Motion,
    /// 毫秒开关与小数宽度。
    precision: Motion,
    /// 组件内部高亮透明度。
    lights: [Motion; WIDGETS.len()],
    /// 主岛只保留当前命中的组件。
    hover_target: isola_core::interaction::Hover,
    /// 下一整秒唤醒。
    wake: Option<Task<()>>,
    /// 主岛各功能共用的调度通道。
    actions: std::sync::mpsc::Sender<isola_core::scheduler::Action>,
    /// 闹钟面板状态。
    alarms: alarm::Alarms,
    /// 已由后台确认到期的单调截止点。
    completed: Option<Instant>,
    /// Windows 动画查询。
    animations: fn() -> bool,
    /// 解析后的动效偏好。
    reduced: bool,
    /// 秒表首次计次时展开分段区。
    splits: Motion,
    /// 共享的驻留状态。
    presence: isola_core::presentation::Presence,
    /// 最近一次点击对象。
    last: Option<Page>,
    /// 时长草稿。
    draft: Draft,
    /// 当前任务，包括短暂的完成状态。
    timer: Option<Timer>,
    /// 为新任务分配进程内标识。
    serial: TimerId,
    /// 快捷条独立热区，不延长完成提示。
    over_quick: bool,
    /// 快捷条延迟开合。
    preview_wait: Option<Task<()>>,
    /// 快捷条是否展开。
    preview: bool,
    /// 快捷条透明度与位移进度。
    quick: Motion,
    /// 秒表与分段记录。
    watch: isola_core::stopwatch::Stopwatch,
    /// 分段列表顶部距最新记录的行数。
    lap_offset: usize,
    /// 秒表退场时的最后一次读数。
    watch_time: Duration,
    /// 当前快捷条对应的任务。
    quick_page: Page,
    /// 面板内容和指示器动画。
    tabs: motion::Tabs<{ TIME.len() }>,
    /// 按注册位置索引的实际宽度。
    widths: [Motion; WIDGETS.len()],
    /// 退场时保留最后的文字及完成进度。
    snapshot: bar::Snapshot,
    /// 仅展开时启用的外部点击检查。
    outside: Option<Task<()>>,
    /// 原生裁剪入口。
    clip: ClipWindow,
    /// 点击其他窗口的补充判定。
    outside_press: OutsidePress,
    /// 仅在离散状态、缩放或动画起止变化时重建系统区域。
    geometry: Option<(u8, f32, f32, f32, f32)>,
    /// 一次过渡的帧间隔统计。
    frames: diagnostics::FrameStats,
}

impl Island {
    /// 输入命中与预览测量使用同一字重和字体。
    pub(crate) fn shape(&self, value: &str, size: f32) -> gpui::ShapedLine {
        let mut font = gpui::font(self.font.clone());
        font.weight = FontWeight(self.prefs.appearance.font_weight as f32);
        self.text_system.shape_line(
            value.to_owned().into(),
            theme::text(size),
            &[gpui::TextRun {
                font,
                len: value.len(),
                color: rgb(0xf5f5f7).into(),
                ..Default::default()
            }],
            None,
        )
    }
    /// 绑定可见性和失焦处理，后台窗口不申请动画帧。
    pub fn new(
        services: Services,
        prefs: Preferences,
        save: impl Fn(SettingId, Source, &str) -> bool + 'static,
        clip: ClipWindow,
        outside_press: OutsidePress,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_window_visibility(window, |this, _, _, cx| {
            this.wake = None;
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() && !this.alert.active() {
                this.close(cx);
            }
        })
        .detach();
        let events = services.client.events;
        cx.spawn(async move |view, cx| {
            while let Ok(event) = events.recv().await {
                if view.update(cx, |this, cx| this.event(event, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        theme::apply(&prefs);
        let _ = services
            .client
            .actions
            .send(isola_core::scheduler::Action::Hold(prefs.time.timer.hold()));
        Self {
            order: isola_core::registry::Layout::new(&prefs),
            ime_origin: Default::default(),
            caret: true,
            blink_task: None,
            text_system: window.text_system().clone(),
            save: Box::new(save),
            failed: false,
            font: local_font(cx, &prefs.appearance.font_family),
            weather: Default::default(),
            weather_tab: 0,
            weather_info: None,
            weather_point: None,
            weather_day: None,
            weather_old: None,
            weather_motion: Motion::new(1., FEEDBACK),
            refresh_weather: services.refresh_weather,
            calendar: calendar::CalendarState::new(services.holidays),
            month: Motion::new(0., FEEDBACK),
            alert: Default::default(),
            private: false,
            quiet: false,
            read_quiet: services.quiet,
            policy_at: None,
            focus: cx.focus_handle(),
            interaction: Interaction::default(),
            presented: true,
            clip,
            outside_press,
            geometry: None,
            panel: Motion::new(0., SHAPE),
            zoom: Motion::new(0., SHAPE),
            precision: Motion::new(
                if prefs.time.clock.milliseconds {
                    1.
                } else {
                    0.
                },
                FEEDBACK,
            ),
            lights: std::array::from_fn(|_| Motion::new(0., Duration::from_millis(100))),
            hover_target: Default::default(),
            wake: None,
            actions: services.client.actions.clone(),
            emphasis: None,
            weather_tabs: motion::Tabs::new(0),
            spinning: None,
            bell_state: None,
            alarms: alarm::Alarms::new(services.client.actions),
            completed: None,
            reduced: prefs.motion.reduced((services.animations)()),
            animations: services.animations,
            splits: Motion::new(0., Duration::from_millis(220)),
            presence: Default::default(),
            last: None,
            draft: Draft::new(prefs.time.timer.last_seconds),
            timer: None,
            serial: TimerId::default(),
            over_quick: false,
            preview_wait: None,
            preview: false,
            quick: Motion::new(0., FEEDBACK),
            watch: Default::default(),
            lap_offset: 0,
            watch_time: Duration::ZERO,
            quick_page: Countdown,
            tabs: motion::Tabs::new(Clock.index()),
            widths: std::array::from_fn(|i| {
                Motion::new(
                    if WIDGETS[i].page == Calendar
                        && prefs.calendar.enabled
                        && prefs.calendar.visible
                    {
                        motion::date_width(0.)
                    } else if WIDGETS[i].page == Clock
                        && prefs.time.enabled
                        && prefs.time.clock.visible
                    {
                        motion::widths(prefs.time.clock.milliseconds, false, false, None)[0]
                            - if prefs.calendar.visible { 14. } else { 0. }
                    } else {
                        0.
                    },
                    SHAPE,
                )
            }),
            snapshot: bar::Snapshot::default(),
            outside: None,
            frames: diagnostics::FrameStats::default(),
            prefs,
        }
    }

    /// 隐藏时立即停止高频刷新并关闭详情，恢复时保留聚焦意图。
    pub fn set_presented(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.presented = visible;
        self.policy_at = None;
        if !visible {
            self.wake = None;
            self.close(cx);
            self.panel = Motion::new(0., SHAPE);
        }
        cx.notify();
    }
}
use crate::theme::px;
