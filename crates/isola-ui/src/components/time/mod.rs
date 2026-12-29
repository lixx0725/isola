//! 常驻时间只订阅精度配置，系统时钟不随组件退出。
mod compact;
use isola_core::{
    component::{Component, ComponentContext, ComponentDescriptor, ComponentId},
    features::time::Readout,
};

/// 仅保存当前显示模型，窗口与任务由外壳管理。
#[derive(Default)]
pub(super) struct TimeComponent {
    /// 组件本地的显示精度。
    readout: Readout,
}
impl Component for TimeComponent {
    fn descriptor(&self) -> ComponentDescriptor {
        ComponentDescriptor {
            id: ComponentId("time"),
            name: "时间",
            enabled: |p| p.time.enabled,
        }
    }
    fn activate(&mut self, cx: &ComponentContext<'_>) {
        self.update(cx)
    }
    fn update(&mut self, cx: &ComponentContext<'_>) {
        self.readout.milliseconds = cx.preferences.time.milliseconds;
    }
    fn deactivate(&mut self) {
        self.readout = Readout::default();
    }
}
