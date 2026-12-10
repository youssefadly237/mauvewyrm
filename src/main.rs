mod k;
mod m;
mod theme;
mod ui;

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
    Music,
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
                DeviceTab::Music,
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
        DeviceTab::Music => "Music",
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
    music_mode: u8,
    music_gain_index: u8,
    music_smoothness: u8,
    music_color: [u8; 3],
    music_colorful: bool,
    music_sink: Option<String>,
    music_sink_open: bool,
    music_sink_closed_at: Option<std::time::Instant>,
    sink_toggle_bounds: std::rc::Rc<std::cell::RefCell<Option<gpui::Bounds<gpui::Pixels>>>>,
    music_streamer: Option<k::k681::music::streamer::MusicStreamer>,
    music_preview: Option<[u8; k::k681::protocol::MUSIC_FRAME_LEN]>,
    music_levels: [u16; 23],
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
            music_mode: 0,
            music_gain_index: 5,
            music_smoothness: k::k681::music::engine::SMOOTHNESS_DEFAULT,
            music_color: [0, 255, 0],
            music_colorful: false,
            music_sink: None,
            music_sink_open: false,
            music_sink_closed_at: None,
            sink_toggle_bounds: std::rc::Rc::new(std::cell::RefCell::new(None)),
            music_streamer: None,
            music_preview: None,
            music_levels: [0; 23],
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

    fn music_config(&self) -> k::k681::music::streamer::StreamConfig {
        k::k681::music::streamer::StreamConfig {
            mode: self.music_mode,
            base_color: self.music_color,
            colorful: self.music_colorful,
            gain_index: self.music_gain_index,
            smoothness: self.music_smoothness,
            sink: self.music_sink.clone(),
        }
    }

    fn start_music(&mut self) {
        if self.music_streamer.is_some() {
            return;
        }
        match k::k681::music::streamer::MusicStreamer::start(self.music_config()) {
            Ok(streamer) => {
                self.music_streamer = Some(streamer);
                self.status = "Music streaming".to_string();
            }
            Err(e) => {
                self.status = format!("Music error: {e}");
            }
        }
    }

    fn stop_music(&mut self) {
        if let Some(streamer) = self.music_streamer.take() {
            streamer.stop();
            self.music_preview = None;
            self.music_levels = [0; 23];
            self.status = "Music stopped".to_string();
        }
    }

    /// Push current music settings to a running streamer (live apply).
    fn push_music_config(&self) {
        if let Some(streamer) = &self.music_streamer {
            streamer.update_config(self.music_config());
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
        // Poll the music streamer so the preview and level meter track
        // the frames being sent to the keyboard.
        let workspace_bg = workspace.clone();
        cx.spawn(move |_this, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(62))
                        .await;
                    workspace_bg.update(&mut cx, |ws, cx| {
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
        })
        .detach();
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
        let music_state = MusicPanelState {
            mode: ws.music_mode,
            gain_index: ws.music_gain_index,
            smoothness: ws.music_smoothness,
            color: ws.music_color,
            colorful: ws.music_colorful,
            sink: ws.music_sink.clone(),
            sink_open: ws.music_sink_open,
            sink_toggle_bounds: ws.sink_toggle_bounds.clone(),
            running: ws.music_streamer.as_ref().is_some_and(|s| s.is_running()),
            levels: ws.music_levels,
        };
        let preview_colors: Vec<u8> = ws
            .music_preview
            .map(|frame| frame.to_vec())
            .unwrap_or_default();

        let available_w_raw: f32 = window.bounds().size.width.into();
        let mut available_w = available_w_raw;
        if sidebar_open {
            available_w -= theme::SIDEBAR_WIDTH;
        }
        let available_w = (available_w - 48.0).max(320.0);
        let scale = (available_w / k::k681::layout::CANVAS_W).clamp(0.55, 2.2);

        gpui::div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::COLOR_BG)
            .text_color(theme::COLOR_TEXT)
            .child(
                gpui::div()
                    .h(px(theme::HEADER_HEIGHT))
                    .px_4()
                    .flex()
                    .items_center()
                    .gap_3()
                    .bg(theme::COLOR_BG_HEADER)
                    .border_b_1()
                    .border_color(theme::COLOR_BORDER)
                    .child(
                        gpui::div()
                            .id(SharedString::from("hamburger"))
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .bg(theme::COLOR_BG_RAISED)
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
                                                .child(KeyboardPreview {
                                                    scale,
                                                    colors: preview_colors.clone(),
                                                })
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
                                        DeviceTab::Music => {
                                            music_panel(self.workspace.clone(), music_state)
                                                .into_any_element()
                                        }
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
                                                    .bg(theme::COLOR_BG_RAISED)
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
                                                    .text_color(theme::COLOR_TEXT_MUTED)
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
                                                            .bg(theme::COLOR_BG_INSET)
                                                            .border_1()
                                                            .border_color(theme::COLOR_BORDER)
                                                            .rounded_sm()
                                                            .px_2()
                                                            .py_1()
                                                            .font_family("monospace")
                                                            .text_color(theme::COLOR_TEXT_DIM)
                                                            .overflow_hidden()
                                                            .child(status.clone()),
                                                    )
                                                    .child(
                                                        gpui::div()
                                                            .id(SharedString::from("copy-status"))
                                                            .px_2()
                                                            .py_1()
                                                            .rounded_sm()
                                                            .bg(theme::COLOR_BG_RAISED)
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
                        base.bg(theme::COLOR_BG_ACTIVE)
                            .text_color(theme::COLOR_TEXT_ACTIVE)
                    } else {
                        base.bg(theme::COLOR_BG_RAISED_ALT)
                            .text_color(theme::COLOR_TEXT_FAINT)
                    }
                }));

        gpui::div()
            .w(px(theme::SIDEBAR_WIDTH))
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(theme::COLOR_BG_SIDEBAR)
            .border_r_1()
            .border_color(theme::COLOR_BORDER)
            .child(
                gpui::div()
                    .text_sm()
                    .text_color(theme::COLOR_TEXT_MUTED)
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
                    .text_color(theme::COLOR_TEXT_MUTED)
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
                            .bg(theme::COLOR_BG_RAISED)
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
                            .bg(theme::COLOR_BG_RAISED)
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
            .bg(theme::COLOR_BG_TABBAR)
            .border_b_1()
            .border_color(theme::COLOR_BORDER)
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
                        theme::COLOR_BG_ACTIVE
                    } else {
                        theme::COLOR_BG_RAISED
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
    /// Live music frame (`378` bytes, empty when not streaming).
    colors: Vec<u8>,
}

impl RenderOnce for KeyboardPreview {
    fn render(self, _window: &mut Window, _cx: &mut gpui::App) -> impl IntoElement {
        use k::k681::layout::{CANVAS_H, CANVAS_W, KEYS, KNOB};

        let scale = self.scale;
        let mut container = gpui::div()
            .relative()
            .w(gpui::px(CANVAS_W * scale))
            .h(gpui::px(CANVAS_H * scale))
            .bg(theme::COLOR_BG_INSET)
            .border_1()
            .border_color(theme::COLOR_BORDER)
            .rounded_sm()
            .overflow_hidden();

        for key in KEYS {
            let font_size = (if key.w < 32.0 { 8.0 } else { 10.0 }) * scale;
            let label = key.label;
            let slot = key.slot as usize;
            let lit = self.colors.len() == k::k681::protocol::MUSIC_FRAME_LEN
                && slot * 3 + 2 < self.colors.len();
            let (bg, fg) = if lit {
                let r = self.colors[slot * 3] as u32;
                let g = self.colors[slot * 3 + 1] as u32;
                let b = self.colors[slot * 3 + 2] as u32;
                if r | g | b > 0 {
                    let luminance = (r + g + b) / 3;
                    (
                        gpui::rgb((r << 16) | (g << 8) | b),
                        if luminance > 140 {
                            theme::COLOR_BG
                        } else {
                            theme::COLOR_TEXT_ACTIVE
                        },
                    )
                } else {
                    (theme::COLOR_BG_RAISED, theme::COLOR_TEXT_DIM)
                }
            } else {
                (theme::COLOR_BG_RAISED, theme::COLOR_TEXT_DIM)
            };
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
                    .bg(bg)
                    .text_color(fg)
                    .border_1()
                    .border_color(theme::COLOR_BORDER_RAISED)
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
                .bg(theme::COLOR_BORDER_RAISED)
                .text_color(theme::COLOR_TEXT_KNOB)
                .border_1()
                .border_color(theme::COLOR_BORDER_KNOB)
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
            theme::COLOR_BG_ACTIVE
        } else {
            theme::COLOR_BG_RAISED_ALT
        })
        .child(label)
        .on_click({
            let workspace = workspace.clone();
            move |_event, _window, cx| {
                workspace.update(cx, |ws, cx| {
                    if device != ws.active_device {
                        let was_streaming = ws.music_streamer.is_some();
                        ws.stop_music();
                        if was_streaming {
                            ws.status = "Music stopped".to_string();
                        }
                    }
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
                .bg(theme::COLOR_BG_RAISED)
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
                .bg(theme::COLOR_BG_RAISED)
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
        .bg(theme::COLOR_BG_DANGER)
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

#[derive(Clone)]
struct MusicPanelState {
    mode: u8,
    gain_index: u8,
    smoothness: u8,
    color: [u8; 3],
    colorful: bool,
    sink: Option<String>,
    sink_open: bool,
    sink_toggle_bounds: std::rc::Rc<std::cell::RefCell<Option<gpui::Bounds<gpui::Pixels>>>>,
    running: bool,
    levels: [u16; 23],
}

fn music_panel(workspace: Entity<Workspace>, state: MusicPanelState) -> impl IntoElement {
    use k::k681::music::engine::{MODE_NAMES, SMOOTHNESS_MAX, SMOOTHNESS_MIN, gain_value};

    let running = state.running;

    // Playback group: start/stop, output sink picker, level meter.
    let start_button = gpui::div()
        .id(SharedString::from("music-toggle"))
        .px_4()
        .py_2()
        .rounded_sm()
        .cursor_pointer()
        .bg(if running {
            theme::COLOR_BG_DANGER
        } else {
            theme::COLOR_BG_START
        })
        .text_color(theme::COLOR_TEXT_ACTIVE)
        .child(if running { "Stop" } else { "Start" })
        .on_click({
            let workspace = workspace.clone();
            move |_event, _window, cx| {
                workspace.update(cx, |ws, cx| {
                    if ws.music_streamer.as_ref().is_some_and(|s| s.is_running()) {
                        ws.stop_music();
                    } else {
                        ws.music_streamer = None;
                        ws.start_music();
                    }
                    cx.notify();
                });
            }
        });

    let sinks = k::k681::music::list_output_sinks();
    let sink_label = |sink: &k::k681::music::SinkInfo| {
        if sink.description.is_empty() {
            sink.name.clone()
        } else if sink.is_default {
            format!("{} (default)", sink.description)
        } else {
            sink.description.clone()
        }
    };
    let default_label = sinks
        .iter()
        .find(|s| s.is_default)
        .map(&sink_label)
        .unwrap_or_else(|| "system default".to_string());
    let current_label = match &state.sink {
        None => format!("Default sink ({default_label})"),
        Some(name) => sinks
            .iter()
            .find(|s| &s.name == name)
            .map(&sink_label)
            .unwrap_or_else(|| name.clone()),
    };
    // Sink dropdown: toggle + options share one wrapper so an outside
    // click closes the menu without interfering with option clicks.
    let mut sink_dropdown = gpui::div()
        .w(px(theme::DROPDOWN_WIDTH))
        .on_children_prepainted({
            let bounds_slot = state.sink_toggle_bounds.clone();
            move |bounds, _window, _cx| {
                if let Some(bounds) = bounds.first().copied() {
                    *bounds_slot.borrow_mut() = Some(bounds);
                }
            }
        })
        .child(ui::dropdown_button(
            "music-sink-toggle".to_string(),
            current_label,
            state.sink_open,
            workspace.clone(),
            |ws| {
                if ws.music_sink_open {
                    ws.music_sink_open = false;
                } else if ws
                    .music_sink_closed_at
                    .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(500))
                {
                    // The menu's outside-click handler just closed it on
                    // this same press; swallow the toggle click.
                    ws.music_sink_closed_at = None;
                } else {
                    ws.music_sink_open = true;
                }
            },
        ));
    if state.sink_open {
        let mut options = gpui::div()
            .id(SharedString::from("music-sink-options"))
            .flex()
            .flex_col()
            .gap_1()
            .w(px(theme::DROPDOWN_WIDTH))
            .p_2()
            .rounded_sm()
            .bg(theme::COLOR_BG_SIDEBAR)
            .border_1()
            .border_color(theme::COLOR_BORDER)
            .max_h(px(theme::DROPDOWN_MAX_HEIGHT))
            .overflow_y_scroll();
        options = options.child(ui::button(
            "music-sink-default".to_string(),
            format!("Default sink ({default_label})"),
            state.sink.is_none(),
            workspace.clone(),
            |ws| {
                ws.music_sink = None;
                ws.music_sink_open = false;
            },
        ));
        for (index, sink) in sinks.into_iter().enumerate() {
            let selected = state.sink.as_deref() == Some(sink.name.as_str());
            let label = sink_label(&sink);
            let sink_name = sink.name.clone();
            options = options.child(ui::button(
                format!("music-sink-{index}"),
                label,
                selected,
                workspace.clone(),
                move |ws| {
                    ws.music_sink = Some(sink_name.clone());
                    ws.music_sink_open = false;
                },
            ));
        }
        let options = options.on_mouse_down_out({
            let workspace = workspace.clone();
            move |_event, _window, cx| {
                workspace.update(cx, |ws, cx| {
                    if ws.music_sink_open {
                        ws.music_sink_open = false;
                        ws.music_sink_closed_at = Some(std::time::Instant::now());
                        cx.notify();
                    }
                });
            }
        });
        // Float below the toggle: menu top-left on the toggle's
        // bottom-left corner (+4px gap), flipping above if it
        // does not fit in the window.
        let toggle_bounds = *state.sink_toggle_bounds.borrow();
        let anchored_menu = match toggle_bounds {
            Some(bounds) => gpui::anchored()
                .anchor(gpui::Anchor::TopLeft)
                .attach(bounds, gpui::Anchor::BottomLeft)
                .offset(gpui::point(px(0.), px(4.))),
            None => gpui::anchored()
                .anchor(gpui::Anchor::TopLeft)
                .offset(gpui::point(px(0.), px(30.))),
        };
        sink_dropdown = sink_dropdown.child(
            gpui::deferred(
                anchored_menu
                    .snap_to_window_with_margin(px(8.))
                    .child(options),
            )
            .with_priority(1),
        );
    }

    // Always-visible status line and level meter (grayed while idle) so
    // starting/stopping never shifts the layout.
    let hint = gpui::div()
        .h(px(20.))
        .flex()
        .items_center()
        .text_sm()
        .text_color(theme::COLOR_TEXT_MUTED)
        .child(if running {
            "Streaming. Mode/gain/smoothness/color apply immediately; sink applies on restart."
        } else {
            "Idle - press Start to stream."
        });

    let mut meter = gpui::div()
        .flex()
        .items_end()
        .gap_1()
        .h(px(theme::LEVEL_METER_HEIGHT));
    for &level in &state.levels {
        meter = meter.child(
            gpui::div()
                .w(px(theme::LEVEL_BAR_WIDTH))
                .h(px(2.0 + level.min(100) as f32 * 0.22))
                .bg(if running {
                    theme::level_color(level)
                } else {
                    theme::COLOR_BORDER_RAISED
                }),
        );
    }
    let meter_row = gpui::div()
        .flex()
        .items_end()
        .gap_2()
        .child(
            gpui::div()
                .h(px(theme::LEVEL_METER_HEIGHT))
                .flex()
                .items_end()
                .child(ui::section_label("Output levels")),
        )
        .child(meter);

    let playback = gpui::div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            gpui::div()
                .flex()
                .items_start()
                .gap_3()
                .child(start_button)
                .child(
                    gpui::div()
                        .pt(px(4.))
                        .child(ui::section_label("Output sink")),
                )
                .child(sink_dropdown),
        )
        .child(hint)
        .child(meter_row);
    let playback_group = ui::group("Playback", playback);

    // Effect group: mode, then audio response (gain/smoothness).
    let mut mode_row = gpui::div().flex().flex_wrap().gap_2();
    for (index, name) in MODE_NAMES.iter().enumerate() {
        let idx = index as u8;
        mode_row = mode_row.child(ui::button(
            format!("music-mode-{index}"),
            name.to_string(),
            state.mode == idx,
            workspace.clone(),
            move |ws| ws.music_mode = idx,
        ));
    }
    let effect = gpui::div()
        .flex()
        .flex_col()
        .gap_2()
        .child(ui::section_label("Mode"))
        .child(mode_row)
        .child(ui::numeric_stepper(
            "music-gain",
            "Gain (0.5-2.0x)",
            format!("{:.1}x", gain_value(state.gain_index)),
            workspace.clone(),
            theme::LABEL_WIDTH,
            |ws| ws.music_gain_index = ws.music_gain_index.saturating_sub(1),
            |ws| ws.music_gain_index = ws.music_gain_index.min(14).saturating_add(1),
        ))
        .child(ui::numeric_stepper(
            "music-smoothness",
            "Smoothness (4-12)",
            format!("{}", state.smoothness),
            workspace.clone(),
            theme::LABEL_WIDTH,
            |ws| ws.music_smoothness = ws.music_smoothness.saturating_sub(1).max(SMOOTHNESS_MIN),
            |ws| {
                ws.music_smoothness = ws
                    .music_smoothness
                    .min(SMOOTHNESS_MAX - 1)
                    .saturating_add(1)
            },
        ));
    let effect_group = ui::group("Effect", effect);

    // Color group: presets + Colorful chip, then custom RGB channels.
    const PRESETS: [(&str, [u8; 3]); 7] = [
        ("Red", [255, 0, 0]),
        ("Green", [0, 255, 0]),
        ("Blue", [0, 0, 255]),
        ("Yellow", [255, 255, 0]),
        ("Magenta", [255, 0, 255]),
        ("Cyan", [0, 255, 255]),
        ("White", [255, 255, 255]),
    ];
    let dimmed = if state.colorful { 0.45 } else { 1.0 };
    let mut preset_row = gpui::div().flex().flex_wrap().gap_2().opacity(dimmed);
    for (name, color) in PRESETS {
        preset_row = preset_row.child(ui::button(
            format!("music-color-{name}"),
            name.to_string(),
            !state.colorful && state.color == color,
            workspace.clone(),
            move |ws| {
                ws.music_color = color;
                ws.music_colorful = false;
            },
        ));
    }
    let base_row = gpui::div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(ui::section_label("Base color"))
        .child(preset_row)
        .child(ui::button(
            "music-colorful".to_string(),
            "Colorful".to_string(),
            state.colorful,
            workspace.clone(),
            |ws| ws.music_colorful = !ws.music_colorful,
        ));

    let mut custom_row = gpui::div().flex().items_center().gap_4().opacity(dimmed);
    for (ch, name) in [(0usize, "R"), (1, "G"), (2, "B")] {
        let value = state.color[ch];
        custom_row = custom_row.child(ui::numeric_stepper(
            &format!("music-ch-{name}"),
            name,
            format!("{value}"),
            workspace.clone(),
            theme::CHANNEL_LABEL_WIDTH,
            move |ws| {
                ws.music_color[ch] = ws.music_color[ch].saturating_sub(16);
                ws.music_colorful = false;
            },
            move |ws| {
                ws.music_color[ch] = ws.music_color[ch].saturating_add(16);
                ws.music_colorful = false;
            },
        ));
    }

    let color = gpui::div()
        .flex()
        .flex_col()
        .gap_2()
        .child(base_row)
        .child(custom_row);
    let color_group = ui::group("Color", color);

    gpui::div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            gpui::div()
                .flex()
                .flex_col()
                .gap_1()
                .child(gpui::div().text_xl().child("Music"))
                .child(
                    gpui::div()
                        .text_sm()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child("Colors are computed from the output sink audio and streamed to the keyboard."),
                ),
        )
        .child(playback_group)
        .child(effect_group)
        .child(color_group)
}

fn main() {
    let app = gpui_platform::application();
    app.run(|cx: &mut gpui::App| {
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
        assert!(DeviceKind::K681.tabs().contains(&DeviceTab::Music));
        assert!(!DeviceKind::M725.tabs().contains(&DeviceTab::Music));
    }
}
