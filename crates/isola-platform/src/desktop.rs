//! Windows 会话内的单实例通知与托盘。只向主循环投递动作，不在系统回调中重入 GPUI。
use async_channel::{Receiver, Sender};
use raw_window_handle::{RawWindowHandle, WindowHandle};
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0},
    System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject},
    UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNA, ShowWindowAsync},
};

/// 桌面入口只发出操作意图，实际可见性由主循环维护。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopAction {
    /// 重复启动时始终显示已有窗口。
    Show,
    /// 托盘单击或菜单切换。
    Toggle,
    /// 通过 GPUI 执行正常退出。
    Quit,
}

/// 持有会话命名事件及监听线程，应用退出时一起回收。
pub struct Desktop {
    /// 自动复位事件，重复启动信号会合并。
    event: Arc<OwnedHandle>,
    /// 区分主动关闭与再次启动。
    stopping: Arc<AtomicBool>,
    /// 退出前等待线程停止，防止命名事件残留。
    worker: Option<thread::JoinHandle<()>>,
    /// 提供给托盘回调的发送端。
    tx: Sender<DesktopAction>,
    /// 主循环消费的操作队列。
    pub actions: Receiver<DesktopAction>,
}

/// 唤醒等待线程。调用者持有事件所有权，系统不会接管句柄。
fn signal(event: &OwnedHandle) -> io::Result<()> {
    // SAFETY: 句柄由 CreateEventW 返回且在借用期间不会释放。
    if unsafe { SetEvent(event.as_raw_handle()) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

impl Desktop {
    /// 在读写配置前原子地取得首实例身份。后续实例只发信号，返回 None。
    pub fn start() -> io::Result<Option<Self>> {
        Self::start_named("Local\\Lixx.Isola.Show.1")
    }

    /// 使用独立名称测试系统事件，避免唤醒用户正在运行的实例。
    fn start_named(name: &str) -> io::Result<Option<Self>> {
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: 名称以 NUL 结尾。必须在另一个系统调用前读取创建结果。
        let (raw, existing) = unsafe {
            let handle = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
            (handle, GetLastError())
        };
        if raw.is_null() {
            return Err(io::Error::from_raw_os_error(existing as i32));
        }
        // SAFETY: 非空返回值对应本进程独占的一份句柄，恰好交给 OwnedHandle 一次。
        let event = Arc::new(unsafe { OwnedHandle::from_raw_handle(raw) });
        if existing == ERROR_ALREADY_EXISTS {
            signal(&event)?;
            return Ok(None);
        }
        let (tx, actions) = async_channel::unbounded();
        let stopping = Arc::new(AtomicBool::new(false));
        let stop = stopping.clone();
        let listener = event.clone();
        let sender = tx.clone();
        let worker = thread::Builder::new()
            .name("isola-activation".into())
            .spawn(move || {
                // SAFETY: 线程持有事件的强引用，等待期间不会发生句柄关闭。
                while unsafe { WaitForSingleObject(listener.as_raw_handle(), INFINITE) }
                    == WAIT_OBJECT_0
                {
                    if stop.load(Ordering::Acquire) || sender.try_send(DesktopAction::Show).is_err()
                    {
                        break;
                    }
                }
            })?;
        Ok(Some(Self {
            event,
            stopping,
            worker: Some(worker),
            tx,
            actions,
        }))
    }

    /// 在 GPUI 所在线程创建图标。注册失败不影响时钟运行。
    pub fn tray(&self) -> Result<Tray, Box<dyn std::error::Error>> {
        let toggle = MenuItem::new("隐藏岛", true, None);
        let quit = MenuItem::new("退出 Isola", true, None);
        let menu = Menu::with_items(&[&toggle, &quit])?;
        let icon = TrayIconBuilder::new()
            .with_icon(clock_icon()?)
            .with_tooltip("Isola")
            .with_menu_on_left_click(false)
            .with_menu(Box::new(menu))
            .build()?;
        let toggle_id = toggle.id().clone();
        let quit_id = quit.id().clone();
        let sender = self.tx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event| {
            let action = if event.id == toggle_id {
                DesktopAction::Toggle
            } else if event.id == quit_id {
                DesktopAction::Quit
            } else {
                return;
            };
            let _ = sender.try_send(action);
        })));
        let sender = self.tx.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                let _ = sender.try_send(DesktopAction::Toggle);
            }
        }));
        Ok(Tray {
            _icon: icon,
            toggle,
        })
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        if signal(&self.event).is_ok()
            && let Some(worker) = self.worker.take()
        {
            let _ = worker.join();
        }
    }
}

/// 图标和菜单由 UI 线程持有，窗口关闭时释放。
pub struct Tray {
    /// 保持图标注册到应用退出。
    _icon: TrayIcon,
    /// 保持菜单文字与主岛可见性同步。
    toggle: MenuItem,
}

impl Tray {
    /// 根据当前可见性显示下一步动作。
    pub fn reflect(&self, visible: bool) {
        self.toggle
            .set_text(if visible { "隐藏岛" } else { "显示岛" });
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        MenuEvent::set_event_handler(None);
        TrayIconEvent::set_event_handler(None::<fn(TrayIconEvent)>);
    }
}

/// 异步显隐避免在 GPUI 更新期间同步处理 WM_SHOWWINDOW。恢复时不抢输入焦点。
pub fn show_window(window: WindowHandle<'_>, visible: bool) -> bool {
    let RawWindowHandle::Win32(handle) = window.as_raw() else {
        return false;
    };
    // SAFETY: HWND 来自当前 GPUI 窗口借用，系统仅接收显隐命令。
    unsafe {
        ShowWindowAsync(
            handle.hwnd.get() as _,
            if visible { SW_SHOWNA } else { SW_HIDE },
        ) != 0
    }
}

/// 深色圆形表盘、浅色外缘与指针。图标使用 RGBA，无外部资源依赖。
fn clock_icon() -> Result<Icon, tray_icon::BadIcon> {
    let mut pixels = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32 {
        for x in 0..32 {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let r = dx.hypot(dy);
            let hand = (dx.abs() < 2. && (-9.0..=1.5).contains(&dy))
                || ((-1.5..=7.5).contains(&dx) && (dy - dx * 0.55).abs() < 2.);
            let light = r > 12.5 || hand;
            let value = if light { 248 } else { 19 };
            let alpha = ((15.8 - r).clamp(0., 1.) * 255.) as u8;
            pixels.extend_from_slice(&[value, value, value, alpha]);
        }
    }
    Icon::from_rgba(pixels, 32, 32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn second_launch_signals_first_and_drop_releases_name() {
        let name = format!("Local\\Lixx.Isola.Test.{}", std::process::id());
        let first = Desktop::start_named(&name).unwrap().unwrap();
        assert!(Desktop::start_named(&name).unwrap().is_none());
        let timeout = Instant::now() + Duration::from_secs(3);
        loop {
            if let Ok(action) = first.actions.try_recv() {
                assert_eq!(action, DesktopAction::Show);
                break;
            }
            assert!(Instant::now() < timeout, "Activation timed out");
            thread::sleep(Duration::from_millis(10));
        }
        drop(first);
        assert!(Desktop::start_named(&name).unwrap().is_some());
    }
}
