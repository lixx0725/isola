//! 非法属性样例。
#[derive(isola_macros::Settings)]
struct Invalid {
    #[setting(group,quick)]
    field: bool,
}
fn main() {}
