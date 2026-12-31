//! 统一英文日志。仅允许项目自身的明确模块，避免第三方输出隐私数据。
use std::{fmt, path::Path};
use tracing::{Event, Subscriber};
use tracing_appender::{
    non_blocking::WorkerGuard,
    rolling::{RollingFileAppender, Rotation},
};
use tracing_subscriber::{
    fmt::{FmtContext, FormatEvent, FormatFields, format::Writer},
    prelude::*,
    registry::LookupSpan,
};

/// 本地时间含 UTC 偏移，级别及模块固定最小宽度。
struct LogFormat;

impl<S, N> FormatEvent<S, N> for LogFormat
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    /// 每条事件输出一行，动态字段由 tracing 统一转义。
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut w: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let meta = event.metadata();
        let now = jiff::ZonedDateTime::now();
        write!(
            w,
            "{}.{:03}{}  {:<5}  {:<14} ",
            now.strftime("%Y-%m-%dT%H:%M:%S"),
            now.millisecond(),
            now.offset(),
            meta.level().as_str(),
            meta.target()
        )?;
        ctx.field_format().format_fields(w.by_ref(), event)?;
        writeln!(w)
    }
}

use std::sync::atomic::{AtomicU8, Ordering};
/// 零表示关闭普通事件。
static LEVEL: AtomicU8 = AtomicU8::new(3);
/// 低两位分别控制摘要和调用栈。
#[cfg(windows)]
static PANIC: AtomicU8 = AtomicU8::new(0);
/// 避免在 panic 回调中获取配置锁。
#[cfg(windows)]
pub fn configure(log: &crate::settings::diagnostics::Log) {
    LEVEL.store(
        if log.enabled { log.level as u8 + 1 } else { 0 },
        Ordering::Relaxed,
    );
    PANIC.store(
        u8::from(log.crash) + 2 * u8::from(log.backtrace),
        Ordering::Relaxed,
    );
}
/// 日志目录不可写时退回标准错误。守卫必须存活至事件循环结束。
#[cfg(windows)]
pub fn init(dir: &Path, log: &crate::settings::diagnostics::Log) -> WorkerGuard {
    configure(log);
    let (subscriber, guard) = subscriber(dir, log.retention.parse().unwrap_or(7));
    let path = dir.join("crash.log");
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let flags = PANIC.load(Ordering::Relaxed);
        // 后台无控制台。绕过异步队列，不收集 panic 正文和绝对路径。
        if flags & 1 != 0
            && let Ok(mut file) = std::fs::File::create(&path)
        {
            let _ = writeln!(file, "{} ERROR panic", jiff::Timestamp::now());
            if let Some(loc) = info.location() {
                let _ = writeln!(
                    file,
                    "{}:{}",
                    loc.file().rsplit(['/', '\\']).next().unwrap_or("?"),
                    loc.line()
                );
            }
            if flags & 2 != 0 {
                for line in std::backtrace::Backtrace::force_capture()
                    .to_string()
                    .lines()
                    .filter(|s| !s.contains(['/', '\\']))
                {
                    let _ = writeln!(file, "{line}");
                }
            }
            let _ = file.sync_data();
        }
        previous(info);
    }));
    subscriber.init();
    guard
}
/// 独立构造订阅器，测试时限定在线程内，避免并行测试相互写入。
fn subscriber(dir: &Path, retention: usize) -> (impl Subscriber + Send + Sync, WorkerGuard) {
    let output: Box<dyn std::io::Write + Send> = match RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("isola")
        .filename_suffix("log")
        .max_log_files(retention)
        .build(dir)
    {
        Ok(file) => Box::new(file),
        Err(_) => Box::new(std::io::stderr()),
    };
    let (writer, guard) = tracing_appender::non_blocking(output);
    let filter = tracing_subscriber::filter::dynamic_filter_fn(|m, _| {
        matches!(
            m.target(),
            "app" | "weather" | "calendar" | "alarm" | "config" | "platform.window" | "time.clock"
        ) && match *m.level() {
            tracing::Level::ERROR => 1,
            tracing::Level::WARN => 2,
            tracing::Level::INFO => 3,
            tracing::Level::DEBUG => 4,
            tracing::Level::TRACE => 5,
        } <= LEVEL.load(Ordering::Relaxed)
    });
    let subscriber = tracing_subscriber::registry().with(
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .event_format(LogFormat)
            .with_writer(writer)
            .with_filter(filter),
    );
    (subscriber, guard)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_only_project_events_without_ansi() {
        let dir = tempfile::tempdir().unwrap();
        let (sub, guard) = subscriber(dir.path(), 7);
        let scope = tracing::subscriber::set_default(sub);
        tracing::info!(target: "app", version = env!("CARGO_PKG_VERSION"), "Application started");
        tracing::info!(target: "external", "Filtered event");
        tracing::info!(target: "time.clock", count = 2, "Clock settings applied");
        tracing::debug!(target: "app", "Debug event");
        drop(scope);
        drop(guard);
        let mut contents = String::new();
        for file in std::fs::read_dir(dir.path()).unwrap() {
            contents.push_str(&std::fs::read_to_string(file.unwrap().path()).unwrap());
        }
        assert_eq!(contents.lines().count(), 2);
        assert!(contents.contains("INFO   app"));
        assert!(contents.contains("Application started"));
        assert!(contents.contains("time.clock"));
        assert!(contents.contains("count=2"));
        assert!(!contents.contains("Filtered event"));
        assert!(!contents.contains("Debug event"));
        assert!(!contents.contains('\x1b'));
    }
}
