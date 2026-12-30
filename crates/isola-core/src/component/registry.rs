//! 按注册顺序遍历内置组件。注册时确定身份，协调时对比启停边沿。
//! 设计约定：只在启停边沿分配或释放资源。布局收纳、面板关闭和临时聚焦都不能代替停用。
//! 调用 update 时可能只有业务快照发生变化，保留用户正在编辑的草稿。
use super::{Component, ComponentContext, ComponentDescriptor, ComponentId};

/// 保存注册时确定的身份，防止状态变化修改键。
struct Entry<P, T: ?Sized> {
    /// 静态描述。
    descriptor: ComponentDescriptor<P>,
    /// 具体实例或能力对象。
    instance: Box<T>,
    /// 仅已启动实例才需要释放。
    active: bool,
}
/// 泛型参数由宿主选择，例如实现紧凑展示能力的对象。
pub struct ComponentRegistry<P, T: Component<P> + ?Sized> {
    /// 小规模内置组件使用顺序表，避免每帧查表和排序。
    entries: Vec<Entry<P, T>>,
}
impl<P, T: Component<P> + ?Sized> Default for ComponentRegistry<P, T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}
impl<P, T: Component<P> + ?Sized> ComponentRegistry<P, T> {
    /// 拒绝空 ID 和重复注册，不替换已运行组件。
    pub fn register(&mut self, instance: Box<T>) -> Result<(), ComponentId> {
        let descriptor = instance.descriptor();
        if descriptor.id.0.is_empty()
            || self
                .entries
                .iter()
                .any(|e| e.descriptor.id == descriptor.id)
        {
            return Err(descriptor.id);
        }
        self.entries.push(Entry {
            descriptor,
            instance,
            active: false,
        });
        Ok(())
    }
    /// 只有真实的启停边沿执行资源操作。
    pub fn reconcile(&mut self, cx: &ComponentContext<'_, P>) {
        for entry in &mut self.entries {
            let enabled = (entry.descriptor.enabled)(cx.preferences);
            match (entry.active, enabled) {
                (false, true) => entry.instance.activate(cx),
                (true, true) => entry.instance.update(cx),
                (true, false) => entry.instance.deactivate(),
                _ => {}
            }
            entry.active = enabled;
        }
    }
    /// 布局和绘制按相同顺序遍历，不构造中间集合。
    pub fn active(&self) -> impl Iterator<Item = &T> {
        self.entries
            .iter()
            .filter(|e| e.active)
            .map(|e| e.instance.as_ref())
    }
}
impl<P, T: Component<P> + ?Sized> Drop for ComponentRegistry<P, T> {
    fn drop(&mut self) {
        for entry in self.entries.iter_mut().rev().filter(|e| e.active) {
            entry.instance.deactivate();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    type P = bool;
    use crate::{component::Refresh, services::AppServices};
    use std::{cell::RefCell, rc::Rc, time::Duration};
    /// 使用最小测试组件记录注册表实际触发的回调。
    struct Probe {
        /// 断言注册表释放后的回调顺序。
        calls: Rc<RefCell<Vec<&'static str>>>,
    }
    impl Component<P> for Probe {
        fn descriptor(&self) -> ComponentDescriptor<P> {
            ComponentDescriptor {
                id: ComponentId("probe"),
                name: "测试",
                enabled: |p| *p,
            }
        }
        fn activate(&mut self, _: &ComponentContext<'_, P>) {
            self.calls.borrow_mut().push("start")
        }
        fn update(&mut self, _: &ComponentContext<'_, P>) {
            self.calls.borrow_mut().push("update")
        }
        fn deactivate(&mut self) {
            self.calls.borrow_mut().push("stop")
        }
    }
    #[test]
    fn lifecycle_and_duplicate_identity() {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let probe = || {
            Box::new(Probe {
                calls: calls.clone(),
            })
        };
        let mut registry: ComponentRegistry<P, dyn Component<P>> = ComponentRegistry::default();
        registry.register(probe()).unwrap();
        assert_eq!(registry.register(probe()), Err(ComponentId("probe")));

        let services = AppServices::default();
        for enabled in [false, true, true, false, false, true] {
            registry.reconcile(&ComponentContext {
                preferences: &enabled,
                services: &services,
            });
            assert_eq!(registry.active().count(), usize::from(enabled));
        }
        drop(registry);
        assert_eq!(
            *calls.borrow(),
            ["start", "update", "stop", "start", "stop"]
        );
    }
    #[test]
    fn earliest_wakeup_wins() {
        let soon = Refresh::After(Duration::from_millis(15));
        let later = Refresh::After(Duration::from_secs(1));
        assert_eq!(Refresh::Idle.merge(later).merge(soon), soon);
        assert_eq!(Refresh::Frame.merge(soon), Refresh::Frame);
    }
}
