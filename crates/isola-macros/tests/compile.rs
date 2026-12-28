//! 验证错误属性无法进入运行时。
#[test]
fn invalid_fields() {
    trybuild::TestCases::new().compile_fail("tests/ui/*.rs");
}
