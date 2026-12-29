//! 枚举参数默认值不能超出声明范围。
#[derive(isola_macros::SettingValue)]
enum Invalid {
    #[setting(min=1,max=5,default=6)]
    On(usize),
}
fn main() {}
