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

/// 日志目录不可写时退回标准错误。守卫必须存活至事件循环结束。
#[cfg(windows)]
pub fn init(dir: &Path) -> WorkerGuard {
    let (subscriber, guard) = subscriber(dir);
    subscriber.init();
    guard
}
/// 独立构造订阅器，测试时限定在线程内，避免并行测试相互写入。
fn subscriber(dir: &Path) -> (impl Subscriber + Send + Sync, WorkerGuard) {
    let output: Box<dyn std::io::Write + Send> = match RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("isola")
        .filename_suffix("log")
        .max_log_files(7)
        .build(dir)
    {
        Ok(file) => Box::new(file),
        Err(_) => Box::new(std::io::stderr()),
    };
    let (writer, guard) = tracing_appender::non_blocking(output);
    let filter = tracing_subscriber::filter::filter_fn(|m| {
        matches!(
            m.target(),
            "app"
                | "weather"
                | "config"
                | "platform.window"
                | "calendar"
                | "time.clock"
                | "time.alarm"
                | "time.timer"
                | "time.watch"
                | "storage"
        ) && *m.level() <= tracing::Level::INFO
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
        let (sub, guard) = subscriber(dir.path());
        let scope = tracing::subscriber::set_default(sub);
        tracing::info!(target: "app", version = env!("CARGO_PKG_VERSION"), "Application started");
        tracing::info!(target: "external", "Filtered event");
        tracing::info!(target: "time.alarm", count = 2, "Alarm schedules reached");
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
        assert!(contents.contains("time.alarm"));
        assert!(contents.contains("count=2"));
        assert!(!contents.contains("Filtered event"));
        assert!(!contents.contains("Debug event"));
        assert!(!contents.contains('\x1b'));
    }
}
