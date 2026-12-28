//! 生成类型安全的配置访问器。
use super::attrs::{Options, Root};
use darling::{FromDeriveInput, FromField};
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, Ident, Result};
/// 只允许显式登记的叶字段或分组，避免新增字段意外进入 CLI。
pub(crate) fn expand(input: DeriveInput) -> Result<Tokens> {
    let prefix = Root::from_derive_input(&input).map_err(Error::from)?.path;
    let name = input.ident;
    let Data::Struct(data) = input.data else {
        return Err(Error::new_spanned(name, "Settings requires a struct"));
    };
    let Fields::Named(fields) = data.fields else {
        return Err(Error::new_spanned(name, "Settings requires named fields"));
    };
    let access = if prefix.is_empty() {
        vec![]
    } else {
        prefix
            .split('.')
            .map(syn::parse_str::<Ident>)
            .collect::<Result<Vec<_>>>()?
    };
    let mut entries = vec![];
    let mut groups = vec![];
    // 同一次构建报告所有错误字段，减少来回修改。
    let mut errors: Option<Error> = None;
    for f in fields.named {
        let field = f.ident.as_ref().expect("named field");
        let opts = match Options::from_field(&f)
            .map_err(Error::from)
            .and_then(|options| {
                options.validate(field)?;
                Ok(options)
            }) {
            Ok(options) => options,
            Err(error) => {
                if let Some(all) = &mut errors {
                    all.combine(error);
                } else {
                    errors = Some(error);
                }
                continue;
            }
        };
        let ty = f.ty;
        let Options {
            group,
            id,
            title,
            alias,
            editor,
            sensitive,
            quick,
            internal,
            no_cli,
            no_ui,
        } = opts;
        if group {
            groups.push(quote! {<#ty>::collect_settings(out);});
            continue;
        }
        let cli = !internal && !no_cli;
        let ui = !internal && !no_ui;
        let key = if prefix.is_empty() {
            field.to_string()
        } else {
            format!("{prefix}.{field}")
        };
        entries.push(quote!{
            crate::config::Setting {
                id:crate::config::SettingId::#id, key:#key,alias:#alias,title:#title,editor:#editor,
                sensitive:#sensitive,cli:#cli,ui:#ui,quick:#quick,internal:#internal,
                read:|p|serde_json::to_value(&p.#(#access.)*#field).expect("serializable preference"),
                changed:|a,b|a.#(#access.)*#field!=b.#(#access.)*#field,
                assign:|p,v|{
                    p.#(#access.)*#field=match v{
                        Some(value)=>serde_json::from_value::<#ty>(value).map_err(|_|crate::config::Code::InvalidValue)?,
                        None=>crate::Preferences::default().#(#access.)*#field,
                    };
                    Ok(())
                },
            }
        });
    }
    if let Some(errors) = errors {
        return Err(errors);
    }
    Ok(quote! {
        impl #name {
            pub(crate) fn collect_settings(out:&mut Vec<crate::config::Setting>){
                #(out.push(#entries);)*
                #(#groups)*
            }
        }
    })
}
