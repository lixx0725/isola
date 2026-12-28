//! 叶属性与分组互斥。
use super::attrs::Options;
impl Options {
    /// 错误指向冲突的字段。
    pub(super) fn validate(&self, field: &syn::Ident) -> syn::Result<()> {
        let leaf = self.id.is_some() || self.title.is_some() || self.editor.is_some();
        let error = |message| syn::Error::new_spanned(field, message);
        if self.group
            && (leaf
                || self.quick
                || self.internal
                || self.no_cli
                || self.no_ui
                || self.sensitive
                || !self.alias.is_empty())
        {
            return Err(error("a group cannot have leaf options"));
        }
        if self.internal && (self.quick || !self.alias.is_empty()) {
            return Err(error("internal fields cannot have shortcuts"));
        }
        if !self.group
            && (self.id.as_ref().and_then(syn::Path::get_ident).is_none()
                || self.title.as_ref().is_none_or(|t| t.trim().is_empty())
                || self.editor.is_none())
        {
            return Err(error("expected group or id, title and editor"));
        }
        Ok(())
    }
}
