//! 本机请求计数与跨进程互斥。
use crate::settings;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

/// 本机所有进程共用月份与计数。
#[derive(Serialize, Deserialize)]
struct Usage {
    /// 本地年月。
    month: i32,
    /// 本月已预留的请求次数。
    count: u32,
    /// 本地日期。旧计数文件只包含月累计。
    #[serde(default)]
    day: i32,
    /// 当天预留次数。
    #[serde(default)]
    today: u32,
}
/// 先计数再发请求，跨进程锁独立于被原子替换的数据文件。损坏时停止请求。
pub(super) fn reserve(dir: &Path, limit: u32, daily: u32, day: i32) -> io::Result<()> {
    let month = day / 100;
    fs::create_dir_all(dir)?;
    let guard = fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("requests.lock"))?;
    guard.lock()?;
    let path = dir.join("usage.json");
    let mut usage: Usage = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Usage {
            month,
            count: 0,
            day,
            today: 0,
        },
        Err(e) => return Err(e),
    };
    if month > usage.month {
        usage = Usage {
            month,
            count: 0,
            day,
            today: 0,
        }
    }
    if day > usage.day {
        usage.day = day;
        usage.today = 0
    }
    if usage.count >= limit || usage.today >= daily {
        return Err(io::Error::other("Local weather request limit reached"));
    }
    usage.count += 1;
    usage.today += 1;
    settings::write(&path, &serde_json::to_string(&usage)?, false)
}
