#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Isola 入口。仅 Windows 发布，其他主机可单独运行配置与时间测试。
#[cfg(any(windows, test))]
mod logging;
#[cfg(any(windows, test))]
mod settings;

#[cfg(not(windows))]
fn main() {
    eprintln!("Isola requires Windows.");
    std::process::exit(1);
}

/// 持有进程级资源。用户界面的临时状态由 GPUI 视图自行管理。
#[cfg(windows)]
struct AppContext {
    /// 用户偏好文件的绝对路径。
    config: std::path::PathBuf,
    /// 防止损坏的配置被默认值静默覆盖。
    writable: bool,
}

#[cfg(windows)]
impl AppContext {
    /// 配置保存失败时保留当前显示，并通知界面显示错误。
    fn save(&self, prefs: isola_core::Preferences) -> bool {
        if !self.writable || settings::save(&self.config, prefs).is_err() {
            tracing::warn!(target:"config","Failed to save preferences");
            return false;
        }
        tracing::info!(target:"time.clock",milliseconds=prefs.milliseconds,"Clock precision changed");
        true
    }
}

/// 装配系统窗口、数据目录、日志和时钟视图。
#[cfg(windows)]
fn main() {
    use gpui::{
        App, AppContext as _, Bounds, WindowBackgroundAppearance, WindowBounds, WindowKind,
        WindowOptions, point, px, size,
    };
    use raw_window_handle::HasWindowHandle;

    let Some(home) = std::env::home_dir() else {
        eprintln!("Home directory unavailable");
        std::process::exit(1);
    };
    let root = home.join(".lixx").join("isle");
    let _guard = logging::init(&root.join("logs"));
    tracing::info!(target:"app",version=env!("CARGO_PKG_VERSION"),"Application started");
    let config = root.join("config.toml");
    let loaded = settings::load(&config);
    let app = AppContext {
        config,
        writable: loaded.is_ok(),
    };
    if !app.writable {
        tracing::warn!(target:"config","Preferences unavailable, using defaults");
    }
    let prefs = loaded.unwrap_or_default();

    gpui_platform::application().run(move |cx: &mut App| {
        let Some(display) = cx.primary_display() else {
            tracing::error!(target:"platform.window","Primary display unavailable");
            cx.quit();
            return;
        };
        let area = display.visible_bounds();
        let extent = size(px(isola_ui::WIDTH), px(isola_ui::HEIGHT));
        let origin = point(
            area.origin.x + (area.size.width - extent.width) / 2.,
            area.origin.y + px(12.),
        );
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin,
                size: extent,
            })),
            titlebar: None,
            focus: false,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let result = cx.open_window(options, move |window, cx| {
            cx.new(|cx| {
                isola_ui::Island::new(
                    prefs,
                    move |p| app.save(p),
                    |window, boxes| {
                        HasWindowHandle::window_handle(window).is_ok_and(|handle| {
                            isola_platform::clip_window(handle, window.scale_factor(), boxes)
                        })
                    },
                    window,
                    cx,
                )
            })
        });
        cx.spawn(async move |cx| {
            if result.await.is_err() {
                tracing::error!(target:"platform.window","Failed to open island");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
    tracing::info!(target:"app","Application stopped");
}
