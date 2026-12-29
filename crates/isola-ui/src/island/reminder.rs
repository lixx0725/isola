//! 静默接管只覆盖主岛，保留详情草稿和有效聚焦。动画绝不负责确认提醒。
use crate::*;
use isola_core::{
    policy::Privacy,
    reminder::{Alert, Policy, Response, Surface, Token},
    scheduler::Action,
};

/// 接管状态保留末帧内容以支持反向过渡。
pub(crate) struct Takeover {
    /// 紧凑阶段允许恢复原页面。
    pub compact: bool,
    /// 本次会话内记录各闹钟最近未处理日期。
    pub missed: Vec<(isola_core::alarm::AlarmId, jiff::civil::Date)>,
    /// 当前或退场中的提醒。
    front: Option<Alert>,
    /// 等待处理的数量，包含当前项。
    count: usize,
    /// 防止重复提交。
    busy: bool,
    /// 数据库失败时允许用户重试。
    failed: bool,
    /// 首次获得主体的单调时刻。
    start: Instant,
    /// 宽高与内容共用的过渡曲线。
    pub blend: Motion,
}
impl Default for Takeover {
    fn default() -> Self {
        Self {
            compact: false,
            missed: vec![],
            front: None,
            count: 0,
            busy: false,
            failed: false,
            start: Instant::now(),
            blend: Motion::new(0., SHAPE),
        }
    }
}
impl Takeover {
    /// 退场仅保留绘制，不再接受操作。
    pub fn active(&self) -> bool {
        self.count > 0 && !self.compact
    }
    /// 操作失败时保留实际事件，直到下一次确认成功。
    pub fn stage(&mut self, key: Token, compact: bool) {
        if self.front.as_ref().is_some_and(|a| a.token == key) && self.count > 0 {
            self.compact = compact;
            self.blend
                .target(if compact { 0. } else { 1. }, Instant::now());
        }
    }
    /// 事务失败时解锁操作。
    pub fn failed(&mut self) {
        self.busy = false;
        self.failed = true;
    }
    /// 队尾变化不影响当前提醒。
    pub fn is_new(&self, queue: &[Alert]) -> bool {
        queue
            .first()
            .is_some_and(|a| self.front.as_ref().is_none_or(|b| b.token != a.token))
    }
    /// 相同队首刷新不重播动画。多个同刻提醒依次独立处理。
    pub fn replace(&mut self, alerts: Vec<Alert>) {
        self.count = alerts.len();
        if self.count == 0 {
            self.compact = false;
        }
        self.busy = false;
        self.failed = false;
        if let Some(first) = alerts.into_iter().next() {
            if self.front.as_ref().map(|a| a.token) != Some(first.token) {
                self.compact = false;
                self.missed.retain(|(id, _)| *id != first.alarm);
                self.start = Instant::now()
            }
            self.front = Some(first);
        }
        self.blend
            .target(if self.active() { 1. } else { 0. }, Instant::now());
    }
    /// 三圈后只保留静态轮廓，静止时不持续申请帧。
    pub fn sweeping(&self, now: Instant) -> bool {
        self.active() && now.duration_since(self.start) < motion::SWEEP
    }
}
impl Island {
    /// 托盘临时隐私优先，重启自动恢复配置。编辑中的原文始终由用户主动查看。
    pub fn toggle_privacy(&mut self, cx: &mut Context<Self>) -> bool {
        self.private = !self.private;
        self.alarms.sampled = None;
        self.hide_preview();
        cx.notify();
        self.private
    }
    /// 演示或临时隐私模式下不生成标签预览。
    pub(crate) fn privacy(&self) -> Privacy {
        if self.private || self.quiet {
            Privacy::Strict
        } else {
            self.prefs.privacy
        }
    }
    /// 统一判断区域优先级。主动聚焦不阻挡重要提醒。
    pub(crate) fn allows(&self, surface: Surface) -> bool {
        Policy {
            visible: self.presented,
            takeover: self.alert.active(),
            occupied: self.interaction.expanded,
            quiet: self.quiet,
        }
        .allows(surface)
    }
    /// 操作始终绑定点击时看到的那一次提醒，提交成功后由事件更新界面。
    fn respond(&mut self, key: Token, response: Response, cx: &mut Context<Self>) {
        if self.alert.busy
            || self.alert.count == 0
            || self.alert.front.as_ref().map(|a| a.token) != Some(key)
        {
            return;
        }
        self.alert.busy = true;
        if self.actions.send(Action::Respond(key, response)).is_err() {
            self.alert.failed();
        }
        cx.notify()
    }
    /// 紧凑阶段仍绑定原发生凭据。
    pub(crate) fn marker_controls(&self, cx: &mut Context<Self>) -> gpui::Div {
        let Some(item) = &self.alert.front else {
            return div();
        };
        let key = item.token;
        div()
            .flex()
            .items_center()
            .gap(px(9.))
            .child(surface::bell(0.))
            .child(if self.alert.failed {
                "请重试".into()
            } else {
                item.time.clone()
            })
            .child(
                components::button("later", "稍后", false)
                    .on_click(cx.listener(move |s, _, _, cx| s.respond(key, Response::Snooze, cx))),
            )
            .child(
                components::button("dismiss", "停止", true)
                    .on_click(cx.listener(move |s, _, _, cx| s.respond(key, Response::Stop, cx))),
            )
    }
    /// 关闭摇铃时同时关闭边缘动画。
    pub(crate) fn alarm_motion(&self) -> bool {
        self.effects_allowed() && self.prefs.time.alarm.motion != isola_core::reminder::Effect::Off
    }
    /// 主体和边缘共用一条时间轴，减少动态效果时只画静态轮廓。
    pub(crate) fn alert_face(&self, now: Instant, blend: f32, cx: &mut Context<Self>) -> gpui::Div {
        let Some(item) = self.alert.front.as_ref() else {
            return div();
        };
        let key = item.token;
        let (sweep, pulse) = motion::reminder_phase(
            now.duration_since(self.alert.start),
            !self.alarm_motion() || !self.alert.sweeping(now),
        );
        let label = self.privacy().label(&item.label);
        let title = if self.alert.failed {
            "操作失败，请重试"
        } else if label.is_empty() {
            "闹钟"
        } else {
            label
        };
        let count = self.alert.count;
        let control = |id, title, action, accent, cx: &mut Context<Self>| {
            components::button(id, title, accent)
                .px(px(10.))
                .h(px(26.))
                .on_click(cx.listener(move |this, _, _, cx| this.respond(key, action, cx)))
        };
        div()
            .absolute()
            .left_0()
            .top_0()
            .size_full()
            .opacity(blend)
            .when(self.allows(Surface::Indicator), |d| {
                d.child(surface::progress(
                    1.,
                    0xffaf4500 | (pulse * 255.) as u32,
                    1.5,
                ))
            })
            .when_some(sweep, |mut d, position| {
                for i in 0..8 {
                    d = d.child(surface::arc(
                        position - 0.24 + i as f32 * 0.03,
                        0.031,
                        0xffba5700 | (36 + i * 29),
                        1.9,
                    ));
                }
                d
            })
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .px(px(13.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .opacity(((blend - 0.42) / 0.58).clamp(0., 1.))
                    .child(
                        self.accent(Alarm, now)
                            .child(surface::bell(self.feedback(Alarm, now).2)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(crate::theme::text(15.))
                            .child(item.time.clone()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_color(rgb(0xc4c4ca))
                            .text_size(crate::theme::text(11.))
                            .child(title.to_owned()),
                    )
                    .when(count > 1, |d| {
                        d.child(
                            div()
                                .text_size(crate::theme::text(10.))
                                .text_color(rgb(0xffba57))
                                .child(format!("+{}", count - 1)),
                        )
                    })
                    .child(control("snooze", "稍后", Response::Snooze, false, cx))
                    .child(control("stop-alarm", "停止", Response::Stop, true, cx)),
            )
            .when(
                self.alert.busy || blend < 0.85 || !self.alert.active(),
                |d| d.child(div().absolute().left_0().top_0().size_full().occlude()),
            )
    }
}
