//! Windows 会话内的单实例通知与托盘。只向主循环投递动作，不在系统回调中重入 GPUI。
//! 实现限制：系统句柄随桌面实例释放。以后加入设置窗口时，必须区分关闭二级窗口与退出整个应用。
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
    System::Threading::{
        CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects,
    },
    UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNA, ShowWindowAsync},
};

/// 桌面入口只发出操作意图，实际可见性由主循环维护。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopAction {
    /// 重复启动时始终显示已有窗口。
    Show,
    /// 配置完成原子替换，保留窗口显隐状态。
    Reload,
    /// 托盘单击或菜单切换。
    Toggle,
    /// 复用独立设置窗口。
    Settings,
    /// 切换毫秒显示并保存。
    Precision,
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

/// 与主实例共用命名规则，不通过事件传递私人内容。
const NAME: &str = "Local\\Lixx.Isola.Show.1";
/// 创建会话内自动复位事件，并报告是否已有持有者。
fn named_event(name: &str) -> io::Result<(Arc<OwnedHandle>, bool)> {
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
    Ok((event, existing == ERROR_ALREADY_EXISTS))
}
/// 设计约定：探测不能用 CreateEventW，否则正在启动的主实例可能误判已有进程。
fn open_event(name: &str) -> io::Result<Option<OwnedHandle>> {
    let name: Vec<_> = name.encode_utf16().chain([0]).collect();
    // SAFETY: 名称在调用期间以 NUL 结尾，零继承标记不向子进程泄漏句柄。
    let raw = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
    if raw.is_null() {
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::NotFound {
            return Ok(None);
        }
        return Err(error);
    }
    // SAFETY: OpenEventW 为非空返回值创建独立句柄，转交 OwnedHandle 恰好一次。
    Ok(Some(unsafe { OwnedHandle::from_raw_handle(raw) }))
}
/// 当前会话是否已有主实例，包含初始化阶段。
pub fn running() -> io::Result<bool> {
    Ok(open_event(NAME)?.is_some())
}
/// 窗口成功打开后才允许后台启动命令报告成功。
pub fn ready() -> io::Result<bool> {
    Ok(open_event(&format!("{NAME}.Ready"))?.is_some())
}
/// 由桌面事件循环持有就绪标记，退出时自动释放。
pub fn mark_ready() -> io::Result<Arc<OwnedHandle>> {
    Ok(named_event(&format!("{NAME}.Ready"))?.0)
}
/// 只向当前会话的主循环投递正常退出请求，不枚举或终止其他进程。
pub fn request_stop() -> io::Result<bool> {
    send_existing(&format!("{NAME}.Quit"))
}
/// 打开、发送并立即释放探测句柄，避免调用者持有主实例的存活标记。
fn send_existing(name: &str) -> io::Result<bool> {
    let Some(event) = open_event(name)? else {
        return Ok(false);
    };
    signal(&event)?;
    Ok(true)
}
/// 只通知已有实例。没有运行实例时配置留待下次启动加载。
pub fn notify_preferences() {
    let _ = notify_running();
}
/// 通知已有实例重读配置。
pub fn notify_running() -> bool {
    send_existing(&format!("{NAME}.Reload")).unwrap_or(false)
}

impl Desktop {
    /// 在读写配置前原子地取得首实例身份。后续实例只发信号，返回 None。
    pub fn start() -> io::Result<Option<Self>> {
        Self::start_named(NAME)
    }

    /// 使用独立名称测试系统事件，避免唤醒用户正在运行的实例。
    fn start_named(name: &str) -> io::Result<Option<Self>> {
        let (event, existing) = named_event(name)?;
        if existing {
            signal(&event)?;
            return Ok(None);
        }
        let (tx, actions) = async_channel::unbounded();
        let stopping = Arc::new(AtomicBool::new(false));
        let stop = stopping.clone();
        let listener = event.clone();
        let (reload, _) = named_event(&format!("{name}.Reload"))?;
        let (quit, _) = named_event(&format!("{name}.Quit"))?;
        let sender = tx.clone();
        let worker = thread::Builder::new()
            .name("isola-activation".into())
            .spawn(move || {
                let handles = [
                    listener.as_raw_handle(),
                    reload.as_raw_handle(),
                    quit.as_raw_handle(),
                ];
                loop {
                    // SAFETY: 线程持有三个事件的强引用，数组长度与参数一致，等待不会移交所有权。
                    let index = unsafe { WaitForMultipleObjects(3, handles.as_ptr(), 0, INFINITE) };
                    let action = match index {
                        WAIT_OBJECT_0 => DesktopAction::Show,
                        n if n == WAIT_OBJECT_0 + 1 => DesktopAction::Reload,
                        n if n == WAIT_OBJECT_0 + 2 => DesktopAction::Quit,
                        _ => break,
                    };
                    if stop.load(Ordering::Acquire) || sender.try_send(action).is_err() {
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
        let precision = MenuItem::new("开启毫秒显示", true, None);
        let settings = MenuItem::new("设置…", true, None);
        let quit = MenuItem::new("退出 Isola", true, None);
        let menu = Menu::with_items(&[&toggle, &precision, &settings, &quit])?;
        let icon = TrayIconBuilder::new()
            .with_icon(clock_icon()?)
            .with_tooltip("Isola")
            .with_menu_on_left_click(false)
            .with_menu(Box::new(menu))
            .build()?;
        let toggle_id = toggle.id().clone();
        let precision_id = precision.id().clone();
        let settings_id = settings.id().clone();
        let quit_id = quit.id().clone();
        let sender = self.tx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event| {
            let action = if event.id == toggle_id {
                DesktopAction::Toggle
            } else if event.id == precision_id {
                DesktopAction::Precision
            } else if event.id == settings_id {
                DesktopAction::Settings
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
            precision,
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
    /// 毫秒显示开关。
    precision: MenuItem,
}

impl Tray {
    /// 以最后成功应用的设置更新菜单。
    pub fn reflect_precision(&self, enabled: bool) {
        self.precision.set_text(if enabled {
            "关闭毫秒显示"
        } else {
            "开启毫秒显示"
        });
    }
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

/// 主屏物理宽度与 GPUI 主屏逻辑宽度成对使用，避免读取隐藏窗口的临时 DPI。
pub fn primary_scale(logical: f32) -> f32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN};
    // SAFETY: 系统查询只返回主屏宽度，不传递指针。
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    if logical > 0. && width > 0 {
        width as f32 / logical
    } else {
        1.
    }
}
/// 隐藏创建不经过 GPUI 的激活定位流程，显示前明确提交物理坐标和尺寸。
pub fn place_window(window: WindowHandle<'_>, x: i32, y: i32, width: i32, height: i32) -> bool {
    use windows_sys::Win32::{Foundation::RECT, UI::WindowsAndMessaging::*};
    let RawWindowHandle::Win32(handle) = window.as_raw() else {
        return false;
    };
    let hwnd = handle.hwnd.get() as _;
    // SAFETY: HWND 属于当前窗口，两个输出矩形和定位结构在调用期间有效。
    unsafe {
        let mut outer = RECT::default();
        let mut client = RECT::default();
        let mut placement = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowRect(hwnd, &mut outer) == 0
            || GetClientRect(hwnd, &mut client) == 0
            || GetWindowPlacement(hwnd, &mut placement) == 0
        {
            return false;
        }
        // 设计约定：对齐 GPUI 初次激活的窗口工作区坐标、奇数边框余量与客户区。
        let dx = outer.right - outer.left - (client.right - client.left);
        let dy = outer.bottom - outer.top - (client.bottom - client.top);
        let left = x - dx / 2;
        let top = y - dy / 2;
        placement.rcNormalPosition = RECT {
            left,
            top,
            right: left + width + dx,
            bottom: top + height + dy,
        };
        placement.showCmd = SW_HIDE as u32;
        SetWindowPlacement(hwnd, &placement) != 0
    }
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
        assert!(send_existing(&format!("{name}.Quit")).unwrap());
        let timeout = Instant::now() + Duration::from_secs(3);
        loop {
            if let Ok(action) = first.actions.try_recv() {
                assert_eq!(action, DesktopAction::Quit);
                break;
            }
            assert!(Instant::now() < timeout, "Timed out waiting for quit");
            thread::sleep(Duration::from_millis(10));
        }
        drop(first);
        assert!(open_event(&name).unwrap().is_none());
        assert!(!send_existing(&format!("{name}.Quit")).unwrap());
        assert!(Desktop::start_named(&name).unwrap().is_some());
    }
}
