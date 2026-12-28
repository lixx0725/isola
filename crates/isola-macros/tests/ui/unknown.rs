//! 非法属性样例。
#[derive(isola_macros::Settings)]
struct Invalid {
    #[setting(unkn)]
    field: bool,
}
fn main() {}
