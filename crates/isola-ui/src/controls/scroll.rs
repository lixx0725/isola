//! 定高行的原生滚动容器。仅生成视口附近的行，滚动提示不占布局宽度。
use gpui::{ScrollHandle, div, prelude::*, px, rgba};
use isola_core::component::Refresh;
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};
/// 每个列表独立持有位置；静止时不申请动画帧。
#[derive(Default, Clone)]
pub struct RowScroll {
    /// 原生滚轮和触控板偏移。
    handle: ScrollHandle,
    /// 停止滚动后短暂停留。
    last: Rc<Cell<Option<Instant>>>,
    /// 鼠标移入时显示弱提示。
    hover: Rc<Cell<bool>>,
}
impl RowScroll {
    /// 新记录插入时，在查看历史的用户面前保持原行不动。
    pub fn inserted(&self, height: f32) {
        let mut p = self.handle.offset();
        if p.y < px(-1.) {
            p.y -= px(height);
            self.handle.set_offset(p);
        }
    }
    /// 只有离开第一行后才给出返回入口。
    pub fn browsing(&self) -> bool {
        self.handle.offset().y < px(-1.)
    }
    /// 返回列表顶部。
    pub fn reset(&self) {
        self.handle.set_offset(Default::default());
    }
    /// 淡出期间才连续刷新。
    pub fn refresh(&self, now: Instant) -> Refresh {
        let Some(t) = self.last.get() else {
            return Refresh::Idle;
        };
        let age = now.saturating_duration_since(t);
        if age < Duration::from_millis(650) {
            Refresh::After(Duration::from_millis(650) - age)
        } else if age < Duration::from_millis(850) {
            Refresh::Frame
        } else {
            Refresh::Idle
        }
    }
    /// 高度按逻辑像素计算，首尾预绘一行。
    pub fn rows(
        &self,
        id: &'static str,
        n: usize,
        height: f32,
        view: f32,
        now: Instant,
        row: impl Fn(usize) -> gpui::Div,
    ) -> gpui::Div {
        let total = n as f32 * height;
        let max = (total - view).max(0.);
        let offset = (-f32::from(self.handle.offset().y)).clamp(0., max);
        let first = ((offset / height) as usize).saturating_sub(1);
        let end = (((offset + view) / height).ceil() as usize + 1).min(n);
        let content =
            div()
                .relative()
                .flex_none()
                .h(px(total))
                .w_full()
                .children((first..end).map(|i| {
                    row(i)
                        .absolute()
                        .top(px(i as f32 * height))
                        .h(px(height))
                        .w_full()
                }));
        self.surface(id, view, total, now, content)
    }
    /// 长正文由 GPUI 测量真实行高，复用定高列表的滚轮、悬停和淡出策略。
    pub fn content(
        &self,
        id: &'static str,
        view: f32,
        now: Instant,
        content: gpui::Div,
    ) -> gpui::Div {
        self.surface(
            id,
            view,
            view + f32::from(self.handle.max_offset().y),
            now,
            content,
        )
    }
    /// 同一套覆盖式滚动条，不占文字宽度。
    fn surface(
        &self,
        id: &'static str,
        view: f32,
        total: f32,
        now: Instant,
        content: gpui::Div,
    ) -> gpui::Div {
        let max = (total - view).max(0.);
        let offset = (-f32::from(self.handle.offset().y)).clamp(0., max);
        let last = self.last.clone();
        let hover = self.hover.clone();
        let list = div()
            .id(id)
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.handle)
            .on_hover(move |v, w, _| {
                hover.set(*v);
                w.refresh()
            })
            .on_scroll(move |_, w, _| {
                last.set(Some(Instant::now()));
                w.refresh()
            })
            .child(content);
        let age = self
            .last
            .get()
            .map_or(1., |t| now.saturating_duration_since(t).as_secs_f32());
        let alpha =
            ((0.85 - age) / 0.2)
                .clamp(0., 1.)
                .max(if self.hover.get() { 0.56 } else { 0. });
        div()
            .relative()
            .w_full()
            .h(px(view))
            .overflow_hidden()
            .child(list)
            .when(max > 0. && alpha > 0., |el| {
                let h = (view * view / total).max(14.).min(view);
                el.child(
                    div()
                        .absolute()
                        .right(px(1.))
                        .top(px(offset / max * (view - h)))
                        .w(px(2.))
                        .h(px(h))
                        .rounded_full()
                        .bg(rgba(0xffffff75))
                        .opacity(alpha),
                )
            })
    }
}
