//! Windows 控制台只负责通知应用，退出操作由 GPUI 主线程执行。
#[cfg(windows)]
use async_channel::Receiver;
use async_channel::Sender;
#[cfg(windows)]
use std::io;
use std::sync::OnceLock;
use windows_sys::Win32::System::Console::CTRL_C_EVENT;
#[cfg(windows)]
use windows_sys::Win32::System::Console::{
    FreeConsole, GetConsoleCP, GetConsoleProcessList, SetConsoleCtrlHandler,
};

/// 进程只有一个事件循环。容量为一，重复中断合并为同一次退出。
static INTERRUPT: OnceLock<Sender<()>> = OnceLock::new();

/// Windows 在独立线程调用此函数。其他控制事件仍交由系统处理。
extern "system" fn handle_interrupt(event: u32) -> i32 {
    if event != CTRL_C_EVENT {
        return 0;
    }
    let Some(sender) = INTERRUPT.get() else {
        return 0;
    };
    i32::from(!matches!(
        sender.try_send(()),
        Err(async_channel::TrySendError::Closed(_))
    ))
}

/// 启动时调用一次。双击启动时尽早释放独占控制台。
/// 已有终端的前台实例直接注册。返回 None 表示当前没有控制台。
#[cfg(windows)]
pub fn console_interrupts() -> io::Result<Option<Receiver<()>>> {
    // SAFETY: 缓冲区容纳一个 PID，返回值为控制台进程总数。
    if unsafe { GetConsoleCP() == 0 } {
        return Ok(None);
    }
    // SAFETY: 仅释放本进程独占的控制台，保留终端中的 Ctrl+C。
    if unsafe { GetConsoleProcessList(&mut 0, 1) == 1 } {
        // SAFETY: 尚未注册控制回调，不持有控制台句柄。
        unsafe {
            FreeConsole();
        }
        return Ok(None);
    }
    let (sender, receiver) = async_channel::bounded(1);
    INTERRUPT
        .set(sender)
        .map_err(|_| io::ErrorKind::AlreadyExists)?;
    // SAFETY: 在附加控制台后清除继承的忽略标志。回调和发送端都具有进程级生命周期。
    unsafe {
        if SetConsoleCtrlHandler(None, 0) == 0
            || SetConsoleCtrlHandler(Some(handle_interrupt), 1) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(Some(receiver))
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupt_is_coalesced_and_other_events_pass_through() {
        let (sender, receiver) = async_channel::bounded(1);
        INTERRUPT.set(sender).unwrap();
        assert_eq!(
            handle_interrupt(windows_sys::Win32::System::Console::CTRL_BREAK_EVENT),
            0
        );
        assert!(receiver.is_empty());
        assert_eq!(handle_interrupt(CTRL_C_EVENT), 1);
        assert_eq!(handle_interrupt(CTRL_C_EVENT), 1);
        assert_eq!(receiver.try_recv(), Ok(()));
        assert!(receiver.is_empty());
        drop(receiver);
        assert_eq!(handle_interrupt(CTRL_C_EVENT), 0);
    }
}
