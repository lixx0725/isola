//! 非法属性样例。
#[derive(isola_macros::Settings)]
struct Invalid {
    #[setting(title="字段")]
    field: bool,
}
fn main() {}
