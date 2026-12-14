mod beep;
mod k;
mod m;
mod reflex_game;
mod shell;
mod theme;
mod tray;
mod ui;
mod workspace;

use fs2::FileExt;
use gpui::prelude::*;
use gpui::{Bounds, Entity, SharedString, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use shell::RootView;
use tray::{TRAY_AVAILABLE, create_tray};
use workspace::Workspace;

/// Directory for per-session runtime files (lock + socket).
fn runtime_dir() -> std::path::PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

fn instance_lock_path() -> std::path::PathBuf {
    runtime_dir().join("mauvewyrm.lock")
}

#[cfg(unix)]
fn instance_socket_path() -> std::path::PathBuf {
    runtime_dir().join("mauvewyrm.sock")
}

enum InstanceLock {
    /// Lock held; the file must stay alive for the process lifetime
    /// (the OS releases the flock when the process exits).
    Acquired(std::fs::File),
    /// Another instance holds the lock.
    AlreadyRunning,
    /// Lock could not be taken for a non-contention reason; the
    /// caller warns and proceeds unlocked.
    Unavailable,
}

/// Try to become the only running instance.
fn try_acquire_instance_lock(path: &std::path::Path) -> InstanceLock {
    use std::io::{Seek, SeekFrom, Write};
    let mut file = match std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
    {
        Ok(file) => file,
        Err(e) => {
            eprintln!(
                "warning: could not open instance lock {}: {e}",
                path.display()
            );
            return InstanceLock::Unavailable;
        }
    };
    match file.try_lock_exclusive() {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
            return InstanceLock::AlreadyRunning;
        }
        Err(e) => {
            eprintln!(
                "warning: could not lock instance file {}: {e}",
                path.display()
            );
            return InstanceLock::Unavailable;
        }
    }
    let _ = file.set_len(0);
    let _ = file.seek(SeekFrom::Start(0));
    let _ = writeln!(file, "{}", std::process::id());
    InstanceLock::Acquired(file)
}

#[cfg(unix)]
fn signal_running_instance() {
    let _ = std::os::unix::net::UnixStream::connect(instance_socket_path());
}

#[cfg(unix)]
fn bind_instance_listener() -> Option<std::os::unix::net::UnixListener> {
    let path = instance_socket_path();
    let _ = std::fs::remove_file(&path);
    let listener = std::os::unix::net::UnixListener::bind(path).ok()?;
    listener.set_nonblocking(true).ok()?;
    Some(listener)
}

static INSTANCE_LOCK: std::sync::OnceLock<std::fs::File> = std::sync::OnceLock::new();

fn main() {
    match try_acquire_instance_lock(&instance_lock_path()) {
        InstanceLock::Acquired(file) => {
            let _ = INSTANCE_LOCK.set(file);
        }
        InstanceLock::AlreadyRunning => {
            #[cfg(unix)]
            signal_running_instance();
            eprintln!("mauvewyrm is already running");
            return;
        }
        InstanceLock::Unavailable => {}
    }
    #[cfg(unix)]
    let instance_listener = bind_instance_listener();

    // On Linux the tray needs a running GTK event loop for its
    // AppIndicator D-Bus registration to complete; gpui's loop never
    // pumps GTK, so the tray lives on its own thread (upstream
    // tray-icon pattern for non-GTK toolkits).
    #[cfg(target_os = "linux")]
    std::thread::spawn(|| {
        if gtk::init().is_err() {
            eprintln!("gtk init failed; system tray disabled");
            return;
        }
        let tray = create_tray();
        if tray.is_some() {
            TRAY_AVAILABLE.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        let _tray = tray;
        gtk::glib::MainLoop::new(None, false).run();
    });

    let app = gpui_platform::application().with_quit_mode(gpui::QuitMode::Explicit);
    app.run(|cx: &mut gpui::App| {
        cx.text_system()
            .add_fonts(vec![std::borrow::Cow::Borrowed(include_bytes!(
                "../assets/fonts/mauvewyrm-icons.ttf"
            ))])
            .expect("failed to register bundled icon font");
        cx.bind_keys([
            gpui::KeyBinding::new("backspace", ui::Backspace, Some("TextInput")),
            gpui::KeyBinding::new("delete", ui::Delete, Some("TextInput")),
            gpui::KeyBinding::new("left", ui::Left, Some("TextInput")),
            gpui::KeyBinding::new("right", ui::Right, Some("TextInput")),
            gpui::KeyBinding::new("shift-left", ui::SelectLeft, Some("TextInput")),
            gpui::KeyBinding::new("shift-right", ui::SelectRight, Some("TextInput")),
            gpui::KeyBinding::new("home", ui::Home, Some("TextInput")),
            gpui::KeyBinding::new("end", ui::End, Some("TextInput")),
            gpui::KeyBinding::new("cmd-a", ui::SelectAll, Some("TextInput")),
            gpui::KeyBinding::new("cmd-v", ui::Paste, Some("TextInput")),
            gpui::KeyBinding::new("cmd-c", ui::Copy, Some("TextInput")),
            gpui::KeyBinding::new("cmd-x", ui::Cut, Some("TextInput")),
        ]);
        let workspace = cx.new(|_| Workspace::new());

        // App-level background loop: drains tray events and polls the
        // music streamer. Lives independently of any window, so the
        // app keeps running (and music keeps playing) with no window.
        let workspace_bg = workspace.clone();
        let task = cx.spawn(move |cx: &mut gpui::AsyncApp| {
            let cx = cx.clone();
            async move {
                let mut cx = cx.clone();
                let mut tick: u64 = 0;
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(62))
                        .await;
                    tick += 1;
                    if tick.is_multiple_of(32) {
                        let detected = k::k681::transport::detect_k681();
                        // Drop a cached connection of the other transport
                        // kind (e.g. dongle cached, cable now plugged in).
                        let stale = matches!(
                            (&detected, k::k681::transport::connection_is_dongle()),
                            (
                                Some(k::k681::transport::DetectedDevice::Wired(_)),
                                Some(true),
                            ) | (
                                Some(k::k681::transport::DetectedDevice::Dongle(_)),
                                Some(false),
                            )
                        );
                        if stale {
                            k::k681::transport::drop_connection();
                        }
                        workspace_bg.update(&mut cx, |ws, cx| {
                            let name = detected.as_ref().map(|d| d.name().to_string());
                            if ws.device_name != name {
                                ws.device_name = name;
                                if matches!(
                                    detected,
                                    Some(k::k681::transport::DetectedDevice::Bluetooth(_))
                                ) {
                                    ws.status =
                                        k::k681::transport::TransportError::BluetoothUnsupported
                                            .to_string();
                                }
                                cx.notify();
                            }
                        });
                    }
                    let debounced =
                        workspace_bg.update(&mut cx, |ws, _cx| ws.take_debounced_writes());
                    if let Some(writes) = debounced {
                        let result = (|| -> k::k681::transport::Result<()> {
                            if let Some(table) = &writes.fx_table {
                                k::k681::transport::write_rgb(table)?;
                            }
                            if let Some(block) = &writes.led_block {
                                k::k681::transport::write_led(block)?;
                            }
                            Ok(())
                        })();
                        match result {
                            Ok(()) => {
                                if writes.led_before.is_some() {
                                    workspace_bg.update(&mut cx, |ws, cx| {
                                        if ws.led_block.as_ref() == writes.led_before.as_ref()
                                            && let Some(block) = &writes.led_block
                                        {
                                            ws.set_led_block(block.clone());
                                            cx.notify();
                                        }
                                    });
                                }
                            }
                            Err(e) => {
                                workspace_bg.update(&mut cx, |ws, cx| {
                                    ws.fail(e);
                                    cx.notify();
                                });
                            }
                        }
                    }
                    workspace_bg.update(&mut cx, |ws, cx| {
                        ws.advance_preview(cx);
                    });
                    #[cfg(unix)]
                    if let Some(listener) = &instance_listener
                        && let Ok((_stream, _addr)) = listener.accept()
                    {
                        let (visible, handle) = workspace_bg
                            .update(&mut cx, |ws, _cx| (ws.window_visible, ws.window_handle));
                        if visible {
                            if let Some(handle) = handle {
                                let _ = handle.update(&mut cx, |_, window, _| {
                                    window.activate_window();
                                });
                            }
                        } else {
                            let workspace_open = workspace_bg.clone();
                            workspace_bg.update(&mut cx, |_ws, cx| {
                                open_main_window(cx, workspace_open);
                            });
                        }
                    }
                    while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                        match event.id.as_ref() {
                            "open" => {
                                let (visible, handle) = workspace_bg.update(&mut cx, |ws, _cx| {
                                    (ws.window_visible, ws.window_handle)
                                });
                                if visible {
                                    if let Some(handle) = handle {
                                        let _ = handle.update(&mut cx, |_, window, _| {
                                            window.activate_window();
                                        });
                                    }
                                } else {
                                    let workspace_open = workspace_bg.clone();
                                    workspace_bg.update(&mut cx, |_ws, cx| {
                                        open_main_window(cx, workspace_open);
                                    });
                                }
                            }
                            "quit" => {
                                workspace_bg.update(&mut cx, |ws, _cx| {
                                    ws.quit_requested = true;
                                });
                                cx.update(|cx| cx.quit());
                            }
                            _ => {}
                        }
                    }
                    while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
                        if let tray_icon::TrayIconEvent::Click {
                            button: tray_icon::MouseButton::Left,
                            button_state: tray_icon::MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let (visible, handle) = workspace_bg
                                .update(&mut cx, |ws, _cx| (ws.window_visible, ws.window_handle));
                            if visible {
                                if let Some(handle) = handle {
                                    let _ = handle.update(&mut cx, |_, window, _| {
                                        window.remove_window();
                                    });
                                }
                                workspace_bg.update(&mut cx, |ws, cx| {
                                    ws.window_visible = false;
                                    cx.notify();
                                });
                            } else {
                                let workspace_toggle = workspace_bg.clone();
                                workspace_bg.update(&mut cx, |_ws, cx| {
                                    open_main_window(cx, workspace_toggle);
                                });
                            }
                        }
                    }
                    workspace_bg.update(&mut cx, |ws, cx| {
                        if let Some(error) = ws.music_streamer.as_ref().and_then(|s| s.take_error())
                        {
                            ws.music_streamer = None;
                            ws.music_preview = None;
                            ws.music_levels = [0; k::k681::music::BAND_COUNT];
                            ws.fail_with("Music error", error);
                            cx.notify();
                        }
                        let snapshot = ws
                            .music_streamer
                            .as_ref()
                            .map(|s| (s.latest_frame(), s.latest_bands()));
                        if let Some((frame, bands)) = snapshot
                            && (ws.music_preview != Some(frame) || ws.music_levels != bands)
                        {
                            ws.music_preview = Some(frame);
                            ws.music_levels = bands;
                            cx.notify();
                        }
                    });
                }
            }
        });
        task.detach();

        // Fast Preview animation loop: advances the effect sim by
        // wall-clock elapsed time at display cadence; the slow
        // poll loop above handles transport and device presence.
        let workspace_preview = workspace.clone();
        cx.spawn(move |cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(16))
                        .await;
                    workspace_preview.update(&mut cx, |ws, cx| {
                        ws.advance_preview(cx);
                    });
                }
            }
        })
        .detach();

        // Quit when the last window closes only if quitting was
        // requested (or no tray exists to reopen from).
        let workspace_for_quit = workspace.clone();
        cx.on_window_closed(move |cx, _window_id| {
            let should_quit = {
                let ws = workspace_for_quit.read(cx);
                ws.quit_requested || !TRAY_AVAILABLE.load(std::sync::atomic::Ordering::SeqCst)
            };
            if should_quit && cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        open_main_window(cx, workspace);
        cx.activate(true);
    });
}

fn open_main_window(cx: &mut gpui::App, workspace: Entity<Workspace>) {
    let bounds = Bounds::centered(
        None,
        size(px(theme::WINDOW_WIDTH), px(theme::WINDOW_HEIGHT)),
        cx,
    );
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from("Mauvewyrm")),
                appears_transparent: false,
                traffic_light_position: None,
            }),
            ..Default::default()
        },
        move |window, cx| {
            window.activate_window();
            window.refresh();
            let view = cx.new(|cx| RootView::with_workspace(workspace.clone(), cx));
            #[cfg(not(target_os = "linux"))]
            if !TRAY_AVAILABLE.load(std::sync::atomic::Ordering::SeqCst)
                && let Some(tray) = create_tray()
            {
                TRAY_AVAILABLE.store(true, std::sync::atomic::Ordering::SeqCst);
                // Keep the tray alive for the app's lifetime.
                Box::leak(Box::new(tray));
            }
            view.update(cx, |root, cx| {
                root.workspace.update(cx, |ws, _cx| {
                    ws.window_handle = Some(window.window_handle());
                    ws.window_visible = true;
                });
            });
            {
                let view_for_close = view.clone();
                window.on_window_should_close(cx, move |_window, cx| {
                    view_for_close.update(cx, |root, cx| {
                        root.workspace.update(cx, |ws, cx| {
                            ws.window_visible = false;
                            cx.notify();
                        });
                    });
                    // Always destroy the window; the app-level
                    // on_window_closed handler decides whether to quit.
                    true
                });
            }
            let handle = view.clone();
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(250))
                        .await;
                    handle.update(cx, |_, cx| cx.notify());
                })
                .detach();
            view
        },
    )
    .detach_and_log_err(cx);
}

#[cfg(all(test, unix))]
mod tests {
    use super::{InstanceLock, try_acquire_instance_lock};

    #[test]
    fn second_lock_attempt_fails_while_first_is_held() {
        let path = std::env::temp_dir().join(format!(
            "mauvewyrm-test-{}-{}.lock",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let first = try_acquire_instance_lock(&path);
        assert!(matches!(first, InstanceLock::Acquired(_)));
        let second = try_acquire_instance_lock(&path);
        assert!(matches!(second, InstanceLock::AlreadyRunning));
        drop(first);
        let third = try_acquire_instance_lock(&path);
        assert!(matches!(third, InstanceLock::Acquired(_)));
        let _ = std::fs::remove_file(&path);
    }
}
