//! 将原生窗口裁成岛与面板的并集，主岛区域包含投影，区域外透传点击。
//! 实现限制：当前原生区域同时限制绘制和命中。调整阴影时，在多档 DPI 下同时复核桌面点击穿透。
use raw_window_handle::{RawWindowHandle, WindowHandle};
use windows_sys::Win32::Graphics::Gdi::{
    CombineRgn, CreateRoundRectRgn, DeleteObject, RGN_OR, SetWindowRgn,
};

/// 将逻辑像素矩形转换为系统命中区域。每项依次为左、上、宽、高、圆角直径。
/// 窗口借用仅在 UI 线程本次调用内有效。失败时保留旧区域。
pub fn clip_window(window: WindowHandle<'_>, scale: f32, boxes: &[[f32; 5]]) -> bool {
    let RawWindowHandle::Win32(handle) = window.as_raw() else {
        return false;
    };
    let px = |n: f32| (n * scale).round() as i32;
    let mut combined: windows_sys::Win32::Graphics::Gdi::HRGN = std::ptr::null_mut();
    // SAFETY: HWND 来自有效的窗口借用。每个临时 HRGN 合并后立即释放；
    // SetWindowRgn 成功时系统接管最终区域，失败时仍由本函数释放。
    unsafe {
        if boxes.is_empty() {
            combined = windows_sys::Win32::Graphics::Gdi::CreateRectRgn(0, 0, 0, 0);
        }
        for &[x, y, w, h, d] in boxes {
            let part = CreateRoundRectRgn(px(x), px(y), px(x + w) + 1, px(y + h) + 1, px(d), px(d));
            if part.is_null() {
                if !combined.is_null() {
                    DeleteObject(combined);
                }
                return false;
            }
            if combined.is_null() {
                combined = part;
            } else {
                let result = CombineRgn(combined, combined, part, RGN_OR);
                DeleteObject(part);
                if result == 0 {
                    DeleteObject(combined);
                    return false;
                }
            }
        }
        if combined.is_null() {
            return false;
        }
        if SetWindowRgn(handle.hwnd.get() as _, combined, 1) == 0 {
            DeleteObject(combined);
            return false;
        }
    }
    true
}
/// 读取当前用户的客户区动画设置。查询失败时沿用正常动效。
pub fn animations_enabled() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled = 1i32;
    // SAFETY: GET 操作向有效的 BOOL 栈地址写入，不转移所有权。
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        )
    };
    ok == 0 || enabled != 0
}

/// 读取 Windows 的演示、忙碌和全屏状态。系统查询失败时保留普通交互。
pub fn quiet_mode() -> bool {
    use windows_sys::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
        SHQueryUserNotificationState,
    };
    let mut state = 0;
    // SAFETY: 输出参数在调用期间独占且有效，函数不持有该地址。
    let status = unsafe { SHQueryUserNotificationState(&mut state) };
    status >= 0
        && matches!(
            state,
            QUNS_BUSY | QUNS_PRESENTATION_MODE | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_QUIET_TIME
        )
}

/// 跟随系统双击设置，与 GPUI 的 Windows 点击计数使用同一时间阈值。
pub fn double_click_interval() -> std::time::Duration {
    // SAFETY: 只读用户的双击时间，无入参、指针或需要释放的句柄。
    let ms = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
    std::time::Duration::from_millis(ms.into())
}
