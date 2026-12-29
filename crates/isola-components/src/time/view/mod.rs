//! 常驻时间只订阅精度配置，系统时钟不随组件退出。
use super::Readout;
use super::Time;
mod compact;
use isola_core::component::{Component, ComponentContext, ComponentDescriptor, ComponentId};

/// 仅保存当前显示模型，窗口与任务由外壳管理。
pub(crate) struct TimeComponent {
    /// 组件本地的显示精度。
    readout: Readout,
    /// 只发送快捷意图，不持有宿主配置锁。
    toggle: std::rc::Rc<dyn Fn()>,
}
mod panel;
impl TimeComponent {
    /// 保存命令回调，后续读数由激活时的配置快照决定。
    pub(crate) fn new(toggle: impl Fn() + 'static) -> Self {
        Self {
            readout: Readout::default(),
            toggle: std::rc::Rc::new(toggle),
        }
    }
}
impl<P: AsRef<Time>> Component<P> for TimeComponent {
    fn descriptor(&self) -> ComponentDescriptor<P> {
        ComponentDescriptor {
            id: ComponentId("time"),
            name: "时间",
            enabled: |p| p.as_ref().enabled,
        }
    }
    fn activate(&mut self, cx: &ComponentContext<'_, P>) {
        self.update(cx)
    }
    fn update(&mut self, cx: &ComponentContext<'_, P>) {
        self.readout.milliseconds = cx.preferences.as_ref().milliseconds;
    }
    fn deactivate(&mut self) {
        self.readout = Readout::default();
    }
}

impl<P: AsRef<Time>> isola_ui::components::View<P> for TimeComponent {
    fn compact(&self) -> Option<&dyn isola_ui::components::Compact> {
        Some(self)
    }
    fn panel(&self) -> Option<&dyn isola_ui::components::Panel> {
        Some(self)
    }
}
