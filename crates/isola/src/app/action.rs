//! 用户意图在写锁内转成字段变更，调用者只在成功后更新界面。
use crate::config;
use isola_components::{
    Preferences,
    config::{Edit, Source},
};
use std::path::Path;

/// 不依赖操作来源的应用指令。
pub(crate) enum Action {
    /// 提交来自指定入口的设置草稿。
    Apply(Source, Vec<Edit>),
    /// 以锁内的最新值为准，避免两个快速点击互相覆盖。
    #[cfg(any(windows, test))]
    ToggleMilliseconds,
}
impl Action {
    /// 写入失败不发布成功事件。
    pub(crate) fn dispatch(self, path: &Path) -> Result<Preferences, config::Error> {
        match self {
            Self::Apply(source, edits) => config::commit(path, source, |_| edits),
            #[cfg(any(windows, test))]
            Self::ToggleMilliseconds => config::commit(path, Source::Quick, |p| {
                vec![Edit {
                    id: isola_components::time::Time::MILLISECONDS,
                    value: Some((!p.time.milliseconds).into()),
                }]
            }),
        }
    }
}
