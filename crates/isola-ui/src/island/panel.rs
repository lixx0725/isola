//! 固定外框与页脚，仅让内容区移动。退出中的页面不能接受输入。
use crate::*;
use gpui::Div;

/// 底栏去掉对称内边距后由所有页签均分。
const STRIP: f32 = PANEL_WIDTH - 34.;
impl Island {
    /// 关闭入口不取消运行中的任务。
    pub(crate) fn visible_tabs(&self) -> impl Iterator<Item = Page> + '_ {
        let t = &self.prefs.time;
        self.order.tabs.iter().copied().filter(move |p| match p {
            Clock => t.enabled,
            Alarm => {
                t.enabled && t.alarm.enabled || self.alarms.count > 0 || self.alarms.edit.is_some()
            }
            Countdown => t.enabled && t.timer.enabled || self.timer.is_some(),
            Watch => t.enabled && t.watch.enabled || self.watch.active(),
            Calendar | Weather => false,
        })
    }
    /// 日期入口与数据查询相互独立。
    pub(crate) fn calendar_visible(&self) -> bool {
        self.prefs.calendar.enabled && self.prefs.calendar.visible
    }
    /// 只控制常驻读数。
    pub(crate) fn clock_visible(&self) -> bool {
        self.prefs.time.enabled && self.prefs.time.clock.visible
    }
    /// 活动与暂停任务均允许聚焦。
    pub(crate) fn active(&self, page: Page, now: Instant) -> bool {
        match page {
            Weather => self.weather_visible(),
            Calendar => self.calendar_visible(),
            Clock => true,
            Alarm => self.alarms.count > 0,
            Countdown => self.timer.is_some_and(|t| !t.remaining(now).is_zero()),
            Watch => self.watch.active(),
        }
    }
    /// 一个连续移动的指示器，位于相邻标签之间时略微拉长。
    pub(crate) fn footer(&self, now: Instant, cx: &mut Context<Self>) -> Div {
        let weather = self.interaction.page == Weather;
        let count = if weather {
            2
        } else {
            self.visible_tabs().count()
        };
        let tab_width = STRIP / count.max(1) as f32;
        let x = if weather {
            self.weather_tabs.indicator.sample(now)
        } else {
            self.tabs.indicator.sample(now)
        };
        let line = 20. + 8. * (x * std::f32::consts::PI).sin().abs();
        div()
            .absolute()
            .left(px(17.))
            .bottom(px(7.))
            .flex()
            .items_center()
            .w(px(STRIP))
            .h(px(32.))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(px(STRIP))
                    .h(px(1.))
                    .bg(rgb(0x242426)),
            )
            .children((0..count).map(|index| {
                let (target, title, key, t) = if weather {
                    (
                        Weather,
                        ["实况", "预报"][index],
                        ["current", "outlook"][index],
                        self.weather_tabs.tint[index].sample(now),
                    )
                } else {
                    let target = self.visible_tabs().nth(index).expect("visible tab");
                    let w = target.widget();
                    (
                        target,
                        w.title,
                        w.key,
                        self.tabs.tint[target.index()].sample(now),
                    )
                };
                let shade = (151. + 95. * t) as u32;
                div()
                    .id(key)
                    .flex()
                    .justify_center()
                    .items_center()
                    .cursor_pointer()
                    .w(px(tab_width))
                    .h(px(28.))
                    .rounded(px(9.))
                    .text_size(crate::theme::text(12.))
                    .text_color(rgb(shade * 0x010101 + 2))
                    .hover(|s| s.bg(rgba(0xffffff0d)))
                    .active(|s| s.opacity(0.7))
                    .child(title)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if weather {
                            this.weather_info = None;
                            this.weather_tab = index;
                            this.weather_point = None;
                            this.weather_day = None;
                            cx.notify();
                        } else if this.interaction.page != target {
                            this.interaction.page = target;
                            this.draft.selected = None;
                            cx.notify();
                        }
                    }))
            }))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(px((x + 0.5) * tab_width - line / 2.))
                    .w(px(line))
                    .h(px(1.5))
                    .rounded_full()
                    .bg(rgb(0xf5f5f7)),
            )
            .when(self.failed, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(-16.))
                        .right_0()
                        .text_size(crate::theme::text(10.))
                        .text_color(rgb(0xffac78))
                        .child("设置未保存"),
                )
            })
    }
    /// 先绘制退场页，遮挡其热区，再绘制目标页。页签始终可连续点击。
    pub(crate) fn pages(
        &self,
        now: Instant,
        local: &jiff::ZonedDateTime,
        precision: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let current = self.interaction.page;
        if current == Weather {
            return self.weather_face(cx);
        }
        if current == Calendar {
            return div().size_full().child(self.calendar_face(cx));
        }
        if current == Alarm && self.alarms.edit.is_some() {
            return self.edit_alarm(cx);
        }
        let mut body = div()
            .relative()
            .w(px(PANEL_WIDTH))
            .h(px(PANEL - 39.))
            .overflow_hidden();
        for page in TIME
            .iter()
            .map(|w| w.page)
            .filter(|p| *p != current)
            .chain([current])
        {
            let i = page.index();
            let alpha = self.tabs.opacity[i].sample(now);
            if alpha <= 0. {
                continue;
            }
            let face = match page {
                Calendar | Weather => continue,
                Clock => self.face(local, precision, cx).into_any_element(),
                Countdown => self.timer_face(now, cx).into_any_element(),
                Watch => self.watch_face(now, cx).into_any_element(),
                Alarm => self.alarm_face(cx).into_any_element(),
            };
            body = body.child(
                div()
                    .id(("page", i))
                    .absolute()
                    .left(px(self.tabs.offset[i].sample(now)))
                    .top_0()
                    .w(px(PANEL_WIDTH))
                    .h(px(PANEL))
                    .opacity(alpha)
                    .child(face)
                    .when(page != current, |d| {
                        d.child(div().absolute().left_0().top_0().size_full().occlude())
                    }),
            );
        }
        div()
            .relative()
            .size_full()
            .child(body)
            .child(self.footer(now, cx))
    }
}
