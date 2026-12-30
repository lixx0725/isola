//! 设置描述和输入契约。根快照类型由注册调用方指定。
//! 设计约定：字段身份同时用于命令行、设置草稿和错误定位。改显示标题时保持持久键不变。
use serde_json::Value;
/// 程序内部的稳定标识，不按枚举顺序序列化。
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct SettingId(pub &'static str);
/// CLI 与窗口共用的输入类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editor {
    /// 布尔值。
    Toggle,
    /// UTF-8 文本。
    Text,
    /// 有序字符串列表。
    List,
    /// 正时长，文本形式如 260ms。
    Duration,
    /// 枚举及可选的整数参数。
    Choice(&'static [Variant]),
}
/// 区分用户操作与程序状态写入。
#[derive(Clone, Copy)]
pub enum Source {
    /// 命令行。
    Cli,
    /// 设置页。
    Settings,
    /// 岛内开关。
    Quick,
    /// 计时等内部记忆。
    Internal,
}
/// 不包含输入原文的错误类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// 类型或选项不合法。
    InvalidValue,
    /// 数值越界。
    Range,
    /// 未开放此入口。
    Denied,
}
/// 通过 ID 定位错误，调用端可自行翻译。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Issue {
    /// 出错字段。
    pub id: SettingId,
    /// 校验失败的原因。
    pub code: Code,
}
/// 只读注册项。访问函数由 Settings 派生，避免反射和手写路径赋值。
pub struct Setting<R> {
    /// 稳定标识。
    pub id: SettingId,
    /// TOML 规范键。
    pub key: &'static str,
    /// 仅供命令行使用，多个别名指向同一描述。
    pub aliases: &'static [&'static str],
    /// 从字段文档生成 CLI 与窗口共用的帮助。
    pub description: &'static str,
    /// 从根到父组的中文说明，与规范键的层级对应。
    pub groups: Vec<&'static str>,
    /// 展示用标题。
    pub title: &'static str,
    /// 输入类型及范围。
    pub editor: Editor,
    /// 列表和日志隐藏值。
    pub sensitive: bool,
    /// 允许命令行读取与写入。
    pub cli: bool,
    /// 在设置页展示。
    pub ui: bool,
    /// 岛上有直接入口。
    pub quick: bool,
    /// 仅内部状态可写。
    pub internal: bool,
    /// 单字段序列化，空值保留为 null。
    pub read: Box<dyn Fn(&R) -> Value + Send + Sync>,
    /// 用具体 Rust 类型比较两个快照。
    pub changed: Compare<R>,
    /// 赋给临时快照，None 表示重置为默认值。
    pub assign: Assign<R>,
}
impl<R> Setting<R> {
    /// 单项读取，不序列化整个配置。
    pub fn value(&self, p: &R) -> Value {
        (self.read)(p)
    }
    /// 判断当前设置的有效值是否变化。
    pub fn changed(&self, a: &R, b: &R) -> bool {
        (self.changed)(a, b)
    }
}
/// UI 草稿和 CLI 均使用强类型目标，None 表示恢复默认。
#[derive(Debug, Clone)]
pub struct Edit {
    /// 规范字段。
    pub id: SettingId,
    /// 候选值。
    pub value: Option<Value>,
}
/// 一个可选值。首版只支持无参或单个 usize 参数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Variant {
    /// 与 serde 的小写持久化名称一致。
    pub name: &'static str,
    /// 用户可读提示。
    pub label: &'static str,
    /// 需要额外提供整数。
    pub number: Option<NumberSpec>,
}

/// 宿主只在组装注册表时创建访问器，具体字段保持强类型。
pub type Compare<R> = Box<dyn Fn(&R, &R) -> bool + Send + Sync>;
/// 候选编辑，不接触持久化和运行中的组件。
pub type Assign<R> = Box<dyn Fn(&mut R, Option<Value>) -> Result<(), Code> + Send + Sync>;

/// 参数的闭区间和交互默认值，在编译期验证后交给所有入口。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberSpec {
    /// 最小值，含边界。
    pub min: usize,
    /// 最大值，含边界。
    pub max: usize,
    /// 仅在选择该选项且省略参数时使用。
    pub default: usize,
}
impl NumberSpec {
    /// 设置文件、界面草稿和 CLI 共享相同区间。
    pub fn accepts(self, value: usize) -> bool {
        (self.min..=self.max).contains(&value)
    }
}
