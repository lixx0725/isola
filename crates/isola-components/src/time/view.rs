//! 常驻时间只订阅精度配置，系统时钟不随组件退出。
use super::Readout;
use crate::Preferences;
#[path = "compact.rs"]
mod compact;
use isola_core::component::{Component, ComponentContext, ComponentDescriptor, ComponentId};

/// 仅保存当前显示模型，窗口与任务由外壳管理。
pub(crate) struct TimeComponent {
    /// 组件本地的显示精度。
    readout: Readout,
    /// 只发送快捷意图，不持有宿主配置锁。
    toggle: std::rc::Rc<dyn Fn()>,
}
#[path = "panel.rs"]
mod panel;
impl TimeComponent {
    pub(crate) fn new(toggle: impl Fn() + 'static) -> Self {
        Self {
            readout: Readout::default(),
            toggle: std::rc::Rc::new(toggle),
        }
    }
}
impl Component<Preferences> for TimeComponent {
    fn descriptor(&self) -> ComponentDescriptor<Preferences> {
        ComponentDescriptor {
            id: ComponentId("time"),
            name: "时间",
            enabled: |p| p.time.enabled,
        }
    }
    fn activate(&mut self, cx: &ComponentContext<'_, Preferences>) {
        self.update(cx)
    }
    fn update(&mut self, cx: &ComponentContext<'_, Preferences>) {
        self.readout.milliseconds = cx.preferences.time.milliseconds;
    }
    fn deactivate(&mut self) {
        self.readout = Readout::default();
    }
}
