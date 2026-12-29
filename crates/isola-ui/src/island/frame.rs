//! 帧调度与原生命中区域。只处理当前可见状态，不推进业务任务。
use crate::*;
impl Island {
    /// 仅过渡、可见毫秒和运行中的进度环需要连续帧。
    pub(crate) fn schedule(
        &mut self,
        frame: Instant,
        time: jiff::civil::Time,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let moving = [
            &self.panel,
            &self.weather_motion,
            &self.month,
            &self.zoom,
            &self.precision,
            &self.quick,
            &self.splits,
        ]
        .into_iter()
        .chain(&self.widths)
        .chain(&self.lights)
        .any(|m| m.running(frame))
            || self.tabs.running(frame)
            || self.weather_tabs.running(frame)
            || self
                .spinning
                .is_some_and(|s| frame.saturating_duration_since(s) < Duration::from_millis(600))
            || (!self.reduced
                && (self.calendar.glow(frame).is_some()
                    || self.calendar.turn.running(frame)
                    || self.calendar.pulse.running(frame)));
        if !self.presented || !window.is_visible() {
            self.wake = None;
            self.frames = Default::default();
            return;
        }
        self.frames.observe(frame, moving);
        if self.alert.blend.running(frame)
            || self.emphasis.as_ref().is_some_and(|a| a.running(frame))
            || (self.alert.sweeping(frame) && self.alarm_motion())
        {
            self.wake = None;
            window.request_animation_frame();
            return;
        }
        if self.alert.active() {
            if self.wake.is_none() {
                let wait = cx.background_executor().timer(Duration::from_millis(1000));
                self.wake = Some(cx.spawn(async move |view, cx| {
                    wait.await;
                    let _ = view.update(cx, |this, cx| {
                        this.wake = None;
                        cx.notify();
                    });
                }));
            }
            return;
        }
        let ms = self.prefs.time.clock.milliseconds
            && (self.clock_visible()
                || self.interaction.expanded && self.interaction.page == Clock)
            && (matches!(self.interaction.focus, None | Some(Clock))
                || (self.interaction.expanded && self.interaction.page == Clock));
        // 其他组件聚焦时，隐藏的进度环无须按帧刷新，截止点仍需准时唤醒。
        let hold = self.prefs.time.timer.hold();
        let wait = self.timer.and_then(|t| {
            let visible = matches!(self.interaction.focus, None | Some(Countdown))
                || (self.interaction.expanded && self.interaction.page == Countdown);
            if self.reduced && !t.paused() && t.elapsed_since_end(frame).is_none() {
                return Some(
                    t.remaining(frame)
                        - Duration::from_secs(t.seconds(frame).saturating_sub(1) as u64),
                );
            }
            if visible || t.paused() {
                return t.refresh_with_hold(frame, hold);
            }
            match t.elapsed_since_end(frame) {
                None => Some(t.remaining(frame)),
                Some(age) if age >= hold => None,
                Some(age) if age >= (hold - Duration::from_millis(220)) => Some(Duration::ZERO),
                Some(age) => t
                    .refresh_with_hold(frame, hold)
                    .map(|d| d.min((hold - Duration::from_millis(220)) - age)),
            }
        });
        let ticking = self.watch.running()
            && (matches!(self.interaction.focus, None | Some(Watch))
                || (self.interaction.expanded && self.interaction.page == Watch));
        if moving || ms || ticking || wait == Some(Duration::ZERO) {
            self.wake = None;
            window.request_animation_frame();
        } else if self.wake.is_none() {
            let wall = until_next_second(time);
            let timer = cx
                .background_executor()
                .timer(wait.map_or(wall, |delay| delay.min(wall)));
            self.wake = Some(cx.spawn(async move |view, cx| {
                timer.await;
                let _ = view.update(cx, |this, cx| {
                    this.wake = None;
                    cx.notify();
                });
            }));
        }
    }
    /// 形态切换期间一次性预留最大宽度，避免按帧修改原生区域。
    pub(crate) fn sync_region(&mut self, window: &Window, frame: Instant, width: f32) {
        let mode = if self.alert.active() {
            0
        } else if self.interaction.expanded || self.panel.running(frame) {
            2
        } else if self.preview || self.quick.running(frame) {
            1
        } else {
            0
        };
        let empty = width <= 0. && mode == 0 && !self.widths.iter().any(|m| m.running(frame));
        let width = if self.alert.blend.running(frame)
            || self.emphasis.as_ref().is_some_and(|a| a.running(frame))
            || self.widths.iter().any(|m| m.running(frame))
        {
            534.
        } else {
            width
        } + 2. * PAD;
        let (qw, qh) = self.preview_size();
        let detail_height = if self.month.running(frame) || self.interaction.page == Calendar {
            MONTH
        } else if self.interaction.page == Weather {
            WEATHER_HEIGHT
        } else {
            PANEL
        };
        let key = (
            mode,
            width,
            window.scale_factor(),
            qw,
            if mode == 2 { detail_height } else { qh },
        );
        if self.geometry == Some(key) {
            return;
        }
        let (w, h) = if mode == 2 {
            (PANEL_WIDTH + 48., detail_height + 54.)
        } else {
            (qw + 40., qh + 50.)
        };
        let mut boxes = [
            [
                (WIDTH - width) / 2.,
                0.,
                width,
                PAD + motion::height(1.) + if mode == 0 { 24. } else { 4. },
                56.,
            ],
            [(WIDTH - w) / 2., PAD + BAR + GAP - 12., w, h, 56.],
        ];
        for n in boxes.iter_mut().flatten() {
            *n *= theme::scale();
        }
        if (self.clip)(
            window,
            &boxes[..if empty {
                0
            } else if mode == 0 {
                1
            } else {
                2
            }],
        ) {
            self.geometry = Some(key)
        }
    }
}
