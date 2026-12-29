//! 命令行只处理参数和输出。写入同一配置文件，不创建窗口或抢占主实例。
#[cfg(windows)]
mod select;
use crate::settings;
use clap::{Args, Parser, Subcommand};
use isola_core::config::{Code, Source, registry, resolve};
#[cfg(windows)]
pub(crate) use select::choose;
use std::path::Path;

/// Isola 桌面时钟与日历。
#[derive(Parser)]
#[command(name = "isola", version, about = "Isola desktop clock and calendar")]
struct Cli {
    /// 无子命令时启动桌面。
    #[command(subcommand)]
    command: Option<Command>,
}
/// 按能力组织模拟命令。
#[cfg(windows)]
#[derive(Subcommand)]
enum Simulation {
    /// 在测试横幅预览动效，不产生真实事件。
    Motion {
        /// 选择与设置相同的动画名称。
        #[arg(value_parser=["wiggle","ring","shake","pop","pulse"])]
        effect: String,
    },
    /// 模拟天气，支持预设或 JSON。
    Weather(crate::weather::mock::Mock),
}
/// 已开放的命令组，未实现功能不注册占位命令。
#[derive(Subcommand)]
enum Command {
    /// 临时测试场景。
    #[cfg(windows)]
    Mock {
        /// 选择模拟能力。
        #[command(subcommand)]
        action: Simulation,
    },
    /// 读取、修改或还原偏好。
    #[command(
        visible_alias = "cfg",
        disable_help_flag = true,
        about = "Read or update preferences using dotted TOML keys"
    )]
    Config(Config),
    /// 天气认证与即时操作。
    #[cfg(windows)]
    Weather {
        /// 不修改偏好的动作。
        #[command(subcommand)]
        action: crate::weather::Operation,
    },
}

/// 每次只允许一种操作，避免覆盖或删除错误字段。
#[derive(Args)]
#[command(
    arg_required_else_help = true,
    after_help = "Examples:\n  isola config calendar.birthday 2000-08-16\n  isola config calendar.birthday\n  isola config --unset calendar.birthday\n  isola config time.clock.milliseconds true"
)]
struct Config {
    /// 输出默认模板。
    #[arg(long, exclusive = true, help = "Print the default TOML template")]
    default: bool,
    /// 创建缺失的配置。
    #[arg(long, exclusive = true, help = "Create missing preferences")]
    init: bool,
    /// 显示差异。
    #[arg(long, exclusive = true, help = "Show changes from defaults")]
    diff: bool,
    /// 备份并重置。
    #[arg(long,requires="yes",conflicts_with_all=["key","help"],help="Back up and reset preferences with --yes")]
    reset: bool,
    /// 确认整个文件重置。
    #[arg(long, requires = "reset", help = "Confirm reset")]
    yes: bool,
    /// 不带键展示全部可用命令，带键展示格式和默认值。
    #[arg(short='h',long,conflicts_with_all=["value","path","list","validate","unset"],help="Show command or preference help")]
    help: bool,
    /// 配置路径。
    #[arg(help = "Preference key, for example calendar.birthday")]
    key: Option<String>,
    /// 省略时只查询。
    #[arg(requires = "key", help = "New value (birthday uses YYYY-MM-DD)")]
    value: Option<String>,
    /// 移除显式值并恢复默认。
    #[arg(
        long,
        exclusive = true,
        value_name = "KEY",
        help = "Restore the default value"
    )]
    unset: Option<String>,
    /// 列出当前有效值。
    #[arg(long, exclusive = true, help = "List effective preferences")]
    list: bool,
    /// 只输出路径。
    #[arg(long, exclusive = true, help = "Print the config file path")]
    path: bool,
    /// 只校验不修改。
    #[arg(long, exclusive = true, help = "Check the config file")]
    validate: bool,
}

/// 执行命令。错误只返回类别，不打印配置原文。
fn execute(path: &Path, args: Config) -> Result<String, String> {
    if args.default {
        return Ok(settings::TEMPLATE.to_owned());
    }
    if args.init || args.reset {
        let changed = settings::initialize(path, args.reset)
            .map_err(|_| "Cannot initialize or reset preferences")?;
        #[cfg(all(windows, not(test)))]
        if changed {
            isola_platform::notify_preferences();
        }
        return Ok(if changed { "Updated" } else { "Already exists" }.into());
    }
    if args.path {
        return Ok(path.display().to_string());
    }
    if args.help && args.key.is_none() {
        let mut command =
            Config::augment_args(clap::Command::new("isola cfg").disable_help_flag(true));
        let keys = registry()
            .iter()
            .filter(|s| s.cli)
            .map(|s| format!("  {:<30} {}", s.key, s.alias))
            .collect::<Vec<_>>();
        return Ok(format!(
            "{}\nPreferences\n{}",
            command.render_help(),
            keys.join("\n")
        ));
    }
    if args.list || args.diff || args.validate {
        let p = settings::load(path).map_err(|e| {
            e.get_ref()
                .and_then(|v| v.downcast_ref::<settings::InvalidFields>())
                .map(ToString::to_string)
                .unwrap_or_else(|| "Invalid or unreadable configuration".into())
        })?;
        if args.validate {
            return Ok("OK".into());
        }
        let defaults = Default::default();
        return Ok(registry()
            .iter()
            .filter(|s| s.cli && (!args.diff || s.value(&p) != s.value(&defaults)))
            .map(|s| format!("{} = {}", s.key, s.display(&p, true)))
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let write = args.unset.is_some() || args.value.is_some();
    let key = args.unset.or(args.key).ok_or("Missing key")?;
    let field = resolve(&key).ok_or("Unknown key")?;
    if args.help {
        let alias = if field.alias.is_empty() {
            String::new()
        } else {
            format!(" ({})", field.alias)
        };
        return Ok(format!(
            "{}{}  {}\nFormat  {}\nDefault  {}",
            field.key,
            alias,
            field.title,
            field.format(),
            field.display(&Default::default(), false)
        ));
    }
    if write {
        if matches!(
            field.id,
            isola_core::config::SettingId::WeatherIndicesEnabled
        ) && args.value.as_deref() == Some("true")
        {
            return Err(format!("{} is reserved and not available yet", field.key));
        }
        #[cfg(windows)]
        if field.key == "weather.location"
            && let Some(name) = args.value.as_deref()
        {
            crate::weather::prepare(path, name)?;
        }
        settings::commit(path, field.id, Source::Cli, args.value.as_deref()).map_err(|error| {
            match error {
                settings::SaveError::Invalid(issue) => {
                    let reason = match issue.code {
                        Code::InvalidDate => "Invalid date".to_owned(),
                        Code::FutureDate => "Birthday cannot be in the future".into(),
                        Code::Denied => "Access denied".into(),
                        _ => format!("Expected {}", field.format()),
                    };
                    format!("{}  {reason}", field.key)
                }
                other => other.to_string(),
            }
        })?;
        #[cfg(all(windows, not(test)))]
        isola_platform::notify_preferences();
        return Ok("Updated".into());
    }
    let prefs = settings::load(path).map_err(|_| "Invalid or unreadable configuration")?;
    Ok(field.display(&prefs, false))
}

/// 在桌面初始化前处理帮助、版本和配置。退出码 2 表示语法错误，1 表示执行失败。
#[cfg(windows)]
pub fn run() {
    let Some(command) = Cli::parse().command else {
        return;
    };
    let result = std::env::home_dir()
        .ok_or_else(|| "Home directory unavailable".to_owned())
        .and_then(|dir| match command {
            Command::Mock {
                action: Simulation::Weather(args),
            } => args.send(&dir.join(".lixx/isola")),
            Command::Mock {
                action: Simulation::Motion { effect },
            } => {
                let path = dir.join(".lixx/isola/runtime/mock/motion");
                settings::write(&path, &effect, false).map_err(|_| "Cannot request motion")?;
                if !isola_platform::notify_running() {
                    let _ = std::fs::remove_file(path);
                    return Err("Start Isola first".into());
                }
                Ok("Motion preview requested".into())
            }
            Command::Config(args) => execute(&dir.join(".lixx/isola/config.toml"), args),
            Command::Weather { action } => crate::weather::run(&dir.join(".lixx/isola"), action),
        });
    match result {
        Ok(text) => println!("{text}"),
        Err(message) => {
            eprintln!("error: {message}");
            std::process::exit(1)
        }
    }
}

#[test]
fn cli_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let run = |args: &str| {
        let Some(Command::Config(opts)) = Cli::try_parse_from(
            ["isola", "config"]
                .into_iter()
                .chain(args.split_whitespace()),
        )
        .unwrap()
        .command
        else {
            unreachable!()
        };
        execute(&path, opts)
    };
    assert_eq!(run("calendar.birthday").unwrap(), "unset");
    assert!(!path.exists());
    assert!(run("calendar.birthday 2000-02-29").is_ok());
    assert!(run("--diff").unwrap().contains("****"));
    assert!(run("island.order calendar,time").is_ok());
    assert!(run("timer.presets 5,15,300").is_ok());
    assert!(run("cal.birth --help").unwrap().contains("YYYY-MM-DD"));
    assert!(run("--help").unwrap().contains("cal.birth"));
    assert!(!run("--list").unwrap().contains("2000-02-29"));
    assert!(run("time.timer.last_seconds 60").is_err());
    assert!(run("alarm.advance 1441").unwrap_err().contains("1440"));
    assert!(run("calendar.birthday 2001-02-29").is_err());
    assert!(run("unknown.key true").is_err());
    assert!(run("time.alarm.snooze_minutes 0").is_err());
    assert!(run("calendar.visible false").is_ok());
    assert!(run("time.clock.milliseconds true").is_ok());
    assert_eq!(run("calendar.birthday").unwrap(), "2000-02-29");
    assert!(run("--list").unwrap().contains("calendar.visible = false"));
    assert!(run("--unset calendar.birthday").is_ok());
    assert_eq!(run("calendar.birthday").unwrap(), "unset");
    assert!(run("--unset calendar.visible").is_ok());
    assert_eq!(run("calendar.visible").unwrap(), "true");
    assert_eq!(run("--validate").unwrap(), "OK");
    std::fs::write(
        &path,
        "schema_version=1\n[time.alarm]\nadvance_minutes=1500\nsnooze_minutes=0",
    )
    .unwrap();
    let errors = run("--validate").unwrap_err();
    assert!(
        errors.contains("time.alarm.advance_minutes")
            && errors.contains("time.alarm.snooze_minutes")
    );
    assert_eq!(run("--path").unwrap(), path.display().to_string());
    assert!(Cli::try_parse_from(["isola", "config", "--list", "privacy"]).is_err());
    assert_eq!(
        Cli::try_parse_from(["isola", "--version"])
            .err()
            .unwrap()
            .kind(),
        clap::error::ErrorKind::DisplayVersion
    );
}

#[test]
fn alias_round_trip() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("config.toml");
    let Some(Command::Config(c)) = Cli::try_parse_from(["isola", "cfg", "cal.birth", "2000-08-18"])
        .unwrap()
        .command
    else {
        panic!()
    };
    execute(&path, c).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("birthday = \"2000-08-18\"") && !text.contains("cal.birth"));
    let Some(Command::Config(c)) = Cli::try_parse_from(["isola", "cfg", "--unset", "cal.birth"])
        .unwrap()
        .command
    else {
        panic!()
    };
    execute(&path, c).unwrap();
    assert!(settings::load(&path).unwrap().calendar.birthday.is_none());
}

#[test]
fn explicit_reset_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let run = |args: &str| -> Result<String, String> {
        let Some(Command::Config(opts)) =
            Cli::try_parse_from(["isola", "cfg"].into_iter().chain(args.split_whitespace()))
                .map_err(|e| e.to_string())?
                .command
        else {
            panic!()
        };
        execute(&path, opts)
    };
    assert_eq!(run("--default").unwrap(), settings::TEMPLATE);
    assert!(!path.exists());
    assert!(run("--init").is_ok());
    assert!(run("hover.delay 60").is_ok());
    assert!(run("--reset").is_err());
    assert!(run("--reset --yes --list").is_err());
    assert_eq!(run("hover.delay").unwrap(), "60");
    assert!(run("--reset --yes").is_ok());
    assert!(run("--diff").unwrap().is_empty());
}

/// 认证命令必须明确指定来源，避免误把 PEM 文件名写作 API Key。
#[cfg(all(test, windows))]
#[test]
fn auth_requires_complete_credential() {
    let parse = |args: &[&str]| {
        Cli::try_parse_from(
            ["isola", "weather", "auth", "test.qweatherapi.com"]
                .into_iter()
                .chain(args.iter().copied()),
        )
        .is_ok()
    };
    assert!(!parse(&[]));
    assert!(parse(&["--api-key"]));
    assert!(!parse(&["--jwt", "key.pem"]));
    assert!(parse(&[
        "--jwt",
        "key.pem",
        "--kid",
        "K",
        "--issuer",
        "D",
        "--project",
        "P"
    ]));
}
