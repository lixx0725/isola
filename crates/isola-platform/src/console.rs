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
    ATTACH_PARENT_PROCESS, AttachConsole, GetConsoleCP, SetConsoleCtrlHandler,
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

/// 启动时调用一次。发布版尝试加入父进程的控制台，双击启动不创建新控制台。
/// 已有控制台的调试版直接注册。返回 None 表示当前没有控制台。
#[cfg(windows)]
pub fn console_interrupts() -> io::Result<Option<Receiver<()>>> {
    // SAFETY: 仅查询当前进程或附加父进程的控制台，不持有外部指针。
    if unsafe { GetConsoleCP() == 0 && AttachConsole(ATTACH_PARENT_PROCESS) == 0 } {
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

/// 读取一次控制台按键。借用输入句柄，不切换终端模式，避免取消后遗留状态。
#[cfg(windows)]
pub fn selection_key() -> io::Result<u16> {
    use windows_sys::Win32::System::Console::{
        GetStdHandle, INPUT_RECORD, KEY_EVENT, ReadConsoleInputW, STD_INPUT_HANDLE,
    };
    loop {
        let mut record = INPUT_RECORD::default();
        let mut count = 0;
        // SAFETY: 标准句柄由系统管理，缓冲区可写入一条记录，调用同步返回。
        if unsafe { ReadConsoleInputW(GetStdHandle(STD_INPUT_HANDLE), &mut record, 1, &mut count) }
            == 0
        {
            return Err(io::Error::last_os_error());
        }
        if count == 1 && u32::from(record.EventType) == KEY_EVENT {
            // SAFETY: 已核对联合体判别值，记录来自成功的控制台调用。
            let key = unsafe { record.Event.KeyEvent };
            if key.bKeyDown != 0 {
                return Ok(key.wVirtualKeyCode);
            }
        }
    }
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
