//! 叶属性与分组互斥。
use super::attrs::Options;
impl Options {
    /// 错误指向冲突的字段。
    pub(super) fn validate(&self, field: &syn::Ident) -> syn::Result<()> {
        let leaf = self.cli || self.title.is_some() || self.editor.is_some();
        let error = |message| syn::Error::new_spanned(field, message);
        if self.group
            && (leaf
                || self.quick
                || self.internal
                || self.no_ui
                || self.sensitive
                || !self.alias.is_empty())
        {
            return Err(error("a group cannot have leaf options"));
        }
        if self.internal && (self.quick || self.cli || !self.alias.is_empty()) {
            return Err(error("internal fields cannot have shortcuts"));
        }
        if !self.group
            && (self.title.as_ref().is_none_or(|t| t.trim().is_empty()) || self.editor.is_none())
        {
            return Err(error("expected group or title and editor"));
        }
        if !self.cli && !self.alias.is_empty() {
            return Err(error("aliases require cli"));
        }
        Ok(())
    }
}
