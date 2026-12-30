//! 生成类型安全的配置访问器。
//! 设计约定：派生器只输出字段描述与访问器。跨字段约束放在候选快照校验，避免各个入口行为不一致。
use super::attrs::{Options, Root};
use darling::{FromDeriveInput, FromField};
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, Result};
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
    let mut constants = vec![];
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
            cli,
            title,
            alias,
            editor,
            sensitive,
            quick,
            internal,

            no_ui,
        } = opts;
        let description = f
            .attrs
            .iter()
            .filter(|a| a.path().is_ident("doc"))
            .filter_map(|a| {
                if let syn::Meta::NameValue(v) = &a.meta
                    && let syn::Expr::Lit(l) = &v.value
                    && let syn::Lit::Str(s) = &l.lit
                {
                    Some(s.value().trim().to_owned())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        if group {
            groups.push(quote! {{let start=out.len(); <#ty>::collect_settings(out,move |root| &get(root).#field, move |root| &mut get_mut(root).#field); for item in &mut out[start..]{ item.groups.insert(0,#description); } }});
            continue;
        }
        let id = quote::format_ident!("{}", field.to_string().to_uppercase());
        let ui = !internal && !no_ui;
        let key = if prefix.is_empty() {
            field.to_string()
        } else {
            format!("{prefix}.{field}")
        };
        constants.push(quote!{#[doc=#title] pub const #id:isola_core::settings::SettingId=isola_core::settings::SettingId(#key);});
        let aliases: Vec<_> = alias
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        entries.push(quote!{
            isola_core::settings::Setting {
                groups:Vec::new(),id:Self::#id, key:#key,aliases:&[#(#aliases),*],description:#description,title:#title,editor:#editor,
                sensitive:#sensitive,cli:#cli,ui:#ui,quick:#quick,internal:#internal,
                read:Box::new(move |p|serde_json::to_value(&get(p).#field).expect("serializable preference")),
                changed:Box::new(move |a,b|get(a).#field!=get(b).#field),
                assign:Box::new(move |p,v|{
                    get_mut(p).#field=match v{
                        Some(value)=>serde_json::from_value::<#ty>(value).map_err(|_|isola_core::settings::Code::InvalidValue)?,
                        None=>get(&R::default()).#field.clone(),
                    };
                    Ok(())
                }),
            }
        });
    }
    if let Some(errors) = errors {
        return Err(errors);
    }
    Ok(quote! {
        impl #name {
            #(#constants)*
            /// 设计约定：组合方决定字段投影，宏不依赖宿主类型或成员访问路径。
            pub fn collect_settings<R:Default+'static>(out:&mut Vec<isola_core::settings::Setting<R>>,
                get:impl Fn(&R)->&Self+Copy+Send+Sync+'static,
                get_mut:impl Fn(&mut R)->&mut Self+Copy+Send+Sync+'static){
                #(out.push(#entries);)*
                #(#groups)*
            }
        }
    })
}
