//! Window shell: root view, sidebar, and tab bar.

use crate::k;
use crate::k::k681::planar::planar_to_interleaved;
use crate::k::k681::ui::effects::{EffectsPanelState, effects_panel};
use crate::k::k681::ui::macros::{MacrosPanelState, macros_panel};
use crate::k::k681::ui::mapping::{MappingPanelState, mapping_panel};
use crate::k::k681::ui::music::{MusicPanelState, music_panel};
use crate::k::k681::ui::preview::KeyboardPreview;
use crate::k::k681::ui::reflex::{ReflexPanelState, reflex_panel};
use crate::k::k681::ui::rgb::{RgbPanelState, rgb_panel};
use crate::k::k681::ui::settings::{SettingsPanelState, profiles_group, settings_panel};
use crate::m;
use crate::theme;
use crate::ui;
use crate::workspace::{DeviceKind, DeviceTab, Profile, Workspace};
use gpui::prelude::*;
use gpui::{Context, Entity, IntoElement, Render, SharedString, Styled, Window, px};

/// Dim blue tint for region keys while picking a game region.
const REGION_HIGHLIGHT: [u8; 3] = [35, 45, 80];

pub(crate) struct RootView {
    pub(crate) workspace: Entity<Workspace>,
    pub(crate) sidebar: Entity<Sidebar>,
    pub(crate) tabbar: Entity<TabBar>,
}

impl RootView {
    pub(crate) fn with_workspace(workspace: Entity<Workspace>, cx: &mut Context<Self>) -> Self {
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
            None => {
                let denied = k::k681::transport::TransportError::PermissionDenied.to_string();
                if status.ends_with(&denied) {
                    denied
                } else {
                    status.clone()
                }
            }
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
        let mut preview_colors: Vec<u8> =
            if active_tab == DeviceTab::ReflexTap && ws.reflex_game.is_active() {
                ws.reflex_game.frame()
            } else if let Some(frame) = ws.music_preview {
                frame.to_vec()
            } else {
                Vec::new()
            };
        if active_tab == DeviceTab::ReflexTap && !ws.reflex_game.is_active() {
            preview_colors = vec![0u8; k::k681::protocol::MUSIC_FRAME_LEN];
            for slot in ws.game_region_slots() {
                let s = slot as usize;
                if s * 3 + 2 < preview_colors.len() {
                    preview_colors[s * 3..s * 3 + 3].copy_from_slice(&REGION_HIGHLIGHT);
                }
            }
        }
        if preview_colors.is_empty()
            && let Some(block) = &ws.led_block
            && k::k681::effects_sim::active(block)
        {
            preview_colors = ws.preview_sim.frame().to_vec();
        }
        if preview_colors.is_empty()
            && let Some(body) = &ws.rgb_body
        {
            preview_colors = planar_to_interleaved(body);
        }

        let available_w_raw: f32 = window.bounds().size.width.into();
        let sidebar_visible = sidebar_open && available_w_raw >= 640.0;
        let mut available_w = available_w_raw;
        if sidebar_visible {
            available_w -= theme::SIDEBAR_WIDTH;
        }
        let available_w = (available_w - 48.0).max(320.0);
        let scale = (available_w / k::k681::layout::CANVAS_W).clamp(0.15, 2.2);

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
                                    ws.save_state();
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
                    .child(if sidebar_visible {
                        self.sidebar.clone().into_any_element()
                    } else {
                        gpui::div().w(px(0.)).into_any_element()
                    })
                    .child(
                        gpui::div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .min_w(px(0.))
                            .min_h(px(0.))
                            .child(self.tabbar.clone())
                            .child(
                                gpui::div()
                                    .id(SharedString::from("main-scroll"))
                                    .flex_1()
                                    .min_w(px(0.))
                                    .min_h(px(0.))
                                    .p_4()
                                    .overflow_y_scroll()
                                    .overflow_x_scroll()
                                    .child(match active_tab {
                                        DeviceTab::Preview => match active_device {
                                            DeviceKind::K681 => gpui::div()
                                                .flex()
                                                .justify_center()
                                                .child(KeyboardPreview {
                                                    scale,
                                                    colors: preview_colors.clone(),
                                                    workspace: Some(self.workspace.clone()),
                                                })
                                                .into_any_element(),
                                            DeviceKind::M725 => gpui::div()
                                                .child("Mouse support is deferred.")
                                                .into_any_element(),
                                        },
                                        DeviceTab::ReflexTap => match active_device {
                                            DeviceKind::K681 => reflex_panel(
                                                self.workspace.clone(),
                                                ReflexPanelState {
                                                    scale,
                                                    colors: preview_colors.clone(),
                                                    active: ws.reflex_game.is_active(),
                                                    over: ws.reflex_game.is_over(),
                                                    score: ws.reflex_game.score(),
                                                    strikes: ws.reflex_game.strikes(),
                                                    combo: ws.reflex_game.combo(),
                                                    best_combo: ws.reflex_game.best_combo(),
                                                    best_score: ws.game_best_score,
                                                    multiplier: ws.reflex_game.score_multiplier(),
                                                    saved_custom: ws.is_saved_custom_selected(),
                                                    region_open: ws.game_region_open,
                                                    region_choices: ws.region_choices(),
                                                    region_current: ws.game_region_sel.clone(),
                                                    region_renaming: ws.game_region_renaming.clone(),
                                                    region_rename_seq: ws.game_region_rename_seq,
                                                    toggle_bounds: ws.game_region_toggle_bounds.clone(),
                                                    secs: ws.reflex_game.elapsed_ms() / 1000,
                                                    region_label: ws.game_region_label(),
                                                    warning: ws.game_warning.clone(),
                                                },
                                            )
                                            .into_any_element(),
                                            DeviceKind::M725 => gpui::div()
                                                .child("Mouse support is deferred.")
                                                .into_any_element(),
                                        },
                                        DeviceTab::Mapping => mapping_panel(
                                            self.workspace.clone(),
                                            scale,
                                            MappingPanelState {
                                                matrix: ws.matrix_body.clone(),
                                                device: ws.matrix_device.clone(),
                                                layer: ws.mapping_layer,
                                                selected: ws.mapping_selected,
                                                macro_names: ws.macros.as_ref().map(|macros| {
                                                    macros.iter().map(|m| m.name.clone()).collect()
                                                }),
                                            },
                                        )
                                        .into_any_element(),
                                        DeviceTab::Macros => macros_panel(
                                            self.workspace.clone(),
                                            MacrosPanelState {
                                                macros: ws.macros.clone(),
                                                device_blob: ws.macro_device_blob.clone(),
                                                selected: ws.macro_selected,
                                                renaming: ws.macro_renaming,
                                                rename_seq: ws.macro_rename_seq,
                                            },
                                        )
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
                                                    tap_last_value: ws.tap_last_value,
                                                },
                                            ))
                                            .child(profiles_group(self.workspace.clone()))
                                            .child(
                                                gpui::div()
                                                    .text_sm()
                                                    .text_color(theme::COLOR_TEXT_MUTED)
                                                    .child("Raw settings block"),
                                            )
                                            .child(
                                                gpui::div()
                                                    .relative()
                                                    .bg(theme::COLOR_BG_INSET)
                                                    .border_1()
                                                    .border_color(theme::COLOR_BORDER)
                                                    .rounded_sm()
                                                    .pl_2()
                                                    .pr_10()
                                                    .py_1()
                                                    .font(ui::mono_font())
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
                                                    )
                                                    .child(
                                                        gpui::div()
                                                            .id(SharedString::from("copy-status"))
                                                            .absolute()
                                                            .top_1()
                                                            .right_1()
                                                            .px_2()
                                                            .py_1()
                                                            .rounded_sm()
                                                            .bg(theme::COLOR_BG_RAISED)
                                                            .cursor_pointer()
                                                            .child(ui::icon(
                                                                ui::ICON_COPY,
                                                                13.0,
                                                                theme::COLOR_TEXT,
                                                            ))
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

pub(crate) struct Sidebar {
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
            .filter(|(_, p)| p.device == ws.active_device.model_name())
            .collect();
        let renaming = ws.profile_renaming;
        let rename_seq = ws.profile_rename_seq;

        let profile_rows =
            gpui::div()
                .flex()
                .flex_col()
                .gap_1()
                .children(device_profiles.into_iter().map(|(i, p)| {
                    let is_selected = selected_profile == Some(i);
                    let editing_this = renaming == Some(i);
                    let label = if editing_this {
                        gpui::div().child(ui::InlineRename::new(
                            format!("profile-rename-{i}-{rename_seq}"),
                            p.name.clone(),
                            "Profile name",
                            self.workspace.clone(),
                            std::rc::Rc::new(move |ws: &mut Workspace, value: String| {
                                if !value.trim().is_empty()
                                    && let Some(profile) = ws.profiles.get_mut(i)
                                {
                                    profile.name = value;
                                    ws.save_profiles();
                                }
                                ws.profile_renaming = None;
                            }) as ui::TextApply,
                            |ws: &mut Workspace| ws.profile_renaming = None,
                        ))
                    } else {
                        gpui::div().child(p.name.clone())
                    };
                    let mut base = gpui::div()
                        .id(SharedString::from(format!("profile-{i}")))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .child(label)
                        .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                            let index = i;
                            this.workspace.update(cx, |ws, cx| {
                                match ui::row_click(editing_this, event.click_count()) {
                                    ui::RowClick::Ignore => {}
                                    ui::RowClick::BeginRename => {
                                        ws.selected_profile = Some(index);
                                        ws.profile_renaming = Some(index);
                                        ws.profile_rename_seq += 1;
                                        ws.save_state();
                                    }
                                    ui::RowClick::Select => {
                                        ws.selected_profile = Some(index);
                                        ws.profile_renaming = None;
                                        ws.save_state();
                                    }
                                }
                                cx.notify();
                            });
                        }));
                    if !editing_this {
                        base = base.tooltip(move |_window, cx| {
                            cx.new(|_| ui::HintTooltip::text("Double-click to rename"))
                                .into()
                        });
                    }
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
                    .flex_wrap()
                    .gap_2()
                    .child(sidebar_button(
                        "new-profile",
                        "+ New",
                        self.workspace.clone(),
                        |ws| {
                            let device = ws.active_device.model_name().to_string();
                            ws.profiles.push(Profile {
                                name: "New profile".to_string(),
                                device,
                                led: Vec::new(),
                                matrix: Vec::new(),
                                rgb: Vec::new(),
                                color_groups: Vec::new(),
                                macro_blob: Vec::new(),
                            });
                            ws.selected_profile = Some(ws.profiles.len() - 1);
                            ws.profile_renaming = None;
                            ws.save_profiles();
                            ws.save_state();
                        },
                    ))
                    .child(sidebar_button(
                        "delete-profile",
                        "Delete",
                        self.workspace.clone(),
                        |ws| {
                            if let Some(idx) = ws.selected_profile
                                && idx < ws.profiles.len()
                            {
                                ws.profiles.remove(idx);
                                ws.selected_profile = if ws.profiles.is_empty() {
                                    None
                                } else {
                                    Some(idx.saturating_sub(1))
                                };
                                ws.profile_renaming = None;
                                ws.save_profiles();
                                ws.save_state();
                            }
                        },
                    ))
                    .child(sidebar_button(
                        "duplicate-profile",
                        "Duplicate",
                        self.workspace.clone(),
                        |ws| {
                            if let Some(idx) = ws.selected_profile
                                && idx < ws.profiles.len()
                            {
                                let mut copy = ws.profiles[idx].clone();
                                copy.name = format!("{} copy", copy.name);
                                ws.profiles.insert(idx + 1, copy);
                                ws.selected_profile = Some(idx + 1);
                                ws.profile_renaming = None;
                                ws.save_profiles();
                                ws.save_state();
                            }
                        },
                    )),
            )
    }
}

fn sidebar_button(
    id: &str,
    label: &str,
    workspace: Entity<Workspace>,
    apply: impl Fn(&mut Workspace) + 'static,
) -> impl IntoElement {
    gpui::div()
        .id(SharedString::from(id.to_string()))
        .px_3()
        .py_1()
        .rounded_sm()
        .bg(theme::COLOR_BG_RAISED)
        .cursor_pointer()
        .child(label.to_string())
        .on_click(move |_event, _window, cx| {
            workspace.update(cx, |ws, cx| {
                apply(ws);
                cx.notify();
            });
        })
}

pub(crate) struct TabBar {
    workspace: Entity<Workspace>,
}

impl Render for TabBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ws = self.workspace.read(cx);
        let active_tab = ws.active_tab;
        let active_device = ws.active_device;
        gpui::div()
            .flex()
            .flex_wrap()
            .gap_1()
            .px_3()
            .py_2()
            .bg(theme::COLOR_BG_TABBAR)
            .border_b_1()
            .border_color(theme::COLOR_BORDER)
            .children(active_device.tabs().iter().map(|tab| {
                let active = active_tab == *tab;
                let workspace = self.workspace.clone();
                let label = tab.label();
                let glyph = match *tab {
                    DeviceTab::Preview => ui::ICON_KEYBOARD,
                    DeviceTab::ReflexTap => ui::ICON_TIMER,
                    DeviceTab::Mapping => ui::ICON_LAYERS,
                    DeviceTab::Macros => ui::ICON_LIST,
                    DeviceTab::Rgb => ui::ICON_PALETTE,
                    DeviceTab::Effects => ui::ICON_DISC,
                    DeviceTab::Music => ui::ICON_PLAY,
                    DeviceTab::Settings => ui::ICON_GEAR,
                };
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
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(ui::icon(
                        glyph,
                        13.0,
                        if active {
                            theme::COLOR_TEXT_ACTIVE
                        } else {
                            theme::COLOR_TEXT_MUTED
                        },
                    ))
                    .child(label)
                    .on_click(move |_event, window, cx| {
                        workspace.update(cx, |ws, cx| {
                            ws.active_tab = *tab;
                            ws.save_state();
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
                                                ws.set_led_block(block);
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
                            if *tab == DeviceTab::Mapping
                                && workspace.read(cx).matrix_body.is_none()
                            {
                                let workspace_bg = workspace.clone();
                                window
                                    .spawn(cx, async move |cx| {
                                        let msg = match k::k681::transport::read_all_matrix() {
                                            Ok(matrix) => {
                                                workspace_bg.update(cx, |ws, cx| {
                                                    ws.matrix_device = Some(matrix.clone());
                                                    ws.matrix_body = Some(matrix);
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
                                if *tab == DeviceTab::Macros
                                    && workspace.read(cx).macro_device_blob.is_none()
                                {
                                    let workspace_bg = workspace.clone();
                                    window
                                        .spawn(cx, async move |cx| {
                                            let msg = match k::k681::transport::read_macro_blob() {
                                                Ok(blob) => {
                                                    match k::k681::macros::decode_blob(&blob) {
                                                        Ok(defs) => {
                                                            let count = defs.len();
                                                            workspace_bg.update(cx, |ws, cx| {
                                                                ws.macro_device_blob = Some(blob);
                                                                ws.macro_selected = if count > 0 {
                                                                    Some(0)
                                                                } else {
                                                                    None
                                                                };
                                                                ws.macros = Some(defs);
                                                                ws.macro_renaming = None;
                                                                cx.notify();
                                                            });
                                                            return;
                                                        }
                                                        Err(e) => format!("Error: {e}"),
                                                    }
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
                            }
                        }
                    })
            }))
    }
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
                .child(ui::device_dot(detected, 8.0)),
        )
        .on_click({
            let workspace = workspace.clone();
            move |_event, _window, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.active_device = device;
                    ws.active_tab = DeviceTab::Preview;
                    ws.profile_renaming = None;
                    ws.ensure_selected_profile();
                    ws.save_state();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_dump_formats_offset_lines() {
        assert_eq!(hex_dump(&[0x5a, 0xa5, 0x10]), "0000: 5a a5 10");
        let block = vec![0u8; 128];
        assert_eq!(hex_dump(&block).lines().count(), 8);
    }
}
