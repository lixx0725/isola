//! 当前 Windows 用户本机的和风凭据，避免将密钥写入配置、参数和日志。
use std::{io, ptr};
use windows_sys::Win32::Security::Credentials::*;
/// 仅使用固定目标，禁止从用户输入选择凭据名称。
fn target() -> Vec<u16> {
    "Isola/QWeather/v1\0".encode_utf16().collect()
}
/// 持久化到当前用户的本机凭据库。
pub fn save(bytes: &[u8]) -> io::Result<()> {
    if bytes.is_empty() || bytes.len() > 2560 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut name = target();
    let data = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: name.as_mut_ptr(),
        CredentialBlobSize: bytes.len() as u32,
        CredentialBlob: bytes.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: 名称和凭据缓冲在同步调用期间有效，系统只读取输入并自行复制。
    if unsafe { CredWriteW(&data, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
/// 读取后立即释放系统分配的缓冲区。
pub fn read() -> io::Result<Vec<u8>> {
    let mut raw = ptr::null_mut();
    // SAFETY: 凭据由系统分配。成功时复制有效字节，在返回前恰好释放一次。
    unsafe {
        if CredReadW(target().as_ptr(), CRED_TYPE_GENERIC, 0, &mut raw) == 0 {
            return Err(io::Error::last_os_error());
        }
        let credential = &*raw;
        let result = if credential.CredentialBlob.is_null() || credential.CredentialBlobSize > 2560
        {
            Err(io::ErrorKind::InvalidData.into())
        } else {
            Ok(std::slice::from_raw_parts(
                credential.CredentialBlob,
                credential.CredentialBlobSize as usize,
            )
            .to_vec())
        };
        CredFree(raw.cast());
        result
    }
}
/// 仅删除本应用的天气凭据。
pub fn remove() -> io::Result<()> {
    // SAFETY: 目标名以零结尾，调用不保留指针。
    if unsafe { CredDeleteW(target().as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
