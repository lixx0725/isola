//! 低频读取当前会话与网络提示，不收集用户标识或网络地址。
use windows_sys::Win32::{
    NetworkManagement::IpHelper::GetNetworkConnectivityHint, Networking::WinSock::*,
    System::RemoteDesktop::*,
};

/// 锁屏或远程会话断开时减少后台更新。无法确认时沿用普通刷新间隔。
pub fn locked() -> bool {
    let mut raw = std::ptr::null_mut();
    let mut len = 0;
    // SAFETY: 只读当前会话。校验系统返回的长度和版本后读取对应联合体成员，最后释放一次。
    unsafe {
        if WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut raw,
            &mut len,
        ) == 0
            || raw.is_null()
        {
            return false;
        }
        let locked = if len as usize >= size_of::<WTSINFOEXW>() {
            let info = &*raw.cast::<WTSINFOEXW>();
            info.Level == 1
                && (info.Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32
                    || info.Data.WTSInfoExLevel1.SessionState == WTSDisconnected)
        } else {
            false
        };
        WTSFreeMemory(raw.cast());
        locked
    }
}
/// 仅在系统确认无连接时暂停，未知状态仍允许代理或 VPN 正常工作。
pub fn offline() -> bool {
    let mut hint = NL_NETWORK_CONNECTIVITY_HINT::default();
    // SAFETY: 同步写入调用方分配的结构，函数不保留指针。
    unsafe {
        GetNetworkConnectivityHint(&mut hint) == 0
            && hint.ConnectivityLevel == NetworkConnectivityLevelHintNone
    }
}
