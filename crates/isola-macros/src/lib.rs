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

/// 为小写枚举生成选择列表，复杂结构需显式设计专用编辑器。
#[proc_macro_derive(SettingValue)]
pub fn setting_value(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = input.ident;
    let syn::Data::Enum(data) = input.data else {
        return Error::new_spanned(name, "expected enum")
            .into_compile_error()
            .into();
    };
    let mut values = Vec::new();
    for variant in data.variants {
        let key = variant.ident.to_string().to_lowercase();
        let number = match variant.fields {
            syn::Fields::Unit => false,
            syn::Fields::Unnamed(fields)
                if fields.unnamed.len() == 1
                    && matches!(&fields.unnamed[0].ty,syn::Type::Path(p) if p.path.is_ident("usize")) =>
            {
                true
            }
            _ => {
                return Error::new_spanned(variant.ident, "expected unit or (usize)")
                    .into_compile_error()
                    .into();
            }
        };
        let label = variant
            .attrs
            .iter()
            .find_map(|a| {
                if a.path().is_ident("doc")
                    && let syn::Meta::NameValue(v) = &a.meta
                    && let syn::Expr::Lit(l) = &v.value
                    && let syn::Lit::Str(s) = &l.lit
                {
                    Some(s.value().trim().to_owned())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| key.clone());
        values.push(quote::quote! {crate::config::Variant{name:#key,label:#label,number:#number}});
    }
    quote::quote! {impl #name {
        /// 与枚举声明顺序一致的选项。
        pub const OPTIONS:&'static [crate::config::Variant]=&[#(#values),*];
    }}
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
