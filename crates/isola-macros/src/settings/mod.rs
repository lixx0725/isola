//! 分离属性读取、字段约束和访问器生成。
mod attrs;
mod expand;
mod model;
pub(crate) use expand::expand;
