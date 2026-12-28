//! 渲染前处理敏感内容。系统偏好由宿主传入，业务层不接触 Windows。
use serde::{Deserialize, Serialize};

/// 用户允许的展示范围。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Privacy {
    /// 完整预览。
    Full,
    /// 正文需悬停，闹钟列表可见标签。
    #[default]
    Standard,
    /// 隐藏标签与敏感预览。
    Strict,
}
impl Privacy {
    /// 编辑时仍显示用户正在修改的内容。
    pub fn label(self, text: &str) -> &str {
        if self == Self::Strict { "" } else { text }
    }
    /// 预览正文与验证码都先通过这道检查。
    pub fn preview(self, hovered: bool) -> bool {
        self == Self::Full || self == Self::Standard && hovered
    }
}
/// 动效偏好。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionMode {
    /// 读取系统设置。
    #[default]
    System,
    /// 使用完整过渡。
    Full,
    /// 只保留短暂淡入淡出。
    Reduced,
}
impl MotionMode {
    /// 解析本次系统动画开关。
    pub fn reduced(self, animations: bool) -> bool {
        self == Self::Reduced || self == Self::System && !animations
    }
}
#[test]
fn defaults() {
    assert!(!Privacy::default().preview(false));
    assert!(Privacy::default().preview(true));
    assert_eq!(Privacy::Strict.label("私人"), "");
    assert!(!Privacy::Strict.preview(true));
    assert!(MotionMode::default().reduced(false));
    assert!(!MotionMode::Full.reduced(false));
}
