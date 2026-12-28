//! 编译期解析设置属性，未知属性和重复属性由 darling 定位。
use darling::{FromDeriveInput, FromField};
/// 配置结构的规范路径。
#[derive(FromDeriveInput)]
#[darling(attributes(settings), supports(struct_named))]
pub(super) struct Root {
    /// 根结构无前缀。
    #[darling(default)]
    pub path: String,
}
/// 属性只负责收集参数，互斥规则由模型检查。
#[derive(FromField, Default)]
#[darling(attributes(setting), default)]
pub(super) struct Options {
    /// 递归分组。
    pub group: bool,
    /// 稳定标识。
    pub id: Option<syn::Path>,
    /// 标题。
    pub title: Option<String>,
    /// 编辑器表达式。
    pub editor: Option<syn::Expr>,
    /// 短名。
    pub alias: String,
    /// 快捷入口。
    pub quick: bool,
    /// 隐私字段。
    pub sensitive: bool,
    /// 仅内部可用。
    pub internal: bool,
    /// 排除命令行。
    pub no_cli: bool,
    /// 排除界面。
    pub no_ui: bool,
}
