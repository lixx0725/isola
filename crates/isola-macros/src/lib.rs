//! 编译期生成配置字段的静态描述和访问器，不读文件、不依赖 UI。
#![forbid(unsafe_code)]
use proc_macro::TokenStream;
mod settings;
use settings::expand;
use syn::{DeriveInput, Error, parse_macro_input};
/// 从具名字段派生设置项。子分组由根结构显式组合。
#[proc_macro_derive(Settings, attributes(setting, settings))]
pub fn settings(input: TokenStream) -> TokenStream {
    expand(parse_macro_input!(input as DeriveInput))
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_ambiguous_fields() {
        for input in [
            "enum E { A }",
            "struct S(bool);",
            "struct S { a: bool }",
            "struct S { #[setting(group,quick)] child: Child }",
            "struct S { #[setting(internal,alias=\"x\")] v: bool }",
            "struct S { #[setting(typo)] field: bool }",
        ] {
            assert!(expand(syn::parse_str(input).unwrap()).is_err());
        }
    }
}
