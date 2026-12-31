//! 将托盘、单实例、控制台和配置线程接入 GPUI 主线程。
//! 主岛拥有应用生命周期，设置窗口可独立关闭。
use super::runtime::{self, Event, Signal};
use crate::config;
use gpui::{
    App, AppContext as _, Bounds, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions, point, px, size,
};

use isola_platform::{Desktop, DesktopAction};
use isola_ui::{HEIGHT, Island, PAD, WIDTH};

use raw_window_handle::HasWindowHandle;
use std::{io, path::PathBuf, rc::Rc};

/// 控制台处理器只发送中断信号，退出动作由主线程完成。
pub fn run(
    path: PathBuf,
    interrupts: io::Result<Option<async_channel::Receiver<()>>>,
) -> io::Result<()> {
    let Some(desktop) = Desktop::start()? else {
        return Ok(());
    };
    let prefs = config::initialize(&path).unwrap_or_else(|error| {
        tracing::warn!(target:"config",%error,"Using built-in defaults");
        Default::default()
    });
    let (monitor, updates) = runtime::start(path, prefs.clone())?;
    let precise = prefs.time.milliseconds;
    tracing::info!(target:"app",version=env!("CARGO_PKG_VERSION"),"Application started");
    gpui_platform::application().run(move |cx: &mut App| {
        match interrupts {
            Ok(Some(rx)) => cx
                .spawn(async move |cx| {
                    if rx.recv().await.is_ok() {
                        cx.update(|cx| cx.quit());
                    }
                })
                .detach(),
            Err(_) => tracing::warn!(target:"app","Console interrupts unavailable"),
            Ok(None) => {}
        }
        let Some(display) = cx.primary_display() else {
            tracing::error!(target:"platform.window","Primary display unavailable");
            cx.quit();
            return;
        };
        let area = display.visible_bounds();
        let scale = isola_platform::primary_scale(display.bounds().size.width.into());
        let extent = size(px(WIDTH), px(HEIGHT));
        let origin = point(
            area.origin.x + (area.size.width - extent.width) / 2.,
            area.origin.y + px((f32::from(area.size.height) * 0.07 - PAD).max(0.)),
        );
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin,
                size: extent,
            })),
            titlebar: None,
            focus: false,
            show: false,
            kind: WindowKind::PopUp,
            inactive_frame_interval: None,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        use super::preferences_window::SettingsWindow;
        let current = Rc::new(std::cell::RefCell::new(prefs.clone()));
        let settings = Rc::new(std::cell::Cell::new(None::<gpui::WindowHandle<SettingsWindow>>));
        let initial = monitor.initial.clone();
        let controls = monitor.commands.clone();
        let timer = Rc::new(std::cell::Cell::new(
            isola_components::time::features::timer::State::Idle,
        ));
        let state = timer.clone();
        let commands = controls.clone();
        let alarms = Rc::new(std::cell::RefCell::new(Default::default()));
        let watch = Rc::new(std::cell::RefCell::new(Default::default()));
        let weather = Rc::new(std::cell::RefCell::new(isola_components::weather::Snapshot::default()));
        let weather_data = weather.clone();
        let weather_tx = controls.clone();
        let alarm_data = alarms.clone();
        let watch_data = watch.clone();
        let alarm_tx = controls.clone();
        let watch_tx = controls.clone();
        let result = cx.open_window(options, move |window, cx| {
            cx.new(|cx| {
                Island::new(
                    prefs,
                    isola_components::register_components(
                        isola_components::weather::Weather::new(weather_data, move |cmd| {
                            let _ = weather_tx.send(Signal::Weather(cmd));
                        }),
                        alarm_data,
                        move |a| {
                            let _ = alarm_tx.send(Signal::Alarm(a));
                        },
                        watch_data,
                        move |a| {
                            let _ = watch_tx.send(Signal::Watch(a, std::time::Instant::now()));
                        },
                        move || {
                            let _ = controls.send(Signal::Toggle);
                        },
                        state,
                        move |action, frozen| {
                            let _ = commands.send(Signal::Timer(action, frozen));
                        },
                    ),
                    initial,
                    |window, boxes| {
                        HasWindowHandle::window_handle(window).is_ok_and(|h| {
                            isola_platform::clip_window(h, window.scale_factor(), boxes)
                        })
                    },
                    window,
                    cx,
                )
            })
        });
        cx.spawn(async move |cx| {
            let Ok(handle) = result.await else {
                tracing::error!(target:"platform.window","Failed to open island");
                cx.update(|cx| cx.quit());
                return;
            };
            let main_id = gpui::AnyWindowHandle::from(handle).window_id();
            cx.update(|cx| {
                cx.on_window_closed(move |cx, id| {
                    if id == main_id {
                        cx.quit();
                    }
                }).detach();
            });
            // 首次显示与托盘恢复都必须先裁剪，失败时不能暴露整块透明窗口。
            if !matches!(
                handle.update(cx, |view, w, cx| {
                    let physical =
                        |n: gpui::Pixels| (f32::from(n) * scale).round() as i32;
                    if !HasWindowHandle::window_handle(w).is_ok_and(|h| {
                        isola_platform::place_window(
                            h,
                            physical(origin.x),
                            physical(origin.y),
                            physical(extent.width),
                            physical(extent.height),
                        )
                    }) || !view.prepare_show(w)
                    {
                        return false;
                    }
                    // 只采样一次，区分操作系统调整与组件自身宽度变化。
                    let initial_bounds = w.bounds();
                    let mut recorded = false;
                    cx.observe_window_activation(w, move |_, w, _| {
                        if !recorded && w.is_window_active() {
                            recorded = true;
                            let moved = w.bounds() != initial_bounds;
                            tracing::info!(target:"platform.window", moved, "First activation bounds checked");
                        }
                    }).detach();
                    let shown = HasWindowHandle::window_handle(w)
                        .is_ok_and(|h| isola_platform::show_window(h, true));
                    cx.notify();
                    shown
                }),
                Ok(true)
            ) {
                tracing::error!(target:"platform.window","Initial clipping or show failed");
                cx.update(|cx| cx.quit());
                return;
            }
            // 设计约定：成功取得 GPUI 窗口后才发布就绪；不能把子进程创建成功当成可用。
            let _ready = isola_platform::mark_ready()
                .map_err(|_| tracing::warn!(target:"app","Ready marker unavailable"));
            let tray = desktop
                .tray()
                .map(Rc::new)
                .map_err(|_| tracing::warn!(target:"platform.window","Tray unavailable"))
                .ok();
            if let Some(icon) = &tray {
                icon.reflect_precision(precise);
            }
            let menu = tray.clone();
            let opened = settings.clone();
            let latest = current.clone();
            cx.spawn(async move |cx| {
                while let Ok(event) = updates.recv().await {
                    let p = match event {
                        Event::Preferences(p) => *p,
                        Event::Alarm(data, strength) => {
                            if handle
                                .update(cx, |view, window, cx| {
                                    let duration = data.shake_ms;
                                    alarms.replace(data);
                                    view.content_changed(strength, duration, window, cx)
                                })
                                .is_err()
                            {
                                break;
                            }
                            continue;
                        }
                        Event::Watch(data) => {
                            if handle
                                .update(cx, |view, window, cx| {
                                    watch.replace(data);
                                    view.content_changed(0, 0, window, cx)
                                })
                                .is_err()
                            {
                                break;
                            }
                            continue;
                        }
                        Event::Timer(update) => {
                            if handle
                                .update(cx, |view, window, cx| {
                                    timer.set(update.state);
                                    let strength = match update.motion {
                                        isola_runtime::notice::Motion::Shake(n) => n,
                                        _ => 0,
                                    };
                                    view.content_changed(strength, 420, window, cx)
                                })
                                .is_err()
                            {
                                break;
                            }
                            continue;
                        }
                        Event::Weather(data) => {
                            let prefs = latest.borrow();
                            if prefs.weather.enabled && prefs.weather.demo == data.data.simulated
                                && (prefs.weather.demo || prefs.weather.location == data.data.location)
                                && handle.update(cx, |view, window, cx| {
                                    weather.borrow_mut().receive(*data);
                                    view.content_changed(0, 0, window, cx);
                                }).is_err()
                            {
                                break;
                            }
                            continue;
                        }
                        Event::Services(services) => {
                            if handle
                                .update(cx, |view, window, cx| {
                                    view.set_services(services, window, cx)
                                })
                                .is_err()
                            {
                                break;
                            }
                            continue;
                        }
                    };
                    latest.replace(p.clone());
                    if let Some(h) = opened.get() {
                        let _ = h.update(cx, |v, _, cx| {
                            v.prefs = p.clone();
                            cx.notify();
                        });
                    }
                    if let Some(icon) = &menu {
                        icon.reflect_precision(p.time.milliseconds);
                    }
                    if handle
                        .update(cx, |view, window, cx| view.apply(p, window, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
            let mut visible = true;
            while let Ok(action) = desktop.actions.recv().await {
                let next = match action {
                    DesktopAction::Settings => {
                        if !settings.get().is_some_and(|h| h.update(cx, |_, w, _| w.activate_window()).is_ok()) {
                            let tx = monitor.commands.clone();
                            let prefs = current.borrow().clone();
                            let options = cx.update(|cx| SettingsWindow::options(cx));
                            let result = cx.open_window(options, move |w, cx| {
                                cx.new(|cx| SettingsWindow::new(prefs, tx, w, cx))
                            }).await;
                            match result {
                                Ok(h) => settings.set(Some(h)),
                                Err(_) => tracing::warn!(target:"platform.window","Settings window unavailable"),
                            }
                        }
                        continue;
                    }
                    DesktopAction::Reload => {
                        let _ = monitor.commands.send(Signal::Reload);
                        continue;
                    }
                    DesktopAction::Precision => {
                        let _ = monitor.commands.send(Signal::Toggle);
                        continue;
                    }
                    DesktopAction::Quit => {
                        cx.update(|cx| cx.quit());
                        break;
                    }
                    DesktopAction::Show => true,
                    DesktopAction::Toggle => !visible,
                };
                match handle.update(cx, |view, window, cx| {
                    if next && !view.prepare_show(window) {
                        return false;
                    }
                    let ok = HasWindowHandle::window_handle(window)
                        .is_ok_and(|h| isola_platform::show_window(h, next));
                    if ok {
                        view.set_presented(next, cx);
                    }
                    ok
                }) {
                    Ok(true) => {
                        visible = next;
                        if let Some(icon) = &tray {
                            icon.reflect(visible);
                        }
                    }
                    Ok(false) => {
                        tracing::warn!(target:"platform.window","Failed to change visibility")
                    }
                    Err(_) => break,
                }
            }
            drop(_ready);
            drop(monitor);
            drop(desktop);
        })
        .detach();
    });
    tracing::info!(target:"app","Application stopped");
    Ok(())
}
