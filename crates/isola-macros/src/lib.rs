//! 编译期生成配置字段的静态描述和访问器，不读文件、不依赖 UI。
//! 预留设计：设置窗口可复用与 CLI 相同的注册信息。不要在宏中生成布局、执行 I/O 或启停任务。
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

/// 必须同时声明三项，避免默认值无意间落在范围之外。
#[derive(darling::FromVariant)]
#[darling(attributes(setting))]
struct Bounds {
    /// 参数下限。
    min: usize,
    /// 参数上限。
    max: usize,
    /// 选中枚举项时的初始参数。
    default: usize,
}
/// 为小写枚举生成选择列表，复杂结构需显式设计专用编辑器。
#[proc_macro_derive(SettingValue, attributes(setting))]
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
        let number = match &variant.fields {
            syn::Fields::Unit if !variant.attrs.iter().any(|a| a.path().is_ident("setting")) => {
                quote::quote!(None)
            }
            syn::Fields::Unnamed(fields)
                if fields.unnamed.len() == 1
                    && matches!(&fields.unnamed[0].ty,syn::Type::Path(p) if p.path.is_ident("usize")) =>
            {
                use darling::FromVariant;
                let Bounds { min, max, default } = match Bounds::from_variant(&variant) {
                    Ok(b) => b,
                    Err(e) => return e.write_errors().into(),
                };
                if !(min..=max).contains(&default) {
                    return Error::new_spanned(variant.ident, "default must be within min..=max")
                        .into_compile_error()
                        .into();
                }
                quote::quote!(Some(::isola_core::settings::NumberSpec{min:#min,max:#max,default:#default}))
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
        values.push(
            quote::quote! {::isola_core::settings::Variant{name:#key,label:#label,number:#number}},
        );
    }
    quote::quote! {impl #name {
        /// 与枚举声明顺序一致的选项。
        pub const OPTIONS:&'static [::isola_core::settings::Variant]=&[#(#values),*];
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
