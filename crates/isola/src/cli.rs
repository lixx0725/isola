//! 只处理命令格式与输出。字段赋值、权限和业务校验由核心负责。
use crate::config;
use clap::{Parser, Subcommand};
use isola_core::config::{Edit, Editor, Source, resolve};
use std::path::Path;

/// 可选子命令，版本与清单一致。
#[derive(Parser)]
#[command(name = "isola", version, about = "Isola 桌面时间岛")]
struct Cli {
    /// 省略时启动桌面程序。
    #[command(subcommand)]
    command: Option<Command>,
}
/// 支持的外部操作。
#[derive(Subcommand)]
pub enum Command {
    /// 读取或写入设置，省略键则列出所有公开设置。
    #[command(visible_alias = "cfg")]
    Config {
        /// 规范键或短别名。
        #[arg(required_if_eq("unset", "true"))]
        key: Option<String>,
        /// 新值，省略时查询。
        #[arg(conflicts_with = "unset")]
        value: Option<String>,
        /// 恢复内置默认值。
        #[arg(long, requires = "key")]
        unset: bool,
    },
    /// 显示配置文件位置。
    ConfigPath,
    /// 校验当前文件，不修改内容。
    Check,
    /// 离线预览时间，不改变运行中的实例。
    Mock {
        /// 模拟场景。
        #[command(subcommand)]
        scene: Scene,
    },
}
/// 不需要真实时间或原生窗口的场景。
#[derive(Subcommand)]
pub enum Scene {
    /// 使用常驻时间的格式化逻辑输出指定时刻。
    Time {
        /// 本地时间，例如 23:59:59.999。
        at: jiff::civil::Time,
        /// 仅在当前样例中显示三位毫秒。
        #[arg(long)]
        milliseconds: bool,
    },
}
/// 使用 clap 标准帮助和版本输出。
pub fn parse() -> Option<Command> {
    Cli::parse().command
}
impl Command {
    /// 所有读取都基于有效快照，敏感信息不进入列表。
    pub fn run(self, path: &Path) -> Result<String, Box<dyn std::error::Error>> {
        match self {
            Self::ConfigPath => Ok(path.display().to_string()),
            Self::Check => {
                if !path.try_exists()? {
                    return Err("Configuration file not found".into());
                }
                config::load(path)?;
                Ok("Configuration valid".into())
            }
            Self::Mock {
                scene: Scene::Time { at, milliseconds },
            } => Ok(isola_core::config::Time {
                enabled: true,
                milliseconds,
            }
            .readout(at)),
            Self::Config { key, value, unset } => {
                let Some(key) = key else {
                    let p = config::load(path)?;
                    return Ok(isola_core::config::registry()
                        .iter()
                        .filter(|f| f.cli && !f.sensitive)
                        .map(|f| format!("{} = {}", f.key, f.value(&p)))
                        .collect::<Vec<_>>()
                        .join("\n"));
                };
                let field = resolve(&key).ok_or("Unknown setting")?;
                let p = if value.is_some() || unset {
                    let value = match (value, field.editor) {
                        (None, _) => None,
                        (Some(text), Editor::Toggle) => Some(
                            text.parse::<bool>()
                                .map_err(|_| "Expected true or false")?
                                .into(),
                        ),
                        (Some(text), Editor::Text) => Some(text.into()),
                    };
                    let next = config::commit(path, Source::Cli, |_| {
                        vec![Edit {
                            id: field.id,
                            value,
                        }]
                    })?;
                    #[cfg(windows)]
                    isola_platform::notify_preferences();
                    next
                } else {
                    config::load(path)?
                };
                if field.sensitive {
                    return Ok("Configured".into());
                }
                Ok(field.value(&p).to_string())
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cli_roundtrip_and_reset() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let run = |args: &[&str]| {
            Cli::try_parse_from(args)
                .unwrap()
                .command
                .unwrap()
                .run(&path)
        };
        assert_eq!(run(&["isola", "cfg", "time.ms"]).unwrap(), "false");
        assert!(!path.exists());
        assert_eq!(run(&["isola", "cfg", "time.ms", "true"]).unwrap(), "true");
        assert!(run(&["isola", "cfg", "time.ms", "invalid"]).is_err());
        assert_eq!(
            run(&["isola", "config", "time.milliseconds"]).unwrap(),
            "true"
        );
        assert_eq!(
            run(&["isola", "cfg", "--unset", "time.ms"]).unwrap(),
            "false"
        );
    }
    #[test]
    fn mock_does_not_touch_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let scene =
            Cli::try_parse_from(["isola", "mock", "time", "00:00:00.009", "--milliseconds"])
                .unwrap();
        assert_eq!(scene.command.unwrap().run(&path).unwrap(), "00:00:00.009");
        assert!(!path.exists());
    }
}
