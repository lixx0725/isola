//! 短命令只负责协调会话。主进程自行清理任务、日志和托盘，不使用强杀。
use super::Command;
use std::io;

/// 不支持桌面控制的平台返回明确错误。
#[cfg(not(windows))]
pub(super) fn run(_: Command) -> io::Result<String> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Desktop control requires Windows",
    ))
}

#[cfg(windows)]
/// 根据就绪与存活两个标记区分启动中、已就绪和停止。
pub(super) fn run(command: Command) -> io::Result<String> {
    match command {
        Command::Status => Ok(if isola_platform::ready()? {
            "Running"
        } else if isola_platform::running()? {
            "Starting or stopping"
        } else {
            "Stopped"
        }
        .into()),
        Command::Stop => {
            stop()?;
            Ok("Stopped".into())
        }
        Command::Start => start(),
        Command::Restart => {
            stop()?;
            start()
        }
        _ => unreachable!("only desktop commands reach process control"),
    }
}

/// 只有命令进程短暂等待。超时向调用者报告错误，不影响原实例。
#[cfg(windows)]
fn wait_until(mut done: impl FnMut() -> io::Result<bool>, failure: &'static str) -> io::Result<()> {
    use std::time::{Duration, Instant};
    let until = Instant::now() + Duration::from_secs(10);
    while !done()? {
        if Instant::now() >= until {
            return Err(io::Error::new(io::ErrorKind::TimedOut, failure));
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    Ok(())
}
/// 初始化窗口期间退出事件可能尚未建立，仅重试到成功发送为止。
#[cfg(windows)]
fn stop() -> io::Result<()> {
    let mut sent = false;
    wait_until(
        || {
            if !isola_platform::running()? {
                return Ok(true);
            }
            if !sent {
                sent = isola_platform::request_stop()?;
            }
            Ok(false)
        },
        "Timed out waiting for Isola to release its session",
    )
}
/// 后台实例不附着调用者的控制台，不继承管道，避免终端等待输出流关闭。
#[cfg(windows)]
fn start() -> io::Result<String> {
    use std::{os::windows::process::CommandExt, process::Stdio};
    if isola_platform::ready()? {
        return Ok("Already running".into());
    }
    let mut child = if isola_platform::running()? {
        None
    } else {
        // DETACHED_PROCESS 与 CREATE_NEW_PROCESS_GROUP 隔离后台进程的终端与中断。
        Some(
            std::process::Command::new(std::env::current_exe()?)
                .creation_flags(0x00000008 | 0x00000200)
                .env("ISOLA_BACKGROUND", "1")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?,
        )
    };
    wait_until(
        || {
            if isola_platform::ready()? {
                return Ok(true);
            }
            if let Some(process) = &mut child
                && let Some(status) = process.try_wait()?
                && (!status.success() || !isola_platform::running()?)
            {
                return Err(io::Error::other("Desktop exited before startup completed"));
            }
            Ok(false)
        },
        "Timed out waiting for the Isola window",
    )?;
    Ok("Running".into())
}

#[test]
fn lifecycle_commands_are_top_level() {
    use clap::Parser;
    for name in ["start", "stop", "restart", "status"] {
        let command = super::Cli::try_parse_from(["isola", name]).unwrap();
        assert!(command.command.is_some());
        assert!(super::Cli::try_parse_from(["isola", name, "extra"]).is_err());
    }
}
