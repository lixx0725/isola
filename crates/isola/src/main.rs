#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Isola 入口。仅 Windows 发布，其他主机可单独运行配置与时间测试。
#[cfg(any(windows, test))]
mod cli;
#[cfg(any(windows, test))]
mod config;
#[cfg(windows)]
use config::live;
#[cfg(any(windows, test))]
use config::{holidays, settings};
#[cfg(any(windows, test))]
mod logging;
#[cfg(any(windows, test))]
mod runtime;

#[cfg(any(windows, test))]
mod storage;
#[cfg(any(windows, test))]
mod weather;

#[cfg(not(windows))]
fn main() {
    eprintln!("Isola requires Windows.");
    std::process::exit(1);
}

/// 装配系统窗口、数据目录、日志和时钟视图。
#[cfg(windows)]
fn main() {
    use gpui::{
        App, AppContext as _, Bounds, WindowBackgroundAppearance, WindowBounds, WindowKind,
        WindowOptions, point, px, size,
    };
    use raw_window_handle::HasWindowHandle;

    use isola_platform::{Desktop, DesktopAction};
    if std::env::args_os().len() > 1 {
        let _ = isola_platform::console_interrupts();
        cli::run();
        return;
    }
    // 第二个进程只唤醒已有窗口，不写配置，也不注册控制台处理器。
    let desktop = match Desktop::start() {
        Ok(Some(desktop)) => desktop,
        Ok(None) => return,
        Err(error) => {
            eprintln!(
                "Failed to initialize single instance ({:?})",
                error.raw_os_error()
            );
            std::process::exit(1);
        }
    };
    let interrupts = isola_platform::console_interrupts();
    let Some(home) = std::env::home_dir() else {
        eprintln!("Home directory unavailable");
        std::process::exit(1);
    };
    let root = home.join(".lixx").join("isola");
    let preview_path = root.join("runtime/mock/motion");
    let _ = std::fs::remove_file(&preview_path);
    let _guard = logging::init(&root.join("logs"));
    tracing::info!(target: "app", version = env!("CARGO_PKG_VERSION"), "Application started");
    let config = root.join("config.toml");
    let loaded = settings::initialize(&config, false).and_then(|_| settings::load(&config));
    if loaded.is_err() {
        tracing::warn!(target: "config", "Preferences unavailable, using defaults");
    }
    let mut prefs = loaded.unwrap_or_default();
    if let Ok(last) = storage::Store::open(&root.join("data/isola.db"))
        .and_then(|db| db.last_timer(prefs.time.timer.last_seconds))
    {
        prefs.time.timer.last_seconds = last;
    }
    let mut files = holidays::AnnualFiles::default();
    let holidays = files
        .refresh(&root.join("data/holidays/cn"))
        .unwrap_or_default();
    let (monitor, updates) = live::start(&root, files, prefs.clone());
    let (_runtime, client) = runtime::start_with_calendar(
        root.join("data").join("isola.db"),
        prefs.time.alarm,
        holidays.clone(),
    );
    let (weather, forecasts) = weather::start(root.join("data/weather"), prefs.weather.clone());
    let button = weather.clone();
    let sync_weather = weather.clone();
    let scheduler = client.actions.clone();

    gpui_platform::application().run(move |cx: &mut App| {
        // 控制台线程不能直接操作窗口。正常退出会释放日志守卫。
        match interrupts {
            Ok(Some(rx)) => cx
                .spawn(async move |cx| {
                    if rx.recv().await.is_ok() {
                        tracing::info!(target: "app", "Console interrupt received");
                        cx.update(|cx| cx.quit());
                    }
                })
                .detach(),
            Ok(None) => {}
            Err(_) => tracing::warn!(target: "app", "Console interrupt handler unavailable"),
        }
        let Some(display) = cx.primary_display() else {
            tracing::error!(target: "platform.window", "Primary display unavailable");
            cx.quit();
            return;
        };
        let area = display.visible_bounds();
        let mut placement = (prefs.island.scale, prefs.island.top_percent);
        let extent = size(
            px(isola_ui::WIDTH * placement.0),
            px(isola_ui::HEIGHT * placement.0),
        );
        let origin = point(
            area.origin.x + (area.size.width - extent.width) / 2.,
            area.origin.y + px(isola_ui::window_top(area.size.height.into(), &prefs)),
        );
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin,
                size: extent,
            })),
            titlebar: None,
            focus: false,
            kind: WindowKind::PopUp,
            // 桌面常驻岛通常不持有焦点。动画按需申请帧，保留低电量与温控限速。
            inactive_frame_interval: None,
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
                    isola_ui::Services {
                        client,
                        refresh_weather: Box::new(move |manual| {
                            let _ = button.send(if manual {
                                weather::Request::Refresh
                            } else {
                                weather::Request::Inspect
                            });
                        }),
                        holidays,
                        animations: isola_platform::animations_enabled,
                        quiet: isola_platform::quiet_mode,
                    },
                    prefs,
                    move |id, source, value| {
                        if settings::commit(&config, id, source, Some(value)).is_err() {
                            tracing::warn!(target:"config","Failed to save preference");
                            return false;
                        }
                        tracing::info!(target:"config","Preference saved");
                        true
                    },
                    |window, boxes| {
                        HasWindowHandle::window_handle(window).is_ok_and(|handle| {
                            isola_platform::clip_window(handle, window.scale_factor(), boxes)
                        })
                    },
                    |window| {
                        HasWindowHandle::window_handle(window)
                            .is_ok_and(isola_platform::outside_press)
                    },
                    window,
                    cx,
                )
            })
        });
        cx.spawn(async move |cx| {
            let Ok(handle) = result.await else {
                tracing::error!(target: "platform.window", "Failed to open island");
                cx.update(|cx| cx.quit());
                return;
            };
            cx.spawn(async move |cx| {
                while let Ok((data, notify)) = forecasts.recv().await {
                    if handle
                        .update(cx, |view, _, cx| view.apply_weather(data, notify, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
            cx.spawn(async move |cx| {
                while let Ok(update) = updates.recv().await {
                    if handle
                        .update(cx, |view, window, cx| match update {
                            live::Update::Preferences(p) => {
                                let _ =
                                    sync_weather.send(weather::Request::Apply(p.weather.clone()));
                                place(window, cx, &p, &mut placement);
                                view.apply_preferences(*p, cx);
                            }
                            live::Update::Holidays(h) => {
                                let action =
                                    isola_core::scheduler::Action::Calendar(Box::new(h.clone()));
                                let _ = scheduler.send(action);
                                view.apply_holidays(h, cx);
                            }
                            live::Update::Birthday(year) => view.celebrate(year, cx),
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
            // 托盘与窗口同线程，事件回调只入队。不可见时依旧消费再次启动信号。
            let tray = desktop
                .tray()
                .map_err(|_| tracing::warn!(target: "platform.window", "Tray unavailable"))
                .ok();
            let mut visible = true;
            while let Ok(action) = desktop.actions.recv().await {
                let next = match action {
                    DesktopAction::Reload => {
                        if let Ok(name) = std::fs::read_to_string(&preview_path) {
                            let _ = std::fs::remove_file(&preview_path);
                            if let Ok(effect) =
                                serde_json::from_value(serde_json::Value::String(name))
                            {
                                let _ = handle
                                    .update(cx, |view, _, cx| view.preview_motion(effect, cx));
                            }
                        }
                        monitor.reload();
                        let _ = weather.send(weather::Request::Check);
                        continue;
                    }
                    DesktopAction::Privacy => {
                        if let Ok(active) = handle.update(cx, |view, _, cx| view.toggle_privacy(cx))
                            && let Some(icon) = &tray
                        {
                            icon.reflect_privacy(active);
                        }
                        continue;
                    }
                    DesktopAction::Quit => {
                        cx.update(|cx| cx.quit());
                        break;
                    }
                    DesktopAction::Show => true,
                    DesktopAction::Toggle => !visible,
                };
                let applied = handle.update(cx, |view, window, cx| {
                    let ok = HasWindowHandle::window_handle(window)
                        .is_ok_and(|hwnd| isola_platform::show_window(hwnd, next));
                    if ok {
                        view.set_presented(next, cx);
                    }
                    ok
                });
                match applied {
                    Ok(true) => {
                        visible = next;
                        if let Some(icon) = &tray {
                            icon.reflect(visible);
                        }
                    }
                    Ok(false) => {
                        tracing::warn!(target: "platform.window", "Failed to change visibility")
                    }
                    Err(_) => break,
                }
            }
        })
        .detach();
    });
    tracing::info!(target: "app", "Application stopped");
}

/// 仅当布局设置变化时移动窗口。失败时保留旧位置供下次重试。
#[cfg(windows)]
fn place(
    window: &gpui::Window,
    cx: &gpui::App,
    p: &isola_core::Preferences,
    placement: &mut (f32, u16),
) {
    use raw_window_handle::HasWindowHandle;
    let next = (p.island.scale, p.island.top_percent);
    if next == *placement {
        return;
    }
    let Some(display) = cx.primary_display() else {
        return;
    };
    let area = display.visible_bounds();
    let width = isola_ui::WIDTH * next.0;
    let rect = [
        f32::from(area.origin.x) + (f32::from(area.size.width) - width) / 2.,
        f32::from(area.origin.y) + isola_ui::window_top(area.size.height.into(), p),
        width,
        isola_ui::HEIGHT * next.0,
    ];
    if HasWindowHandle::window_handle(window)
        .is_ok_and(|h| isola_platform::place_window(h, window.scale_factor(), rect))
    {
        *placement = next;
    } else {
        tracing::warn!(target:"platform.window","Window placement failed");
    }
}
