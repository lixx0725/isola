//! 非法属性样例。
#[derive(isola_macros::Settings)]
struct Invalid {
    #[setting(alias="a",alias="b")]
    field: bool,
}
fn main() {}
