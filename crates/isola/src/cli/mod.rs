//! 只处理命令格式与输出。字段赋值、权限和业务校验由核心负责。
mod editor;
pub(crate) mod logs;
mod process;
use crate::settings::{Edit, Source, resolve};
use crate::{app::action::Action, config, mock};
use clap::{Parser, Subcommand};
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
    /// 配置本机和风天气凭据。
    #[cfg(windows)]
    Weather {
        /// 凭据操作。
        #[command(subcommand)]
        action: crate::weather::client::Operation,
    },
    /// 查看最近日志及最近一次崩溃。
    Logs {
        /// 持续跟踪。
        #[arg(long)]
        follow: bool,
        /// 最低级别。
        #[arg(long,value_parser=["error","warn","info","debug","trace"])]
        level: Option<String>,
        /// 在文件管理器中打开。
        #[arg(long,conflicts_with_all=["level","follow"])]
        open: bool,
    },
    /// 启动后台实例，已运行时保持现状。
    Start,
    /// 请求当前会话的 Isola 正常退出。
    Stop,
    /// 等待旧实例退出，再启动当前可执行文件。
    Restart,
    /// 查询桌面实例状态，不唤起窗口。
    Status,
    /// 读取或写入设置，省略键则列出顶级分组。
    #[command(visible_alias = "cfg")]
    Config {
        /// 规范键或短别名。
        #[arg(required_if_eq("unset", "true"))]
        key: Option<String>,
        /// 新值，省略时查询。
        #[arg(conflicts_with = "unset")]
        value: Vec<String>,
        /// 显示字段说明、别名和可选项。
        #[arg(long,requires="key",conflicts_with_all=["value","unset","interactive"])]
        info: bool,
        /// 仅输出字段的 JSON 值，适合脚本调用。
        #[arg(long,requires="key",conflicts_with_all=["info","interactive","unset","value"])]
        raw: bool,
        /// 在终端交互式编辑。
        #[arg(short,long,requires="key",conflicts_with_all=["value","unset"])]
        interactive: bool,
        /// 恢复内置默认值。
        #[arg(long, requires = "key")]
        unset: bool,
    },
    /// 显示配置文件位置。
    ConfigPath,
    /// 校验当前文件，不修改内容。
    Check,
    /// 列出场景、预览读数或控制运行中的业务时间。
    Mock {
        /// 提供者名称，使用 list 枚举可用场景。
        provider: String,
        /// 由对应提供者解析其余参数。
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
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
            #[cfg(windows)]
            Self::Weather { action } => Ok(crate::weather::client::run(
                path.parent().ok_or("Missing directory")?,
                action,
            )?),
            Self::Logs {
                follow,
                level,
                open,
            } => Ok(logs::run(
                &path.with_file_name("logs"),
                follow,
                level.as_deref(),
                open,
            )?),
            Self::Start | Self::Stop | Self::Restart | Self::Status => Ok(process::run(self)?),
            Self::ConfigPath => Ok(path.display().to_string()),
            Self::Check => {
                if !path.try_exists()? {
                    return Err("Configuration file not found".into());
                }
                config::load(path)?;
                Ok("Configuration valid".into())
            }
            Self::Mock { provider, args } => mock::dispatch(path, &provider, &args),
            Self::Config {
                key,
                value,
                unset,
                info,
                raw,
                interactive,
            } => {
                let query = value.is_empty() && !interactive && !unset;
                if query && !raw && !info && key.as_deref().and_then(resolve).is_none() {
                    return browse(path, key.as_deref());
                }
                let key = key.ok_or("Expected setting")?;
                let field = resolve(&key).ok_or("Unknown setting")?;
                if info {
                    return Ok(editor::help(field));
                }
                let value = if interactive {
                    editor::interactive(field)?
                } else {
                    value
                };
                let p = if !value.is_empty() || unset {
                    let value = if unset {
                        None
                    } else {
                        Some(editor::parse(field.editor, &value)?)
                    };
                    let next = Action::Apply(
                        Source::Cli,
                        vec![Edit {
                            id: field.id,
                            value,
                        }],
                    )
                    .dispatch(path)?;
                    #[cfg(all(windows, not(test)))]
                    isola_platform::notify_preferences();
                    next
                } else {
                    config::load(path)?
                };
                if field.sensitive {
                    return Ok("Configured".into());
                }
                if query && !raw {
                    return Ok(format!(
                        "{} = {}\n{} · {}",
                        field.key,
                        field.value(&p),
                        field.title,
                        field.description
                    ));
                }
                Ok(field.value(&p).to_string())
            }
        }
    }
}
/// 仅列出当前层级。规范键负责去重，别名只参与叶字段解析。
fn browse(path: &Path, group: Option<&str>) -> Result<String, Box<dyn std::error::Error>> {
    let prefs = config::load(path)?;
    let prefix = group.map_or(String::new(), |key| format!("{key}."));
    let depth = prefix.matches('.').count();
    let mut rows = std::collections::BTreeMap::new();
    for f in crate::settings::registry()
        .iter()
        .filter(|f| f.cli && !f.sensitive)
    {
        let Some(tail) = f.key.strip_prefix(&prefix) else {
            continue;
        };
        if let Some((name, _)) = tail.split_once('.') {
            rows.entry(name)
                .or_insert_with(|| format!("{prefix}{name}  {}", f.groups[depth]));
        } else {
            rows.insert(
                tail,
                format!("{} = {}  {}", f.key, f.value(&prefs), f.title),
            );
        }
    }
    if rows.is_empty() {
        return Err("Unknown setting or group".into());
    }
    Ok(rows.into_values().collect::<Vec<_>>().join("\n"))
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
        assert_eq!(run(&["isola", "cfg", "time.ms", "--raw"]).unwrap(), "false");
        let root = run(&["isola", "cfg"]).unwrap();
        assert!(root.contains("时间组件") && !root.contains("time."));
        let time = run(&["isola", "cfg", "time"]).unwrap();
        assert!(time.contains("time.timer") && !time.contains("time.timer.enabled"));
        assert!(
            run(&["isola", "cfg", "time.ms"])
                .unwrap()
                .contains("time.milliseconds = false")
        );
        assert!(
            run(&["isola", "cfg", "time.timer"])
                .unwrap()
                .contains("time.timer.notification")
        );
        assert!(
            run(&["isola", "cfg", "time.timer.notification"])
                .unwrap()
                .contains("time.timer.notification.level")
        );
        assert!(!path.exists());
        assert!(
            run(&["isola", "cfg", "notification.shake", "--info"])
                .unwrap()
                .contains("on <n>")
        );
        assert_eq!(
            run(&["isola", "cfg", "notification.shake", "on"]).unwrap(),
            r#"{"on":2}"#
        );
        assert_eq!(
            run(&["isola", "cfg", "notification.shake", "on", "4"]).unwrap(),
            r#"{"on":4}"#
        );
        assert!(run(&["isola", "cfg", "notification.shake", "on", "6"]).is_err());
        assert_eq!(
            run(&["isola", "cfg", "notification.shake", "--raw"]).unwrap(),
            r#"{"on":4}"#
        );
        assert_eq!(
            run(&["isola", "cfg", "notification.shake", "off"]).unwrap(),
            r#""off""#
        );
        assert_eq!(
            run(&["isola", "cfg", "preview.delay", "1s"]).unwrap(),
            r#""1000ms""#
        );
        assert!(run(&["isola", "cfg", "preview.delay", "0ms"]).is_err());
        assert!(run(&["isola", "cfg", "motion.mode", "reduced"]).is_ok());
        assert_eq!(run(&["isola", "cfg", "time.ms", "true"]).unwrap(), "true");
        assert!(run(&["isola", "cfg", "time.ms", "invalid"]).is_err());
        assert_eq!(
            run(&["isola", "config", "time.milliseconds", "--raw"]).unwrap(),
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

#[test]
fn lists_are_ordered_and_invalid_updates_are_atomic() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let run = |args: &str| {
        Cli::try_parse_from(args.split_whitespace())
            .unwrap()
            .command
            .unwrap()
            .run(&path)
    };
    assert_eq!(
        run("isola cfg time.tabs timer clock").unwrap(),
        r#"["timer","clock"]"#
    );
    assert_eq!(
        run("isola cfg time.timer.presets 30s 5m").unwrap(),
        r#"["30s","5m"]"#
    );
    assert_eq!(
        run("isola cfg time.timer.notification.shake on 3").unwrap(),
        r#"{"on":3}"#
    );
    let original = std::fs::read(&path).unwrap();
    for invalid in [
        "time.tabs timer timer",
        "time.tabs unknown",
        "time.timer.default 0s",
        "time.timer.default 100h",
        "time.timer.presets 1m 60s",
        "time.timer.notification.duration 61s",
        "time.timer.notification.shake on 6",
    ] {
        assert!(run(&format!("isola cfg {invalid}")).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }
    assert_eq!(run("isola cfg time.tabs []").unwrap(), "[]");
    assert!(config::load(&path).unwrap().time.pages().next().is_none());
}
