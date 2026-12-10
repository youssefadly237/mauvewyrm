mod k;
mod m;

use gpui::prelude::*;
use gpui::{
    Bounds, Context, Entity, InteractiveElement, IntoElement, Render, RenderOnce, SharedString,
    Styled, TitlebarOptions, Window, WindowBounds, WindowOptions, px, size,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum DeviceKind {
    K681,
    M725,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DeviceTab {
    Preview,
    Mapping,
    Macros,
    Rgb,
    Effects,
    Settings,
}

impl DeviceKind {
    fn tabs(self) -> &'static [DeviceTab] {
        match self {
            DeviceKind::K681 => &[
                DeviceTab::Preview,
                DeviceTab::Mapping,
                DeviceTab::Macros,
                DeviceTab::Rgb,
                DeviceTab::Effects,
                DeviceTab::Settings,
            ],
            DeviceKind::M725 => &[
                DeviceTab::Preview,
                DeviceTab::Mapping,
                DeviceTab::Macros,
                DeviceTab::Settings,
            ],
        }
    }
}

fn tab_label(tab: DeviceTab) -> &'static str {
    match tab {
        DeviceTab::Preview => "Preview",
        DeviceTab::Mapping => "Mapping",
        DeviceTab::Macros => "Macros",
        DeviceTab::Rgb => "RGB",
        DeviceTab::Effects => "Effects",
        DeviceTab::Settings => "Settings",
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Profile {
    name: String,
    device: String,
    #[serde(default)]
    led: Vec<u8>,
    #[serde(default)]
    matrix: Vec<u8>,
    #[serde(default)]
    rgb: Vec<u8>,
}

struct Workspace {
    active_device: DeviceKind,
    active_tab: DeviceTab,
    sidebar_open: bool,
    profiles: Vec<Profile>,
    selected_profile: Option<usize>,
    status: String,
}

impl Workspace {
    fn new() -> Self {
        let profiles = Self::load_profiles();
        let selected_profile = if profiles.is_empty() { None } else { Some(0) };
        Self {
            active_device: DeviceKind::K681,
            active_tab: DeviceTab::Preview,
            sidebar_open: true,
            profiles,
            selected_profile,
            status: "Idle".to_string(),
        }
    }

    fn device_key(device: DeviceKind) -> &'static str {
        match device {
            DeviceKind::K681 => "K681",
            DeviceKind::M725 => "M725",
        }
    }

    fn profiles_path() -> std::path::PathBuf {
        let base = std::env::var("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| {
                let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                std::path::PathBuf::from(home).join(".config")
            });
        base.join("mauvewyrm").join("profiles.json")
    }

    fn load_profiles() -> Vec<Profile> {
        std::fs::read_to_string(Self::profiles_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| {
                vec![Profile {
                    name: "Default".to_string(),
                    device: "K681".to_string(),
                    led: Vec::new(),
                    matrix: Vec::new(),
                    rgb: Vec::new(),
                }]
            })
    }

    fn save_profiles(&self) {
        let path = Self::profiles_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.profiles) {
            let _ = std::fs::write(path, json);
        }
    }
}

struct RootView {
    workspace: Entity<Workspace>,
    sidebar: Entity<Sidebar>,
    tabbar: Entity<TabBar>,
}

impl RootView {
    fn new(cx: &mut Context<Self>) -> Self {
        let workspace = cx.new(|_cx| Workspace::new());
        let sidebar = cx.new(|cx| {
            let sub = cx.observe(&workspace, |_, _, cx| cx.notify());
            sub.detach();
            Sidebar {
                workspace: workspace.clone(),
            }
        });
        let tabbar = cx.new(|cx| {
            let sub = cx.observe(&workspace, |_, _, cx| cx.notify());
            sub.detach();
            TabBar {
                workspace: workspace.clone(),
            }
        });
        let sub = cx.observe(&workspace, |_, _, cx| cx.notify());
        sub.detach();
        Self {
            workspace,
            sidebar,
            tabbar,
        }
    }
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ws = self.workspace.read(cx);
        let sidebar_open = ws.sidebar_open;
        let active_device = ws.active_device;
        let active_tab = ws.active_tab;
        let status = ws.status.clone();

        let available_w_raw: f32 = window.bounds().size.width.into();
        let mut available_w = available_w_raw;
        if sidebar_open {
            available_w -= 220.0;
        }
        let available_w = (available_w - 48.0).max(320.0);
        let scale = (available_w / k::k681::layout::CANVAS_W).clamp(0.55, 2.2);

        gpui::div()
            .size_full()
            .flex()
            .flex_col()
            .bg(gpui::rgb(0x101014))
            .text_color(gpui::rgb(0xe0e0e0))
            .child(
                gpui::div()
                    .h(px(48.))
                    .px_4()
                    .flex()
                    .items_center()
                    .gap_3()
                    .bg(gpui::rgb(0x18181c))
                    .border_b_1()
                    .border_color(gpui::rgb(0x2a2a2e))
                    .child(
                        gpui::div()
                            .id(SharedString::from("hamburger"))
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .bg(gpui::rgb(0x2a2a3a))
                            .cursor_pointer()
                            .child("☰")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.workspace.update(cx, |ws, cx| {
                                    ws.sidebar_open = !ws.sidebar_open;
                                    cx.notify();
                                });
                            })),
                    )
                    .child(gpui::div().text_xl().child("Mauvewyrm")),
            )
            .child(
                gpui::div()
                    .flex()
                    .flex_1()
                    .child(if sidebar_open {
                        self.sidebar.clone().into_any_element()
                    } else {
                        gpui::div().w(px(0.)).into_any_element()
                    })
                    .child(
                        gpui::div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(self.tabbar.clone())
                            .child(
                                gpui::div().flex_1().p_4().overflow_hidden().child(
                                    match active_tab {
                                        DeviceTab::Preview => match active_device {
                                            DeviceKind::K681 => gpui::div()
                                                .flex()
                                                .justify_center()
                                                .child(KeyboardPreview { scale })
                                                .into_any_element(),
                                            DeviceKind::M725 => gpui::div()
                                                .child("Mouse support is deferred.")
                                                .into_any_element(),
                                        },
                                        DeviceTab::Mapping => gpui::div()
                                            .child("Key/button mapping workspace (coming soon).")
                                            .into_any_element(),
                                        DeviceTab::Macros => gpui::div()
                                            .child("Advanced macros workspace (coming soon).")
                                            .into_any_element(),
                                        DeviceTab::Rgb => gpui::div()
                                            .child("Per-key RGB editing (coming soon).")
                                            .into_any_element(),
                                        DeviceTab::Effects => gpui::div()
                                            .child("Effects and advanced settings (coming soon).")
                                            .into_any_element(),
                                        DeviceTab::Settings => gpui::div()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child("Device settings (coming soon).")
                                            .child(capture_flash_row(self.workspace.clone()))
                                            .child(
                                                gpui::div()
                                                    .id(SharedString::from("probe-device"))
                                                    .px_3()
                                                    .py_1()
                                                    .rounded_sm()
                                                    .bg(gpui::rgb(0x2a2a3a))
                                                    .cursor_pointer()
                                                    .child("Probe device")
                                                    .on_click(cx.listener(
                                                        |this, _, window, cx| {
                                                            this.workspace.update(cx, |ws, cx| {
                                                                ws.status =
                                                                    "Probing...".to_string();
                                                                cx.notify();
                                                            });
                                                            let workspace = this.workspace.clone();
                                                            window
                                                                .spawn(cx, async move |cx| {
                                                                    let msg =
                                                                match k::k681::transport::read_led()
                                                                {
                                                                    Ok(data) => format!(
                                                                        "LED ({} bytes): {}",
                                                                        data.len(),
                                                                        hex_preview(&data, 24)
                                                                    ),
                                                                    Err(err) => {
                                                                        format!("Error: {err}")
                                                                    }
                                                                };
                                                                    workspace.update(
                                                                        cx,
                                                                        |ws, cx| {
                                                                            ws.status = msg;
                                                                            cx.notify();
                                                                        },
                                                                    );
                                                                })
                                                                .detach();
                                                        },
                                                    )),
                                            )
                                            .child(
                                                gpui::div()
                                                    .text_sm()
                                                    .text_color(gpui::rgb(0x808090))
                                                    .child("Diagnostic output"),
                                            )
                                            .child(
                                                gpui::div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        gpui::div()
                                                            .flex_1()
                                                            .bg(gpui::rgb(0x0a0a0f))
                                                            .border_1()
                                                            .border_color(gpui::rgb(0x2a2a2e))
                                                            .rounded_sm()
                                                            .px_2()
                                                            .py_1()
                                                            .font_family("monospace")
                                                            .text_color(gpui::rgb(0xd0d0e0))
                                                            .overflow_hidden()
                                                            .child(status.clone()),
                                                    )
                                                    .child(
                                                        gpui::div()
                                                            .id(SharedString::from("copy-status"))
                                                            .px_2()
                                                            .py_1()
                                                            .rounded_sm()
                                                            .bg(gpui::rgb(0x2a2a3a))
                                                            .cursor_pointer()
                                                            .text_xs()
                                                            .child("Copy")
                                                            .on_click({
                                                                let value = status.clone();
                                                                move |_e, _w, cx| {
                                                                    cx.write_to_clipboard(
                                                                    gpui::ClipboardItem::new_string(
                                                                        value.clone(),
                                                                    ),
                                                                );
                                                                }
                                                            }),
                                                    ),
                                            )
                                            .child(factory_reset_button(self.workspace.clone()))
                                            .into_any_element(),
                                    },
                                ),
                            ),
                    ),
            )
    }
}

struct Sidebar {
    workspace: Entity<Workspace>,
}

impl Render for Sidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ws = self.workspace.read(cx);
        let active_device = ws.active_device;
        let selected_profile = ws.selected_profile;
        let device_profiles: Vec<(usize, Profile)> = ws
            .profiles
            .iter()
            .cloned()
            .enumerate()
            .filter(|(_, p)| p.device == Workspace::device_key(ws.active_device))
            .collect();

        let profile_rows =
            gpui::div()
                .flex()
                .flex_col()
                .gap_1()
                .children(device_profiles.into_iter().map(|(i, p)| {
                    let is_selected = selected_profile == Some(i);
                    let base = gpui::div()
                        .id(SharedString::from(format!("profile-{i}")))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .child(p.name.clone())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let index = i;
                            this.workspace.update(cx, |ws, cx| {
                                ws.selected_profile = Some(index);
                                cx.notify();
                            });
                        }));
                    if is_selected {
                        base.bg(gpui::rgb(0x3a5a8a)).text_color(gpui::rgb(0xffffff))
                    } else {
                        base.bg(gpui::rgb(0x202030)).text_color(gpui::rgb(0xc0c0d0))
                    }
                }));

        gpui::div()
            .w(px(220.))
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(gpui::rgb(0x14141a))
            .border_r_1()
            .border_color(gpui::rgb(0x2a2a2e))
            .child(
                gpui::div()
                    .text_sm()
                    .text_color(gpui::rgb(0x808090))
                    .child("Devices"),
            )
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(device_row(
                        DeviceKind::K681,
                        active_device,
                        self.workspace.clone(),
                    ))
                    .child(device_row(
                        DeviceKind::M725,
                        active_device,
                        self.workspace.clone(),
                    )),
            )
            .child(
                gpui::div()
                    .text_sm()
                    .text_color(gpui::rgb(0x808090))
                    .child("Profiles"),
            )
            .child(profile_rows.into_any_element())
            .child(
                gpui::div()
                    .flex()
                    .gap_2()
                    .child(
                        gpui::div()
                            .id(SharedString::from("new-profile"))
                            .px_3()
                            .py_1()
                            .rounded_sm()
                            .bg(gpui::rgb(0x2a2a3a))
                            .cursor_pointer()
                            .child("+ New")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.workspace.update(cx, |ws, cx| {
                                    let device =
                                        Workspace::device_key(ws.active_device).to_string();
                                    ws.profiles.push(Profile {
                                        name: "New profile".to_string(),
                                        device,
                                        led: Vec::new(),
                                        matrix: Vec::new(),
                                        rgb: Vec::new(),
                                    });
                                    ws.selected_profile = Some(ws.profiles.len() - 1);
                                    ws.save_profiles();
                                    cx.notify();
                                });
                            })),
                    )
                    .child(
                        gpui::div()
                            .id(SharedString::from("delete-profile"))
                            .px_3()
                            .py_1()
                            .rounded_sm()
                            .bg(gpui::rgb(0x2a2a3a))
                            .cursor_pointer()
                            .child("Delete")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.workspace.update(cx, |ws, cx| {
                                    if let Some(idx) = ws.selected_profile
                                        && idx < ws.profiles.len()
                                    {
                                        ws.profiles.remove(idx);
                                        ws.selected_profile = if ws.profiles.is_empty() {
                                            None
                                        } else {
                                            Some(idx.saturating_sub(1))
                                        };
                                        ws.save_profiles();
                                        cx.notify();
                                    }
                                });
                            })),
                    ),
            )
    }
}

struct TabBar {
    workspace: Entity<Workspace>,
}

impl Render for TabBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ws = self.workspace.read(cx);
        let active_tab = ws.active_tab;
        let active_device = ws.active_device;
        gpui::div()
            .flex()
            .gap_1()
            .px_3()
            .py_2()
            .bg(gpui::rgb(0x16161a))
            .border_b_1()
            .border_color(gpui::rgb(0x2a2a2e))
            .children(active_device.tabs().iter().map(|tab| {
                let active = active_tab == *tab;
                let workspace = self.workspace.clone();
                let label = tab_label(*tab);
                gpui::div()
                    .id(SharedString::from(format!("tab-{label}")))
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(if active {
                        gpui::rgb(0x3a5a8a)
                    } else {
                        gpui::rgb(0x2a2a3a)
                    })
                    .child(label)
                    .on_click(move |_event, _window, cx| {
                        workspace.update(cx, |ws, cx| {
                            ws.active_tab = *tab;
                            cx.notify();
                        });
                    })
            }))
    }
}

#[derive(Clone, Debug, PartialEq, IntoElement)]
struct KeyboardPreview {
    scale: f32,
}

impl RenderOnce for KeyboardPreview {
    fn render(self, _window: &mut Window, _cx: &mut gpui::App) -> impl IntoElement {
        use k::k681::layout::{CANVAS_H, CANVAS_W, KEYS, KNOB};

        let scale = self.scale;
        let mut container = gpui::div()
            .relative()
            .w(gpui::px(CANVAS_W * scale))
            .h(gpui::px(CANVAS_H * scale))
            .bg(gpui::rgb(0x0a0a0f))
            .border_1()
            .border_color(gpui::rgb(0x2a2a2e))
            .rounded_sm()
            .overflow_hidden();

        for key in KEYS {
            let font_size = (if key.w < 32.0 { 8.0 } else { 10.0 }) * scale;
            let label = key.label;
            let glyph = match label {
                "Up" => "▲",
                "Down" => "▼",
                "Left" => "◀",
                "Right" => "▶",
                other => other,
            };
            container = container.child(
                gpui::div()
                    .absolute()
                    .left(gpui::px(key.x * scale))
                    .top(gpui::px(key.y * scale))
                    .w(gpui::px(key.w * scale))
                    .h(gpui::px(key.h * scale))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(gpui::rgb(0x2a2a3a))
                    .text_color(gpui::rgb(0xd0d0e0))
                    .border_1()
                    .border_color(gpui::rgb(0x3a3a4a))
                    .rounded_sm()
                    .text_size(gpui::px(font_size))
                    .overflow_hidden()
                    .child(glyph),
            );
        }

        container = container.child(
            gpui::div()
                .absolute()
                .left(gpui::px(KNOB.x * scale))
                .top(gpui::px(KNOB.y * scale))
                .w(gpui::px(KNOB.w * scale))
                .h(gpui::px(KNOB.h * scale))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgb(0x3a3a4a))
                .text_color(gpui::rgb(0xf0f0f0))
                .border_1()
                .border_color(gpui::rgb(0x5a5a6a))
                .text_size(gpui::px(8.0 * scale))
                .overflow_hidden()
                .child(""),
        );

        container
    }
}

fn device_row(
    device: DeviceKind,
    active: DeviceKind,
    workspace: Entity<Workspace>,
) -> impl IntoElement {
    let label = match device {
        DeviceKind::K681 => k::k681::MODEL,
        DeviceKind::M725 => m::m725::MODEL,
    };
    let id = match device {
        DeviceKind::K681 => "device-k681",
        DeviceKind::M725 => "device-m725",
    };
    gpui::div()
        .id(SharedString::from(id))
        .px_3()
        .py_2()
        .rounded_sm()
        .cursor_pointer()
        .bg(if active == device {
            gpui::rgb(0x3a5a8a)
        } else {
            gpui::rgb(0x202030)
        })
        .child(label)
        .on_click({
            let workspace = workspace.clone();
            move |_event, _window, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.active_device = device;
                    ws.active_tab = DeviceTab::Preview;
                    cx.notify();
                });
            }
        })
}

fn hex_preview(data: &[u8], count: usize) -> String {
    data.iter()
        .take(count)
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn capture_flash_row(workspace: Entity<Workspace>) -> impl IntoElement {
    gpui::div()
        .flex()
        .gap_2()
        .child(
            gpui::div()
                .id(SharedString::from("capture-profile"))
                .px_3()
                .py_1()
                .rounded_sm()
                .bg(gpui::rgb(0x2a2a3a))
                .cursor_pointer()
                .child("Capture device")
                .on_click({
                    let workspace = workspace.clone();
                    move |_event, window, cx| {
                        workspace.update(cx, |ws, cx| {
                            ws.status = "Capturing...".to_string();
                            cx.notify();
                        });
                        let workspace_bg = workspace.clone();
                        window.spawn(cx, async move |cx| {
                            let result = (
                                k::k681::transport::read_led(),
                                k::k681::transport::read_all_matrix(),
                                k::k681::transport::read_rgb(),
                            );
                            let msg = match result {
                                (Ok(led), Ok(matrix), Ok(rgb)) => {
                                    let mut ok_msg = format!(
                                        "Captured LED {}B, matrix {}B, light bar {}B",
                                        led.len(),
                                        matrix.len(),
                                        rgb.len()
                                    );
                                    workspace_bg.update(cx, |ws, cx| {
                                        if let Some(idx) = ws.selected_profile {
                                            if idx < ws.profiles.len() {
                                                ws.profiles[idx].led = led;
                                                ws.profiles[idx].matrix = matrix;
                                                ws.profiles[idx].rgb = rgb;
                                                ws.save_profiles();
                                            } else {
                                                ok_msg = "No selected profile".to_string();
                                            }
                                        } else {
                                            ok_msg = "No selected profile".to_string();
                                        }
                                        ws.status = ok_msg.clone();
                                        cx.notify();
                                    });
                                    ok_msg
                                }
                                (Err(e), _, _) => format!("Error: {e}"),
                                (_, Err(e), _) => format!("Error: {e}"),
                                (_, _, Err(e)) => format!("Error: {e}"),
                            };
                            workspace_bg.update(cx, |ws, cx| {
                                ws.status = msg;
                                cx.notify();
                            });
                        })
                        .detach();
                    }
                }),
        )
        .child(
            gpui::div()
                .id(SharedString::from("flash-profile"))
                .px_3()
                .py_1()
                .rounded_sm()
                .bg(gpui::rgb(0x2a2a3a))
                .cursor_pointer()
                .child("Flash profile")
                .on_click({
                    let workspace = workspace.clone();
                    move |_event, window, cx| {
                        let snapshot = {
                            let ws = workspace.read(cx);
                            ws.selected_profile
                                .and_then(|idx| ws.profiles.get(idx))
                                .map(|p| (p.led.clone(), p.matrix.clone(), p.rgb.clone()))
                        };
                        workspace.update(cx, |ws, cx| {
                            ws.status = "Flashing...".to_string();
                            cx.notify();
                        });
                        let workspace_bg = workspace.clone();
                        window.spawn(cx, async move |cx| {
                            let msg = match snapshot {
                                Some((led, matrix, rgb)) => {
                                    let sizes_ok = led.len() == 128
                                        && matrix.len() == 2048
                                        && (rgb.is_empty() || rgb.len() == 512);
                                    if !sizes_ok {
                                        format!(
                                            "Profile sizes are LED {}B, matrix {}B, light bar {}B; expected 128/2048/512",
                                            led.len(),
                                            matrix.len(),
                                            rgb.len()
                                        )
                                    } else {
                                        let mat_res =
                                            k::k681::transport::write_all_matrix(&matrix);
                                        let led_res = k::k681::transport::write_led(&led);
                                        let rgb_res = if rgb.is_empty() {
                                            Ok(())
                                        } else {
                                            k::k681::transport::write_rgb(&rgb)
                                        };
                                        match (mat_res, led_res, rgb_res) {
                                            (Ok(()), Ok(()), Ok(())) => {
                                                "Flashed selected profile".to_string()
                                            }
                                            (Err(e), _, _) => format!("Matrix error: {e}"),
                                            (_, Err(e), _) => format!("LED error: {e}"),
                                            (_, _, Err(e)) => format!("Light-bar error: {e}"),
                                        }
                                    }
                                }
                                None => "Selected profile has no stored data".to_string(),
                            };
                            workspace_bg.update(cx, |ws, cx| {
                                ws.status = msg;
                                cx.notify();
                            });
                        })
                        .detach();
                    }
                }),
        )
}

fn factory_reset_button(workspace: Entity<Workspace>) -> impl IntoElement {
    gpui::div()
        .id(SharedString::from("factory-reset"))
        .px_3()
        .py_1()
        .rounded_sm()
        .bg(gpui::rgb(0x5a2020))
        .cursor_pointer()
        .child("Factory reset device")
        .on_click({
            let workspace = workspace.clone();
            move |_event, window, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.status = "Factory resetting...".to_string();
                    cx.notify();
                });
                let workspace_bg = workspace.clone();
                window
                    .spawn(cx, async move |cx| {
                        let msg = match k::k681::transport::reset_to_factory() {
                            Ok(()) => "Factory reset complete".to_string(),
                            Err(e) => format!("Reset error: {e}"),
                        };
                        workspace_bg.update(cx, |ws, cx| {
                            ws.status = msg;
                            cx.notify();
                        });
                    })
                    .detach();
            }
        })
}

fn main() {
    let app = gpui_platform::application();
    app.run(|cx: &mut gpui::App| {
        let bounds = Bounds::centered(None, size(px(1200.0), px(800.0)), cx);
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
            |window, cx| {
                window.activate_window();
                window.refresh();
                let view = cx.new(RootView::new);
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
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::{DeviceKind, DeviceTab, Profile, hex_preview};

    #[test]
    fn hex_preview_formats_bytes() {
        assert_eq!(hex_preview(&[0x5a, 0xa5, 0x10], 8), "5a a5 10");
        assert_eq!(hex_preview(&[1, 2, 3, 4], 2), "01 02");
    }

    #[test]
    fn profile_round_trips_through_json() {
        let profile = Profile {
            name: "Default".to_string(),
            device: "K681".to_string(),
            led: vec![0x5a, 0xa5],
            matrix: vec![1, 2, 3],
            rgb: vec![4, 5, 6],
        };
        let json = serde_json::to_string(&profile).unwrap();
        let decoded: Profile = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.name, "Default");
        assert_eq!(decoded.device, "K681");
        assert_eq!(decoded.led, vec![0x5a, 0xa5]);
        assert_eq!(decoded.matrix, vec![1, 2, 3]);
        assert_eq!(decoded.rgb, vec![4, 5, 6]);
    }

    #[test]
    fn device_tab_sets_are_distinct() {
        assert!(DeviceKind::K681.tabs().contains(&DeviceTab::Rgb));
        assert!(!DeviceKind::M725.tabs().contains(&DeviceTab::Rgb));
    }
}
