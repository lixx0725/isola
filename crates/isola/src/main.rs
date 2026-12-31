//! 命令行与 Windows 桌面入口。
#![forbid(unsafe_code)]
// 设计约定：保留控制台子系统，让 PowerShell 等待短命令并正确回收管道。
mod app;
mod cli;
mod config;
mod files;
#[cfg(any(windows, test))]
mod logging;
mod mock;
mod settings;
#[cfg(any(windows, test))]
mod weather;

use std::process::ExitCode;

/// 只有显式传入命令才进入 CLI。无参数启动常驻窗口。
fn main() -> ExitCode {
    let command = cli::parse();
    let Some(home) = std::env::home_dir() else {
        eprintln!("Home directory unavailable");
        return ExitCode::FAILURE;
    };
    let root = home.join(".lixx").join("isola");
    let path = root.join("config.toml");
    if let Some(command) = command {
        return match command.run(&path) {
            Ok(value) => {
                println!("{value}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        };
    }
    #[cfg(windows)]
    {
        #[cfg(windows)]
        let interrupts = if std::env::var_os("ISOLA_BACKGROUND").is_some() {
            Ok(None)
        } else {
            isola_platform::console_interrupts()
        };
        let _guard = logging::init(
            &root.join("logs"),
            &config::load(&path).unwrap_or_default().log,
        );
        match app::desktop::run(path, interrupts) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                tracing::error!(target:"app",kind=?err.kind(),"Desktop startup failed");
                ExitCode::FAILURE
            }
        }
    }
    #[cfg(not(windows))]
    {
        eprintln!("The desktop application requires Windows.");
        ExitCode::FAILURE
    }
}
