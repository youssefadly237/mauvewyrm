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
    rgb_body: Option<Vec<u8>>,
    rgb_selected: Option<u8>,
    rgb_edit: [u8; 3],
    led_backup: Option<Vec<u8>>,
    custom_active: bool,
    rgb_dirty: [bool; 126],
    /// Color body as last read from / written to the device, for
    /// deciding whether a working-copy edit actually differs.
    rgb_device_body: Option<Vec<u8>>,
    led_block: Option<Vec<u8>>,
    led_write_gen: u64,
    device_name: Option<String>,
    led_pending: bool,
    led_last_edit: Option<std::time::Instant>,
    fx_rgb_table: Option<Vec<u8>>,
    window_handle: Option<gpui::AnyWindowHandle>,
    window_visible: bool,
    quit_requested: bool,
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
            music_colorful: true,
            music_sink: None,
            music_sink_open: false,
            music_sink_closed_at: None,
            sink_toggle_bounds: std::rc::Rc::new(std::cell::RefCell::new(None)),
            music_streamer: None,
            music_preview: None,
            music_levels: [0; 23],
            rgb_body: None,
            rgb_selected: None,
            rgb_edit: [255, 0, 0],
            led_backup: None,
            custom_active: false,
            rgb_dirty: [false; 126],
            rgb_device_body: None,
            led_block: None,
            led_write_gen: 0,
            device_name: None,
            led_pending: false,
            led_last_edit: None,
            fx_rgb_table: None,
            window_handle: None,
            window_visible: true,
            quit_requested: false,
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

    fn push_music_config(&self) {
        if let Some(streamer) = &self.music_streamer {
            streamer.update_config(self.music_config());
        }
    }

    /// Edit the current effect's parameters in the working LED block.
    fn edit_led_params(&mut self, edit: impl Fn(&mut k::k681::protocol::LedParams)) {
        let Some(block) = &mut self.led_block else {
            return;
        };
        let Some(id) = k::k681::protocol::led_effect_id(block) else {
            return;
        };
        if let Some(mut params) = k::k681::protocol::led_params(block, id) {
            edit(&mut params);
            k::k681::protocol::set_led_params(block, id, params);
        }
    }

    /// Byte offset of the current effect's triplet 0 in the RGB table
    /// (header record + one 21-byte record per effect-list position).
    fn fx_record_offset(&self) -> Option<usize> {
        let id = self.led_block.as_deref()?.get(0x0a).copied()?;
        let position = k::k681::protocol::LED_EFFECTS
            .iter()
            .position(|e| e.id == id)?;
        Some(21 * (position + 1))
    }

    /// Edit one byte of the working LED block and schedule a
    /// debounced write (flushed by the background poll loop).
    fn edit_led_byte(&mut self, offset: usize, edit: impl Fn(u8) -> u8) {
        if let Some(block) = &mut self.led_block
            && block.len() > offset
        {
            let value = edit(block[offset]);
            block[offset] = value;
        }
        self.led_pending = true;
        self.led_last_edit = Some(std::time::Instant::now());
    }

    /// Set the RGB editor color, updating the working copy of the
    /// device body immediately and marking the slot unsaved.
    fn set_rgb_edit(&mut self, color: [u8; 3]) {
        self.rgb_edit = color;
        if let Some(slot) = self.rgb_selected {
            let s = slot as usize;
            let device_color = self.rgb_device_body.as_ref().and_then(|device| {
                if device.len() >= 384 && s < 126 {
                    Some([device[s], device[126 + s], device[252 + s]])
                } else {
                    None
                }
            });
            if let Some(body) = &mut self.rgb_body {
                set_slot_color(body, s, color);
            }
            // Dirty only when the edit actually differs from the device.
            self.rgb_dirty[s] = device_color.is_some_and(|d| d != color);
        }
    }
}

struct RootView {
    workspace: Entity<Workspace>,
    sidebar: Entity<Sidebar>,
    tabbar: Entity<TabBar>,
}

impl RootView {
    fn with_workspace(workspace: Entity<Workspace>, cx: &mut Context<Self>) -> Self {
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
        let diagnostic_text = match &ws.led_block {
            Some(block) => hex_dump(block),
            None => status.clone(),
        };
        let diagnostic_lines: Vec<String> = diagnostic_text
            .lines()
            .map(|line| {
                if line.is_empty() {
                    " ".to_string()
                } else {
                    line.to_string()
                }
            })
            .collect();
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
        let preview_colors: Vec<u8> = if let Some(frame) = ws.music_preview {
            frame.to_vec()
        } else if let Some(body) = &ws.rgb_body {
            planar_to_interleaved(body)
        } else {
            Vec::new()
        };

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
                    .min_h(px(0.))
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
                            .min_h(px(0.))
                            .child(self.tabbar.clone())
                            .child(
                                gpui::div()
                                    .id(SharedString::from("main-scroll"))
                                    .flex_1()
                                    .min_h(px(0.))
                                    .p_4()
                                    .overflow_y_scroll()
                                    .child(match active_tab {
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
                                        DeviceTab::Rgb => rgb_panel(
                                            self.workspace.clone(),
                                            scale,
                                            RgbPanelState {
                                                body: ws.rgb_body.clone(),
                                                selected: ws.rgb_selected,
                                                edit: ws.rgb_edit,
                                                dirty: ws.rgb_dirty,
                                            },
                                        )
                                        .into_any_element(),
                                        DeviceTab::Effects => effects_panel(
                                            self.workspace.clone(),
                                            EffectsPanelState {
                                                block: ws.led_block.clone(),
                                                rgb_table: ws.fx_rgb_table.clone(),
                                            },
                                        )
                                        .into_any_element(),
                                        DeviceTab::Music => {
                                            music_panel(self.workspace.clone(), music_state)
                                                .into_any_element()
                                        }
                                        DeviceTab::Settings => gpui::div()
                                            .flex()
                                            .flex_col()
                                            .gap_3()
                                            .child(
                                                gpui::div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1()
                                                    .child(gpui::div().text_xl().child("Settings"))
                                                    .child(
                                                        gpui::div()
                                                            .text_sm()
                                                            .text_color(theme::COLOR_TEXT_MUTED)
                                                            .child("Device status and hardware settings."),
                                                    ),
                                            )
                                            .child(settings_panel(
                                                self.workspace.clone(),
                                                SettingsPanelState {
                                                    block: ws.led_block.clone(),
                                                    device_name: ws.device_name.clone(),
                                                },
                                            ))
                                            .child(capture_flash_row(self.workspace.clone()))
                                            .child(
                                                gpui::div()
                                                    .text_sm()
                                                    .text_color(theme::COLOR_TEXT_MUTED)
                                                    .child("Raw LED block"),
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
                                                            .child(
                                                            gpui::div()
                                                                .flex()
                                                                .flex_col()
                                                                .text_xs()
                                                                .children(
                                                                    diagnostic_lines
                                                                        .into_iter()
                                                                        .map(|line| {
                                                                            gpui::div()
                                                                                .child(line)
                                                                        }),
                                                                ),
                                                        ),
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
                                                                let value = diagnostic_text.clone();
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
                                    }),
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
                        ws.device_name.is_some(),
                        self.workspace.clone(),
                    ))
                    .child(device_row(
                        DeviceKind::M725,
                        active_device,
                        false,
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
                    .on_click(move |_event, window, cx| {
                        workspace.update(cx, |ws, cx| {
                            ws.active_tab = *tab;
                            cx.notify();
                        });
                        if (*tab == DeviceTab::Effects || *tab == DeviceTab::Settings)
                            && workspace.read(cx).led_block.is_none()
                        {
                            let workspace_bg = workspace.clone();
                            window
                                .spawn(cx, async move |cx| {
                                    let msg = match k::k681::transport::read_led() {
                                        Ok(block) => {
                                            let rgb_table = k::k681::transport::read_rgb().ok();
                                            workspace_bg.update(cx, |ws, cx| {
                                                ws.fx_rgb_table = rgb_table;
                                                ws.led_block = Some(block);
                                                ws.status = "Read LED block".to_string();
                                                cx.notify();
                                            });
                                            return;
                                        }
                                        Err(e) => format!("Error: {e}"),
                                    };
                                    workspace_bg.update(cx, |ws, cx| {
                                        ws.status = msg;
                                        cx.notify();
                                    });
                                })
                                .detach();
                        }
                    })
            }))
    }
}

#[derive(Clone, Debug, PartialEq, IntoElement)]
struct KeyboardPreview {
    scale: f32,
    /// Live frame colors (`378` bytes interleaved, empty when none).
    colors: Vec<u8>,
}

impl RenderOnce for KeyboardPreview {
    fn render(self, _window: &mut Window, _cx: &mut gpui::App) -> impl IntoElement {
        keyboard_grid(self.scale, self.colors, None, None, None)
    }
}

/// Keyboard grid rendering. `colors` is interleaved RGB per slot
/// (378 bytes). When `workspace` is given, keys are clickable
/// selectors that set the RGB editor's selected slot and edit color.
fn keyboard_grid(
    scale: f32,
    colors: Vec<u8>,
    selected: Option<u8>,
    dirty: Option<&[bool; 126]>,
    workspace: Option<Entity<Workspace>>,
) -> impl IntoElement {
    use k::k681::layout::{CANVAS_H, CANVAS_W, KEYS, KNOB};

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
        let lit = colors.len() == k::k681::protocol::MUSIC_FRAME_LEN && slot * 3 + 2 < colors.len();
        let (bg, fg) = if lit {
            let r = colors[slot * 3] as u32;
            let g = colors[slot * 3 + 1] as u32;
            let b = colors[slot * 3 + 2] as u32;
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
        // Outer frame around the key: amber while unsaved, white
        // while selected, subtle otherwise.
        let outline = if dirty.is_some_and(|d| d[slot]) {
            theme::COLOR_LEVEL_MID
        } else if selected == Some(key.slot) {
            theme::COLOR_TEXT_ACTIVE
        } else {
            theme::COLOR_BORDER_RAISED
        };
        let mut key_div = gpui::div()
            .id(SharedString::from(format!("rgb-key-{}", key.slot)))
            .absolute()
            .left(gpui::px(key.x * scale - 2.0))
            .top(gpui::px(key.y * scale - 2.0))
            .w(gpui::px(key.w * scale + 4.0))
            .h(gpui::px(key.h * scale + 4.0))
            .p(gpui::px(2.))
            .rounded_sm()
            .bg(outline)
            .child(
                gpui::div()
                    .w_full()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(bg)
                    .text_color(fg)
                    .rounded_sm()
                    .text_size(gpui::px(font_size))
                    .overflow_hidden()
                    .child(glyph),
            );
        if let Some(workspace) = &workspace {
            let workspace = workspace.clone();
            let slot_u8 = key.slot;
            key_div = key_div
                .cursor_pointer()
                .on_click(move |_event, window, cx| {
                    workspace.update(cx, |ws, cx| {
                        ws.rgb_selected = Some(slot_u8);
                        if let Some(body) = &ws.rgb_body {
                            let s = slot_u8 as usize;
                            if s < 126 && body.len() >= 384 {
                                ws.rgb_edit = [body[s], body[126 + s], body[252 + s]];
                            }
                        }
                        cx.notify();
                    });
                    // No colors read yet: fetch them so this key (and
                    // editing in general) works without a manual Read.
                    if workspace.read(cx).rgb_body.is_none() {
                        let workspace_bg = workspace.clone();
                        window
                            .spawn(
                                cx,
                                async move |cx| match k::k681::transport::read_color_groups() {
                                    Ok(body) => {
                                        workspace_bg.update(cx, |ws, cx| {
                                            let selected = ws.rgb_selected;
                                            ws.rgb_device_body = Some(body.clone());
                                            ws.rgb_body = Some(body.clone());
                                            if let Some(s) = selected {
                                                let s = s as usize;
                                                if s < 126 && body.len() >= 384 {
                                                    ws.rgb_edit =
                                                        [body[s], body[126 + s], body[252 + s]];
                                                }
                                            }
                                            ws.status = "Read device colors".to_string();
                                            cx.notify();
                                        });
                                    }
                                    Err(e) => {
                                        workspace_bg.update(cx, |ws, cx| {
                                            ws.status = format!("Error: {e}");
                                            cx.notify();
                                        });
                                    }
                                },
                            )
                            .detach();
                    }
                });
        }
        container = container.child(key_div);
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

fn device_dot(connected: bool, size: f32) -> impl IntoElement {
    gpui::div()
        .w(px(size))
        .h(px(size))
        .rounded_full()
        .bg(if connected {
            theme::COLOR_LEVEL_LOW
        } else {
            theme::COLOR_BORDER_RAISED
        })
}

fn device_row(
    device: DeviceKind,
    active: DeviceKind,
    detected: bool,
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
        .child(
            gpui::div()
                .flex()
                .items_center()
                .gap_2()
                .child(label)
                .child(gpui::div().flex_1())
                .child(device_dot(detected, 8.0)),
        )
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

fn hex_dump(data: &[u8]) -> String {
    data.chunks(16)
        .enumerate()
        .map(|(i, chunk)| {
            format!(
                "{:04x}: {}",
                i * 16,
                chunk
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn capture_flash_row(workspace: Entity<Workspace>) -> impl IntoElement {
    let row = gpui::div()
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
                                        "Captured LED {}B, matrix {}B, RGB table {}B",
                                        led.len(),
                                        matrix.len(),
                                        rgb.len()
                                    );
                                    workspace_bg.update(cx, |ws, cx| {
                                        if let Some(idx) = ws.selected_profile {
                                            if idx < ws.profiles.len() {
                                                ws.profiles[idx].led = led.clone();
                                                ws.led_block = Some(led.clone());
                                                ws.custom_active =
                                                    k::k681::protocol::led_effect_id(&led)
                                                        == Some(
                                                            k::k681::protocol::LED_EFFECT_SELF_DEFINE,
                                                        );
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
                                            "Profile sizes are LED {}B, matrix {}B, RGB table {}B; expected 128/2048/512",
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
                                            (_, _, Err(e)) => format!("RGB error: {e}"),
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
                }));
    ui::group(
        "Profiles",
        gpui::div().flex().flex_col().gap_2().child(row).child(
            gpui::div()
                .text_sm()
                .text_color(theme::COLOR_TEXT_MUTED)
                .child(
                    "Capture saves the current device state into the selected profile. \
                         Flash writes the selected profile to the device.",
                ),
        ),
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
        .child(ui::numeric_stepper(ui::NumericStepperParams {
            id: "music-gain",
            label: "Gain (0.5-2.0x)",
            value: format!("{:.1}x", gain_value(state.gain_index)),
            workspace: workspace.clone(),
            label_width: theme::LABEL_WIDTH,
            input: None,
            dec: std::rc::Rc::new(|ws: &mut Workspace| {
                ws.music_gain_index = ws.music_gain_index.saturating_sub(1)
            }) as ui::StepApply,
            inc: std::rc::Rc::new(|ws: &mut Workspace| {
                ws.music_gain_index = ws.music_gain_index.min(14).saturating_add(1)
            }) as ui::StepApply,
        }))
        .child(ui::numeric_stepper(ui::NumericStepperParams {
            id: "music-smoothness",
            label: "Smoothness (4-12)",
            value: format!("{}", state.smoothness),
            workspace: workspace.clone(),
            label_width: theme::LABEL_WIDTH,
            input: Some((
                state.smoothness,
                12,
                std::rc::Rc::new(|ws: &mut Workspace, v: u8| {
                    ws.music_smoothness = v.clamp(SMOOTHNESS_MIN, SMOOTHNESS_MAX);
                }) as ui::NumericApply,
            )),
            dec: std::rc::Rc::new(|ws: &mut Workspace| {
                ws.music_smoothness = ws.music_smoothness.saturating_sub(1).max(SMOOTHNESS_MIN)
            }) as ui::StepApply,
            inc: std::rc::Rc::new(|ws: &mut Workspace| {
                ws.music_smoothness = ws
                    .music_smoothness
                    .min(SMOOTHNESS_MAX - 1)
                    .saturating_add(1)
            }) as ui::StepApply,
        }));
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
        custom_row = custom_row.child(ui::numeric_stepper(ui::NumericStepperParams {
            id: &format!("music-ch-{name}"),
            label: name,
            value: format!("{value}"),
            workspace: workspace.clone(),
            label_width: theme::CHANNEL_LABEL_WIDTH,
            input: Some((
                value,
                255,
                std::rc::Rc::new(move |ws: &mut Workspace, v: u8| {
                    ws.music_color[ch] = v;
                    ws.music_colorful = false;
                }) as ui::NumericApply,
            )),
            dec: std::rc::Rc::new(move |ws: &mut Workspace| {
                ws.music_color[ch] = ws.music_color[ch].saturating_sub(1);
                ws.music_colorful = false;
            }) as ui::StepApply,
            inc: std::rc::Rc::new(move |ws: &mut Workspace| {
                ws.music_color[ch] = ws.music_color[ch].saturating_add(1);
                ws.music_colorful = false;
            }) as ui::StepApply,
        }));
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

struct RgbPanelState {
    body: Option<Vec<u8>>,
    selected: Option<u8>,
    edit: [u8; 3],
    dirty: [bool; 126],
}

/// Convert a planar color-group body (R/G/B planes, stride 126) to
/// interleaved per-slot RGB triplets.
fn planar_to_interleaved(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(378);
    for slot in 0..126 {
        out.push(body.get(slot).copied().unwrap_or(0));
        out.push(body.get(126 + slot).copied().unwrap_or(0));
        out.push(body.get(252 + slot).copied().unwrap_or(0));
    }
    out
}

/// Preset click behavior: clicking the already-active color turns the
/// key off (black); otherwise the key takes the preset color.
fn toggled_preset_color(current: [u8; 3], preset: [u8; 3]) -> [u8; 3] {
    if current == preset { [0, 0, 0] } else { preset }
}

fn set_slot_color(body: &mut [u8], slot: usize, color: [u8; 3]) {
    if slot < 126 && body.len() >= 384 {
        body[slot] = color[0];
        body[126 + slot] = color[1];
        body[252 + slot] = color[2];
    }
}

fn rgb_panel(workspace: Entity<Workspace>, scale: f32, state: RgbPanelState) -> impl IntoElement {
    let colors = state
        .body
        .as_deref()
        .map(planar_to_interleaved)
        .unwrap_or_default();
    let selected_label = state
        .selected
        .and_then(|s| {
            k::k681::layout::KEYS
                .iter()
                .find(|k| k.slot == s)
                .map(|k| format!("{} (slot {})", k.label, s))
        })
        .unwrap_or_else(|| "none".to_string());

    let button = |id: &str, label: &str, active: bool| {
        gpui::div()
            .id(SharedString::from(id.to_string()))
            .px_3()
            .py_1()
            .rounded_sm()
            .cursor_pointer()
            .bg(theme::button_bg(active))
            .text_color(theme::button_text(active))
            .child(label.to_string())
    };

    let read_button = button("rgb-read", "Read device colors", false).on_click({
        let workspace = workspace.clone();
        move |_event, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.status = "Reading colors...".to_string();
                cx.notify();
            });
            let workspace_bg = workspace.clone();
            window
                .spawn(cx, async move |cx| {
                    let msg = match k::k681::transport::read_color_groups() {
                        Ok(body) => {
                            let count = body.len();
                            workspace_bg.update(cx, |ws, cx| {
                                ws.rgb_device_body = Some(body.clone());
                                ws.rgb_body = Some(body);
                                ws.rgb_dirty = [false; 126];
                                ws.status = format!("Read {count} bytes of colors");
                                cx.notify();
                            });
                            return;
                        }
                        Err(e) => format!("Error: {e}"),
                    };
                    workspace_bg.update(cx, |ws, cx| {
                        ws.status = msg;
                        cx.notify();
                    });
                })
                .detach();
        }
    });

    let apply_button = button("rgb-apply", "Apply changes", true).on_click({
        let workspace = workspace.clone();
        move |_event, window, cx| {
            let (body_opt, selected, edit, was_active, backup) = {
                let ws = workspace.read(cx);
                (
                    ws.rgb_body.clone(),
                    ws.rgb_selected,
                    ws.rgb_edit,
                    ws.custom_active,
                    ws.led_backup.clone(),
                )
            };
            workspace.update(cx, |ws, cx| {
                ws.status = "Applying custom colors...".to_string();
                cx.notify();
            });
            let workspace_bg = workspace.clone();
            window
                .spawn(cx, async move |cx| {
                    let result = (|body_opt: &Option<Vec<u8>>| -> k::k681::transport::Result<(
                            Vec<u8>,
                            Option<Vec<u8>>,
                        )> {
                            let mut stored = backup.clone();
                            if !was_active {
                                let previous = k::k681::transport::read_led()?;
                                k::k681::transport::write_led(&k::k681::protocol::SELF_DEFINE_LED)?;
                                stored = Some(previous);
                            }
                            let mut body = match body_opt {
                                Some(body) => body.clone(),
                                None => k::k681::transport::read_color_groups()?,
                            };
                            if let Some(slot) = selected {
                                set_slot_color(&mut body, slot as usize, edit);
                            }
                            k::k681::transport::write_color_groups(&body)?;
                            Ok((body, stored))
                        })(&body_opt);
                    let msg = match result {
                        Ok((body, stored)) => {
                            workspace_bg.update(cx, |ws, cx| {
                                ws.rgb_device_body = Some(body.clone());
                                ws.rgb_body = Some(body);
                                ws.led_backup = stored;
                                ws.rgb_dirty = [false; 126];
                                ws.custom_active = true;
                                ws.led_write_gen += 1;
                                ws.status = "Custom colors applied".to_string();
                                cx.notify();
                            });
                            return;
                        }
                        Err(e) => format!("Error: {e}"),
                    };
                    workspace_bg.update(cx, |ws, cx| {
                        ws.status = msg;
                        cx.notify();
                    });
                })
                .detach();
        }
    });

    const PRESETS: [(&str, [u8; 3]); 7] = [
        ("Red", [255, 0, 0]),
        ("Green", [0, 255, 0]),
        ("Blue", [0, 0, 255]),
        ("Yellow", [255, 255, 0]),
        ("Magenta", [255, 0, 255]),
        ("Cyan", [0, 255, 255]),
        ("White", [255, 255, 255]),
    ];
    let mut preset_row = gpui::div().flex().flex_wrap().gap_2();
    for (name, color) in PRESETS {
        preset_row = preset_row.child(ui::button(
            format!("rgb-preset-{name}"),
            name.to_string(),
            state.edit == color,
            workspace.clone(),
            move |ws| {
                let next = toggled_preset_color(ws.rgb_edit, color);
                ws.set_rgb_edit(next);
            },
        ));
    }
    preset_row = preset_row.child(ui::button(
        "rgb-preset-off".to_string(),
        "Off".to_string(),
        state.edit == [0, 0, 0],
        workspace.clone(),
        |ws| ws.set_rgb_edit([0, 0, 0]),
    ));

    let mut content = gpui::div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            gpui::div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(read_button)
                .child(apply_button),
        )
        .child(keyboard_grid(
            scale,
            colors,
            state.selected,
            Some(&state.dirty),
            Some(workspace.clone()),
        ))
        .child(
            gpui::div()
                .flex()
                .items_center()
                .gap_2()
                .child(ui::section_label("Selected"))
                .child(selected_label),
        )
        .child(preset_row);

    let mut channel_row = gpui::div().flex().flex_wrap().items_center().gap_4();
    for (ch, name) in [(0usize, "Red"), (1, "Green"), (2, "Blue")] {
        let value = state.edit[ch];
        channel_row = channel_row.child(ui::numeric_stepper(ui::NumericStepperParams {
            id: &format!("rgb-ch-{name}"),
            label: name,
            value: format!("{value}"),
            workspace: workspace.clone(),
            label_width: theme::CHANNEL_LABEL_WIDTH,
            input: Some((
                value,
                255,
                std::rc::Rc::new(move |ws: &mut Workspace, v: u8| {
                    let mut edit = ws.rgb_edit;
                    edit[ch] = v;
                    ws.set_rgb_edit(edit);
                }) as ui::NumericApply,
            )),
            dec: std::rc::Rc::new(move |ws: &mut Workspace| {
                let mut edit = ws.rgb_edit;
                edit[ch] = edit[ch].saturating_sub(1);
                ws.set_rgb_edit(edit);
            }) as ui::StepApply,
            inc: std::rc::Rc::new(move |ws: &mut Workspace| {
                let mut edit = ws.rgb_edit;
                edit[ch] = edit[ch].saturating_add(1);
                ws.set_rgb_edit(edit);
            }) as ui::StepApply,
        }));
    }
    content = content.child(channel_row);

    content = content.child(
        gpui::div()
            .text_sm()
            .text_color(theme::COLOR_TEXT_MUTED)
            .child("Applying switches the keyboard to your custom colors."),
    );

    gpui::div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            gpui::div()
                .flex()
                .flex_col()
                .gap_1()
                .child(gpui::div().text_xl().child("RGB"))
                .child(
                    gpui::div()
                        .text_sm()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child("Per-key custom colors."),
                ),
        )
        .child(content)
}

fn tray_icon_rgba() -> Vec<u8> {
    const GLYPH: [&str; 7] = [
        "X.....X", "XX...XX", "X.X.X.X", "X..X..X", "X.....X", "X.....X", "X.....X",
    ];
    let mut rgba = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32u32 {
        for x in 0..32u32 {
            let border = x < 2 || y < 2 || x >= 30 || y >= 30;
            let glyph_hit = (5..26).contains(&x)
                && (5..26).contains(&y)
                && GLYPH[((y - 5) / 3) as usize]
                    .chars()
                    .nth(((x - 5) / 3) as usize)
                    == Some('X');
            let (r, g, b) = if border {
                (96, 64, 128)
            } else if glyph_hit {
                (240, 240, 245)
            } else {
                (165, 115, 200)
            };
            rgba.extend([r, g, b, 255]);
        }
    }
    rgba
}

static TRAY_AVAILABLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(not(target_os = "linux"))]
fn make_tray() -> Option<tray_icon::TrayIcon> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(build_tray)).ok()?
}

fn build_tray() -> Option<tray_icon::TrayIcon> {
    let menu = tray_icon::menu::Menu::new();
    let open_item = tray_icon::menu::MenuItem::with_id("open", "Open", true, None);
    let quit_item = tray_icon::menu::MenuItem::with_id("quit", "Quit", true, None);
    if menu.append(&open_item).is_err() || menu.append(&quit_item).is_err() {
        eprintln!("failed to build tray menu");
        return None;
    }
    let icon = match tray_icon::Icon::from_rgba(tray_icon_rgba(), 32, 32) {
        Ok(icon) => icon,
        Err(e) => {
            eprintln!("failed to create tray icon: {e}");
            return None;
        }
    };
    match tray_icon::TrayIconBuilder::new()
        .with_id("mauvewyrm")
        .with_tooltip("Mauvewyrm - left-click toggles the window")
        .with_title("Mauvewyrm")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
    {
        Ok(tray) => Some(tray),
        Err(e) => {
            eprintln!("failed to create tray icon: {e}");
            None
        }
    }
}

struct EffectsPanelState {
    block: Option<Vec<u8>>,
    rgb_table: Option<Vec<u8>>,
}

fn effects_panel(workspace: Entity<Workspace>, state: EffectsPanelState) -> impl IntoElement {
    use k::k681::protocol::{
        LED_CUSTOM_FLAG_OFFSET, LED_EFFECT_ID_OFFSET, LED_EFFECT_SELF_DEFINE, LED_EFFECTS,
        LedParams, led_effect_id, led_effect_info, led_params, set_led_params,
    };

    let current_id = state.block.as_deref().and_then(led_effect_id);
    let current_info = current_id.and_then(led_effect_info);
    let params = current_id.and_then(|id| state.block.as_deref().and_then(|b| led_params(b, id)));
    let current_label = match current_info {
        Some(info) => info.name.to_string(),
        None => match current_id {
            Some(id) => format!("Unknown (0x{id:02X})"),
            None => "none".to_string(),
        },
    };
    let has_brightness =
        current_id == Some(LED_EFFECT_SELF_DEFINE) || current_info.is_some_and(|i| i.brightness);
    let has_speed = current_info.is_some_and(|i| i.speed);
    let has_color = current_info.is_some_and(|i| i.color);

    // Apply a full LED block write in the background; `done` runs on
    // success with the applied block. Custom additionally writes the
    // colour body so per-key colors actually show.
    let apply_block = |workspace: Entity<Workspace>,
                       block: Vec<u8>,
                       label: Option<String>,
                       write_colors: bool| {
        let workspace_bg = workspace.clone();
        move |window: &mut Window, cx: &mut gpui::App| {
            window
                .spawn(cx, async move |cx| {
                    let custom = led_effect_id(&block) == Some(LED_EFFECT_SELF_DEFINE);
                    let result =
                        (|block: &Vec<u8>| -> k::k681::transport::Result<Option<Vec<u8>>> {
                            k::k681::transport::write_led(block)?;
                            if custom && write_colors {
                                let mut cx2 = cx.clone();
                                let existing =
                                    workspace_bg.update(&mut cx2, |ws, _cx| ws.rgb_body.clone());
                                let body = match existing {
                                    Some(body) => body,
                                    None => k::k681::transport::read_color_groups()?,
                                };
                                k::k681::transport::write_color_groups(&body)?;
                                return Ok(Some(body));
                            }
                            Ok(None)
                        })(&block);
                    let msg = match result {
                        Ok(custom_body) => {
                            workspace_bg.update(cx, |ws, cx| {
                                ws.led_block = Some(block);
                                if let Some(body) = custom_body {
                                    ws.rgb_device_body = Some(body.clone());
                                    ws.rgb_body = Some(body);
                                    ws.rgb_dirty = [false; 126];
                                }
                                ws.custom_active = custom;
                                ws.led_write_gen += 1;
                                ws.status = match &label {
                                    Some(label) => format!("Effect applied: {label}"),
                                    None => "Effect applied".to_string(),
                                };
                                cx.notify();
                            });
                            return;
                        }
                        Err(e) => format!("Error: {e}"),
                    };
                    workspace_bg.update(cx, |ws, cx| {
                        ws.status = msg;
                        cx.notify();
                    });
                })
                .detach();
        }
    };

    let mut effect_row = gpui::div().flex().flex_wrap().gap_2();
    for info in LED_EFFECTS {
        let workspace_chip = workspace.clone();
        effect_row = effect_row.child(
            gpui::div()
                .id(SharedString::from(format!("fx-effect-{}", info.id)))
                .px_3()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .bg(theme::button_bg(current_id == Some(info.id)))
                .text_color(theme::button_text(current_id == Some(info.id)))
                .child(info.name.to_string())
                .on_click({
                    let workspace = workspace_chip.clone();
                    move |_event, window, cx| {
                        let block = {
                            let ws = workspace.read(cx);
                            ws.led_block.clone()
                        };
                        let mut block = match block {
                            Some(block) => block,
                            None => match k::k681::transport::read_led() {
                                Ok(block) => block,
                                Err(e) => {
                                    workspace.update(cx, |ws, cx| {
                                        ws.status = format!("Error: {e}");
                                        cx.notify();
                                    });
                                    return;
                                }
                            },
                        };
                        if block.len() > LED_EFFECT_ID_OFFSET {
                            block[LED_EFFECT_ID_OFFSET] = info.id;
                        }
                        if block.len() > LED_CUSTOM_FLAG_OFFSET {
                            block[LED_CUSTOM_FLAG_OFFSET] = if info.id == LED_EFFECT_SELF_DEFINE {
                                1
                            } else {
                                0
                            };
                        }
                        if info.id == LED_EFFECT_SELF_DEFINE
                            && led_params(&block, info.id).is_some_and(|p| p.brightness == 0)
                        {
                            set_led_params(
                                &mut block,
                                info.id,
                                LedParams {
                                    brightness: 4,
                                    speed: 0,
                                    color: 0,
                                },
                            );
                        }
                        let apply = apply_block(
                            workspace.clone(),
                            block,
                            Some(info.name.to_string()),
                            info.id == LED_EFFECT_SELF_DEFINE,
                        );
                        apply(window, cx);
                    }
                }),
        );
    }

    let make_stepper = |id: &str,
                        label: &'static str,
                        value: u8,
                        supported: bool,
                        field: u8,
                        workspace: &Entity<Workspace>| {
        let workspace_up = workspace.clone();
        let workspace_down = workspace.clone();
        let button = |button_id: String,
                      glyph: &'static str,
                      workspace: Entity<Workspace>,
                      field: u8,
                      delta: i16| {
            gpui::div()
                .id(SharedString::from(button_id))
                .w(px(28.))
                .h(px((theme::NUMERIC_ROW_HEIGHT - 4.0) / 2.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_sm()
                .cursor_pointer()
                .bg(theme::button_bg(false))
                .text_color(theme::button_text(false))
                .text_xs()
                .child(glyph)
                .on_click(move |_event, window, cx| {
                    let generation = workspace.update(cx, |ws, _cx| {
                        ws.led_write_gen += 1;
                        ws.led_write_gen
                    });
                    let _block = workspace.update(cx, |ws, _cx| {
                        ws.edit_led_params(|p| {
                            let get = |p: &LedParams| match field {
                                0 => p.brightness,
                                1 => p.speed,
                                _ => p.color,
                            };
                            let max: i16 = if field == 2 { 7 } else { 4 };
                            let v = (get(p) as i16 + delta).clamp(0, max) as u8;
                            match field {
                                0 => p.brightness = v,
                                1 => p.speed = v,
                                _ => p.color = v,
                            }
                        });
                        ws.led_block.clone()
                    });
                    let _ = _block;
                    // Debounce: one LED write per adjustment burst
                    // instead of one per click (each write briefly
                    // restarts the effect on the device).
                    let workspace_bg = workspace.clone();
                    window
                        .spawn(cx, async move |cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(350))
                                .await;
                            let mut cx2 = cx.clone();
                            let current = workspace_bg.update(&mut cx2, |ws, _cx| {
                                (ws.led_write_gen == generation)
                                    .then(|| ws.led_block.clone())
                                    .flatten()
                            });
                            if let Some(block) = current
                                && let Err(e) = k::k681::transport::write_led(&block)
                            {
                                workspace_bg.update(cx, |ws, cx| {
                                    ws.status = format!("Error: {e}");
                                    cx.notify();
                                });
                            }
                        })
                        .detach();
                })
        };
        gpui::div()
            .opacity(if supported { 1.0 } else { 0.45 })
            .child(
                gpui::div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        gpui::div()
                            .w(px(theme::LABEL_WIDTH))
                            .text_sm()
                            .text_color(theme::COLOR_TEXT_MUTED)
                            .child(label.to_string()),
                    )
                    .child(
                        gpui::div()
                            .w(px(theme::NUMERIC_VALUE_WIDTH))
                            .h(px(theme::NUMERIC_ROW_HEIGHT))
                            .rounded_sm()
                            .bg(theme::COLOR_BG_INSET)
                            .border_1()
                            .border_color(theme::COLOR_BORDER)
                            .flex()
                            .items_center()
                            .justify_center()
                            .overflow_hidden()
                            .child(format!("{value}")),
                    )
                    .child(
                        gpui::div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(button(format!("{id}-inc"), "▲", workspace_up, field, 1))
                            .child(button(format!("{id}-dec"), "▼", workspace_down, field, -1)),
                    ),
            )
    };

    let read_button = gpui::div()
        .id(SharedString::from("fx-read"))
        .px_3()
        .py_1()
        .rounded_sm()
        .cursor_pointer()
        .bg(theme::button_bg(false))
        .text_color(theme::button_text(false))
        .child("Read device effects")
        .on_click({
            let workspace = workspace.clone();
            move |_event, window, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.status = "Reading effects...".to_string();
                    cx.notify();
                });
                let workspace_bg = workspace.clone();
                window
                    .spawn(cx, async move |cx| {
                        let msg = match k::k681::transport::read_led() {
                            Ok(block) => {
                                let rgb_table = k::k681::transport::read_rgb().ok();
                                workspace_bg.update(cx, |ws, cx| {
                                    ws.custom_active =
                                        led_effect_id(&block) == Some(LED_EFFECT_SELF_DEFINE);
                                    ws.fx_rgb_table = rgb_table;
                                    ws.led_block = Some(block);
                                    ws.status = "Read LED block".to_string();
                                    cx.notify();
                                });
                                return;
                            }
                            Err(e) => format!("Error: {e}"),
                        };
                        workspace_bg.update(cx, |ws, cx| {
                            ws.status = msg;
                            cx.notify();
                        });
                    })
                    .detach();
            }
        });

    // Color controls: preset buttons and R/G/B steppers edit triplet 0
    // of the current effect's record in the RGB table (like the RGB
    // tab's per-key editor), rather than a raw index stepper.
    let fx_triplet: [u8; 3] = current_id
        .and_then(|id| LED_EFFECTS.iter().position(|e| e.id == id))
        .and_then(|pos| {
            state.rgb_table.as_ref().map(|table| {
                let offset = 21 * (pos + 1);
                [
                    table.get(offset).copied().unwrap_or(0),
                    table.get(offset + 1).copied().unwrap_or(0),
                    table.get(offset + 2).copied().unwrap_or(0),
                ]
            })
        })
        .unwrap_or([0, 0, 0]);
    let color_opacity = if has_color { 1.0 } else { 0.45 };

    let mut preset_row = gpui::div().flex().flex_wrap().gap_2();
    const FX_PRESETS: [(&str, [u8; 3]); 7] = [
        ("Red", [255, 0, 0]),
        ("Green", [0, 255, 0]),
        ("Blue", [0, 0, 255]),
        ("Yellow", [255, 255, 0]),
        ("Magenta", [255, 0, 255]),
        ("Cyan", [0, 255, 255]),
        ("White", [255, 255, 255]),
    ];
    for (name, color) in FX_PRESETS {
        preset_row = preset_row.child(
            gpui::div()
                .id(SharedString::from(format!("fx-color-{name}")))
                .px_3()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .bg(theme::button_bg(
                    fx_triplet == color && params.is_some_and(|p| p.color == 0),
                ))
                .text_color(theme::button_text(
                    fx_triplet == color && params.is_some_and(|p| p.color == 0),
                ))
                .child(name.to_string())
                .on_click({
                    let workspace = workspace.clone();
                    move |_event, window, cx| {
                        let snapshot = {
                            let ws = workspace.read(cx);
                            (ws.fx_rgb_table.clone(), ws.led_block.clone())
                        };
                        let (Some(mut table), Some(mut block)) = snapshot else {
                            workspace.update(cx, |ws, cx| {
                                ws.status = "Read device effects first".to_string();
                                cx.notify();
                            });
                            return;
                        };
                        let Some(offset) = LED_EFFECTS
                            .iter()
                            .position(|e| Some(e.id) == led_effect_id(&block))
                            .map(|pos| 21 * (pos + 1))
                        else {
                            return;
                        };
                        if table.len() < offset + 3 {
                            return;
                        }
                        table[offset..offset + 3].copy_from_slice(&color);
                        if let Some(id) = led_effect_id(&block)
                            && let Some(mut p) = led_params(&block, id)
                        {
                            p.color = 0;
                            set_led_params(&mut block, id, p);
                        }
                        let workspace_bg = workspace.clone();
                        window
                            .spawn(cx, async move |cx| {
                                let result = (|table: &Vec<u8>, block: &Vec<u8>| -> k::k681::transport::Result<()> {
                                    k::k681::transport::write_rgb(table)?;
                                    k::k681::transport::write_led(block)
                                })(&table, &block);
                                let msg = match result {
                                    Ok(()) => {
                                        workspace_bg.update(cx, |ws, cx| {
                                            ws.fx_rgb_table = Some(table);
                                            ws.led_block = Some(block);
                                            ws.led_write_gen += 1;
                                            ws.status =
                                                "Effect color applied".to_string();
                                            cx.notify();
                                        });
                                        return;
                                    }
                                    Err(e) => format!("Error: {e}"),
                                };
                                workspace_bg.update(cx, |ws, cx| {
                                    ws.status = msg;
                                    cx.notify();
                                });
                            })
                            .detach();
                    }
                }),
        );
    }
    preset_row = preset_row.child(
        gpui::div()
            .id(SharedString::from("fx-colorful"))
            .px_3()
            .py_1()
            .rounded_sm()
            .cursor_pointer()
            .bg(theme::button_bg(params.is_some_and(|p| p.color == 7)))
            .text_color(theme::button_text(params.is_some_and(|p| p.color == 7)))
            .child("Colorful")
            .on_click({
                let workspace = workspace.clone();
                move |_event, window, cx| {
                    workspace.update(cx, |ws, _cx| {
                        ws.edit_led_params(|p| p.color = 7);
                    });
                    let block = workspace.read(cx).led_block.clone();
                    if let Some(block) = block {
                        let apply = apply_block(workspace.clone(), block, None, false);
                        apply(window, cx);
                    }
                }
            }),
    );

    let mut rgb_row = gpui::div().flex().flex_wrap().items_center().gap_4();
    for (ch, name) in [(0usize, "Red"), (1, "Green"), (2, "Blue")] {
        let value = fx_triplet[ch];
        let button = |button_id: String,
                      glyph: &'static str,
                      workspace: Entity<Workspace>,
                      ch: usize,
                      delta: i16| {
            gpui::div()
                .id(SharedString::from(button_id))
                .w(px(28.))
                .h(px((theme::NUMERIC_ROW_HEIGHT - 4.0) / 2.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_sm()
                .cursor_pointer()
                .bg(theme::button_bg(false))
                .text_color(theme::button_text(false))
                .text_xs()
                .child(glyph)
                .on_click(move |_event, window, cx| {
                    let generation = workspace.update(cx, |ws, _cx| {
                        ws.led_write_gen += 1;
                        let offset = ws.fx_record_offset();
                        if let (Some(table), Some(offset)) = (&mut ws.fx_rgb_table, offset)
                            && table.len() >= offset + 3
                        {
                            let v = table[offset + ch] as i16 + delta;
                            table[offset + ch] = v.clamp(0, 255) as u8;
                        }
                        ws.led_write_gen
                    });
                    let workspace_bg = workspace.clone();
                    window
                        .spawn(cx, async move |cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(350))
                                .await;
                            let mut cx2 = cx.clone();
                            let current = workspace_bg.update(&mut cx2, |ws, _cx| {
                                (ws.led_write_gen == generation)
                                    .then(|| (ws.fx_rgb_table.clone(), ws.led_block.clone()))
                            });
                            if let Some((Some(table), led_opt)) = current {
                                let mut led_write: Option<Vec<u8>> = None;
                                if let Some(mut block) = led_opt
                                    && let Some(id) = led_effect_id(&block)
                                    && let Some(mut p) = led_params(&block, id)
                                    && p.color != 0
                                {
                                    p.color = 0;
                                    set_led_params(&mut block, id, p);
                                    led_write = Some(block);
                                }
                                let result = (|table: &Vec<u8>| -> k::k681::transport::Result<()> {
                                    k::k681::transport::write_rgb(table)?;
                                    if let Some(block) = &led_write {
                                        k::k681::transport::write_led(block)?;
                                    }
                                    Ok(())
                                })(&table);
                                let msg = match result {
                                    Ok(()) => {
                                        workspace_bg.update(cx, |ws, cx| {
                                            ws.fx_rgb_table = Some(table);
                                            if let Some(block) = led_write {
                                                ws.led_block = Some(block);
                                            }
                                            cx.notify();
                                        });
                                        return;
                                    }
                                    Err(e) => format!("Error: {e}"),
                                };
                                workspace_bg.update(cx, |ws, cx| {
                                    ws.status = msg;
                                    cx.notify();
                                });
                            }
                        })
                        .detach();
                })
        };
        rgb_row = rgb_row.child(
            gpui::div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    gpui::div()
                        .w(px(theme::CHANNEL_LABEL_WIDTH))
                        .text_sm()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child(name.to_string()),
                )
                .child(ui::NumericInput::new(
                    format!("fx-rgb-{name}-input"),
                    value,
                    255,
                    workspace.clone(),
                    std::rc::Rc::new(move |ws: &mut Workspace, v: u8| {
                        let Some(offset) = ws.fx_record_offset() else {
                            return;
                        };
                        let table_clone = {
                            let Some(table) = &mut ws.fx_rgb_table else {
                                return;
                            };
                            if table.len() < offset + 3 {
                                return;
                            }
                            table[offset + ch] = v;
                            table.clone()
                        };
                        let mut led_write: Option<Vec<u8>> = None;
                        if let Some(mut block) = ws.led_block.clone()
                            && let Some(id) = led_effect_id(&block)
                            && let Some(mut p) = led_params(&block, id)
                            && p.color != 0
                        {
                            p.color = 0;
                            set_led_params(&mut block, id, p);
                            led_write = Some(block);
                        }
                        let result = (|table: &Vec<u8>| -> k::k681::transport::Result<()> {
                            k::k681::transport::write_rgb(table)?;
                            if let Some(block) = &led_write {
                                k::k681::transport::write_led(block)?;
                            }
                            Ok(())
                        })(&table_clone);
                        match result {
                            Ok(()) => {
                                if let Some(block) = led_write {
                                    ws.led_block = Some(block);
                                }
                                ws.led_write_gen += 1;
                                ws.status = "Effect color applied".to_string();
                            }
                            Err(e) => {
                                ws.status = format!("Error: {e}");
                            }
                        }
                    }) as std::rc::Rc<dyn Fn(&mut Workspace, u8)>,
                ))
                .child(
                    gpui::div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(button(
                            format!("fx-rgb-{name}-inc"),
                            "▲",
                            workspace.clone(),
                            ch,
                            1,
                        ))
                        .child(button(
                            format!("fx-rgb-{name}-dec"),
                            "▼",
                            workspace.clone(),
                            ch,
                            -1,
                        )),
                ),
        );
    }

    let color_controls = gpui::div()
        .flex()
        .flex_col()
        .gap_2()
        .opacity(color_opacity)
        .child(ui::section_label("Color"))
        .child(preset_row)
        .child(rgb_row);

    let content = gpui::div()
        .flex()
        .flex_col()
        .gap_3()
        .child(read_button)
        .child(
            gpui::div()
                .flex()
                .items_center()
                .gap_2()
                .child(ui::section_label("Current"))
                .child(current_label),
        )
        .child(ui::section_label("Effect"))
        .child(effect_row)
        .child(make_stepper(
            "fx-brightness",
            "Brightness (0-4)",
            params.map(|p| p.brightness).unwrap_or(0),
            has_brightness,
            0,
            &workspace,
        ))
        .child(make_stepper(
            "fx-speed",
            "Speed (0-4)",
            params.map(|p| p.speed).unwrap_or(0),
            has_speed,
            1,
            &workspace,
        ))
        .child(color_controls)
        .child(
            gpui::div()
                .text_sm()
                .text_color(theme::COLOR_TEXT_MUTED)
                .child("Changes apply immediately. Dimmed controls are not supported by the selected effect."),
        );

    gpui::div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            gpui::div()
                .flex()
                .flex_col()
                .gap_1()
                .child(gpui::div().text_xl().child("Effects"))
                .child(
                    gpui::div()
                        .text_sm()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child("Built-in lighting effects with per-effect brightness, speed and color."),
                ),
        )
        .child(ui::group("Lighting effect", content))
}

struct SettingsPanelState {
    block: Option<Vec<u8>>,
    device_name: Option<String>,
}

fn settings_panel(workspace: Entity<Workspace>, state: SettingsPanelState) -> impl IntoElement {
    use k::k681::protocol::{
        LED_EFFECT_SELF_DEFINE, LED_SENSITIVITY_OFFSET, LED_SLEEP_OFFSET, LED_TOGGLE_OFFSET,
        led_effect_id,
    };

    let byte = |offset: usize| {
        state
            .block
            .as_deref()
            .and_then(|b| b.get(offset).copied())
            .unwrap_or(0)
    };
    let sensitivity = byte(LED_SENSITIVITY_OFFSET);
    let sleep_code = byte(LED_SLEEP_OFFSET);
    let autodetect = state.block.is_some() && byte(LED_TOGGLE_OFFSET) == 0;
    let tap_enabled = state.block.is_some() && sensitivity != 0;
    let loaded = state.block.is_some();
    let dimmed = if loaded { 1.0 } else { 0.45 };

    let read_button = gpui::div()
        .id(SharedString::from("set-read"))
        .px_3()
        .py_1()
        .rounded_sm()
        .cursor_pointer()
        .bg(theme::button_bg(false))
        .text_color(theme::button_text(false))
        .child("Read settings")
        .on_click({
            let workspace = workspace.clone();
            move |_event, window, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.status = "Reading settings...".to_string();
                    cx.notify();
                });
                let workspace_bg = workspace.clone();
                window
                    .spawn(cx, async move |cx| {
                        let msg = match k::k681::transport::read_led() {
                            Ok(block) => {
                                workspace_bg.update(cx, |ws, cx| {
                                    ws.custom_active =
                                        led_effect_id(&block) == Some(LED_EFFECT_SELF_DEFINE);
                                    ws.led_block = Some(block);
                                    ws.status = "Read settings".to_string();
                                    cx.notify();
                                });
                                return;
                            }
                            Err(e) => format!("Error: {e}"),
                        };
                        workspace_bg.update(cx, |ws, cx| {
                            ws.status = msg;
                            cx.notify();
                        });
                    })
                    .detach();
            }
        });

    let device_content = gpui::div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            gpui::div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    state
                        .device_name
                        .clone()
                        .unwrap_or_else(|| "Not detected".to_string()),
                )
                .child(gpui::div().flex_1())
                .child(device_dot(state.device_name.is_some(), 10.0)),
        )
        .child(read_button)
        .child(
            gpui::div()
                .text_sm()
                .text_color(theme::COLOR_TEXT_MUTED)
                .child("Writes are verified against the K681 LED block signature before sending."),
        );

    let sensitivity_value = if sensitivity == 0 {
        "Off".to_string()
    } else {
        format!("{sensitivity}")
    };
    let sleep_value = if sleep_code == 0 {
        "Off".to_string()
    } else {
        format!("{}s", sleep_code as u16 * 30)
    };
    let hardware_content = gpui::div()
        .flex()
        .flex_col()
        .gap_2()
        .opacity(dimmed)
        .child(
            gpui::div()
                .flex()
                .items_center()
                .gap_3()
                .child(ui::numeric_stepper(ui::NumericStepperParams {
                    id: "set-sensitivity",
                    label: "Tap sensitivity",
                    value: sensitivity_value,
                    workspace: workspace.clone(),
                    label_width: theme::LABEL_WIDTH,
                    input: Some((
                        sensitivity,
                        127,
                        std::rc::Rc::new(|ws: &mut Workspace, v: u8| {
                            ws.edit_led_byte(LED_SENSITIVITY_OFFSET, |_| {
                                if v == 0 { 0 } else { v.max(10) }
                            });
                        }) as ui::NumericApply,
                    )),
                    dec: std::rc::Rc::new(|ws: &mut Workspace| {
                        ws.edit_led_byte(
                            LED_SENSITIVITY_OFFSET,
                            |v| {
                                if v <= 10 { 0 } else { v - 1 }
                            },
                        );
                    }) as ui::StepApply,
                    inc: std::rc::Rc::new(|ws: &mut Workspace| {
                        ws.edit_led_byte(LED_SENSITIVITY_OFFSET, |v| {
                            if v == 0 { 10 } else { (v + 1).min(127) }
                        });
                    }) as ui::StepApply,
                }))
                .child(ui::button(
                    "set-tap".to_string(),
                    "Tap mode".to_string(),
                    tap_enabled,
                    workspace.clone(),
                    |ws| {
                        ws.edit_led_byte(LED_SENSITIVITY_OFFSET, |v| if v == 0 { 64 } else { 0 });
                    },
                )),
        )
        .child(
            gpui::div()
                .flex()
                .items_center()
                .gap_3()
                .child(ui::numeric_stepper(ui::NumericStepperParams {
                    id: "set-sleep",
                    label: "Sleep after",
                    value: sleep_value,
                    workspace: workspace.clone(),
                    label_width: theme::LABEL_WIDTH,
                    input: Some((
                        sleep_code,
                        40,
                        std::rc::Rc::new(|ws: &mut Workspace, v: u8| {
                            ws.edit_led_byte(LED_SLEEP_OFFSET, |_| v.min(40));
                        }) as ui::NumericApply,
                    )),
                    dec: std::rc::Rc::new(|ws: &mut Workspace| {
                        ws.edit_led_byte(LED_SLEEP_OFFSET, |v| v.saturating_sub(1));
                    }) as ui::StepApply,
                    inc: std::rc::Rc::new(|ws: &mut Workspace| {
                        ws.edit_led_byte(LED_SLEEP_OFFSET, |v| (v + 1).min(40));
                    }) as ui::StepApply,
                }))
                .child(ui::button(
                    "set-autodetect".to_string(),
                    "Sleep autodetect".to_string(),
                    autodetect,
                    workspace.clone(),
                    |ws| {
                        ws.edit_led_byte(LED_TOGGLE_OFFSET, |v| if v == 0 { 1 } else { 0 });
                    },
                )),
        )
        .child(
            gpui::div()
                .text_sm()
                .text_color(theme::COLOR_TEXT_MUTED)
                .child("Settings are stored on the device; changes write after a short pause."),
        );

    gpui::div()
        .flex()
        .flex_col()
        .gap_3()
        .child(ui::group("Device", device_content))
        .child(ui::group("Hardware settings", hardware_content))
}

fn main() {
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
        let tray = std::panic::catch_unwind(std::panic::AssertUnwindSafe(build_tray))
            .ok()
            .flatten();
        if tray.is_some() {
            TRAY_AVAILABLE.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        let _tray = tray;
        gtk::glib::MainLoop::new(None, false).run();
    });

    let app = gpui_platform::application().with_quit_mode(gpui::QuitMode::Explicit);
    app.run(|cx: &mut gpui::App| {
        let workspace = cx.new(|_| Workspace::new());

        // App-level background loop: drains tray events and polls the
        // music streamer. Lives independently of any window, so the
        // app keeps running (and music keeps playing) with no window.
        static BACKGROUND_TASK: std::sync::OnceLock<gpui::Task<()>> = std::sync::OnceLock::new();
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
                        workspace_bg.update(&mut cx, |ws, cx| {
                            if ws.device_name != detected {
                                ws.device_name = detected;
                                cx.notify();
                            }
                        });
                    }
                    let pending_block = workspace_bg.update(&mut cx, |ws, _cx| {
                        if ws.led_pending
                            && ws.led_last_edit.is_some_and(|t| {
                                t.elapsed() >= std::time::Duration::from_millis(350)
                            })
                        {
                            ws.led_pending = false;
                            ws.led_block.clone()
                        } else {
                            None
                        }
                    });
                    if let Some(block) = pending_block
                        && let Err(e) = k::k681::transport::write_led(&block)
                    {
                        workspace_bg.update(&mut cx, |ws, cx| {
                            ws.status = format!("Error: {e}");
                            cx.notify();
                        });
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
        let _ = BACKGROUND_TASK.set(task);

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
                && let Some(tray) = make_tray()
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

#[cfg(test)]
mod tests {
    use super::{DeviceKind, DeviceTab, Profile, hex_dump};

    #[test]
    fn hex_dump_formats_offset_lines() {
        assert_eq!(hex_dump(&[0x5a, 0xa5, 0x10]), "0000: 5a a5 10");
        let block = vec![0u8; 128];
        assert_eq!(hex_dump(&block).lines().count(), 8);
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
    fn planar_body_converts_to_interleaved() {
        let mut body = vec![0u8; 384];
        body[5] = 10;
        body[126 + 5] = 20;
        body[252 + 5] = 30;
        let out = super::planar_to_interleaved(&body);
        assert_eq!(out.len(), 378);
        assert_eq!(&out[15..18], &[10, 20, 30]);
    }

    #[test]
    fn preset_click_toggles_off_when_active() {
        assert_eq!(
            super::toggled_preset_color([255, 255, 0], [255, 255, 0]),
            [0, 0, 0]
        );
        assert_eq!(
            super::toggled_preset_color([255, 0, 0], [255, 255, 0]),
            [255, 255, 0]
        );
    }

    #[test]
    fn set_slot_color_writes_planes() {
        let mut body = vec![0u8; 384];
        super::set_slot_color(&mut body, 7, [1, 2, 3]);
        assert_eq!(body[7], 1);
        assert_eq!(body[126 + 7], 2);
        assert_eq!(body[252 + 7], 3);
        super::set_slot_color(&mut body, 200, [9, 9, 9]);
        assert_eq!(body[200], 0);
    }

    #[test]
    fn dirty_only_when_edit_differs_from_device() {
        let mut ws = super::Workspace::new();
        let mut body = vec![0u8; 384];
        body[5] = 10;
        body[126 + 5] = 20;
        body[252 + 5] = 30;
        ws.rgb_body = Some(body.clone());
        ws.rgb_device_body = Some(body);
        ws.rgb_selected = Some(5);
        ws.set_rgb_edit([10, 20, 30]);
        assert!(!ws.rgb_dirty[5]);
        ws.set_rgb_edit([10, 20, 31]);
        assert!(ws.rgb_dirty[5]);
        ws.set_rgb_edit([10, 20, 30]);
        assert!(!ws.rgb_dirty[5]);
    }

    #[test]
    fn device_tab_sets_are_distinct() {
        assert!(DeviceKind::K681.tabs().contains(&DeviceTab::Rgb));
        assert!(!DeviceKind::M725.tabs().contains(&DeviceTab::Rgb));
        assert!(DeviceKind::K681.tabs().contains(&DeviceTab::Music));
        assert!(!DeviceKind::M725.tabs().contains(&DeviceTab::Music));
    }
}
