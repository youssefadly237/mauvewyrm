//! Device status, hardware settings, and profile capture/flash panel.

use crate::k::k681::protocol::{
    COLOR_GROUP_BODY_LEN, LED_OS_MODE_OFFSET, LED_SENSITIVITY_OFFSET, LED_SLEEP_OFFSET,
    LED_TOGGLE_OFFSET, MACRO_MAX_LEN,
};
use crate::k::k681::transport;
use crate::theme;
use crate::ui;
use crate::workspace::Workspace;
use gpui::prelude::*;
use gpui::{Entity, IntoElement, SharedString, Styled, px};

struct Written {
    matrix: bool,
    led: bool,
    rgb: bool,
    color_groups: bool,
    macro_blob: bool,
}

impl Written {
    fn any(&self) -> bool {
        self.matrix || self.led || self.rgb || self.color_groups || self.macro_blob
    }
}

pub(crate) fn profiles_group(workspace: Entity<Workspace>) -> impl IntoElement {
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
                                transport::read_led(),
                                transport::read_all_matrix(),
                                transport::read_rgb(),
                                transport::read_color_groups(),
                                transport::read_macro_blob(),
                            );
                            let first_error = [
                                &result.0, &result.1, &result.2, &result.3, &result.4,
                            ]
                            .iter()
                            .find_map(|r| r.as_ref().err());
                            let msg = if let Some(e) = first_error {
                                format!("Error: {e}")
                            } else {
                                let (Ok(led), Ok(matrix), Ok(rgb), Ok(color_groups), Ok(macro_blob)) =
                                    result
                                else {
                                    unreachable!("first_error checked above")
                                };
                                let mut msg = format!(
                                    "Captured LED {}B, matrix {}B, RGB table {}B, color groups {}B, macros {}B",
                                    led.len(),
                                    matrix.len(),
                                    rgb.len(),
                                    color_groups.len(),
                                    macro_blob.len()
                                );
                                workspace_bg.update(cx, |ws, cx| {
                                    let captured = ws
                                        .selected_profile
                                        .is_some_and(|idx| idx < ws.profiles.len());
                                    if captured {
                                        let idx = ws.selected_profile.expect("checked above");
                                        ws.profiles[idx].led = led.clone();
                                        ws.set_led_block(led.clone());
                                        ws.profiles[idx].matrix = matrix;
                                        ws.profiles[idx].rgb = rgb;
                                        ws.profiles[idx].color_groups = color_groups;
                                        ws.profiles[idx].macro_blob = macro_blob;
                                        ws.save_profiles();
                                    } else {
                                        msg = "No selected profile".to_string();
                                    }
                                    ws.status = msg.clone();
                                    cx.notify();
                                });
                                msg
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
                                .cloned()
                        };
                        workspace.update(cx, |ws, cx| {
                            ws.status = "Flashing...".to_string();
                            cx.notify();
                        });
                        let workspace_bg = workspace.clone();
                        window.spawn(cx, async move |cx| {
                            let msg = match snapshot {
                                Some(profile) => {
                                    let sizes_ok = profile.led.len() == 128
                                        && profile.matrix.len() == 2048
                                        && (profile.rgb.is_empty() || profile.rgb.len() == 512)
                                        && (profile.color_groups.is_empty()
                                            || profile.color_groups.len() == COLOR_GROUP_BODY_LEN)
                                        && profile.macro_blob.len() <= MACRO_MAX_LEN;
                                    if !sizes_ok {
                                        format!(
                                            "Profile sizes are LED {}B, matrix {}B, RGB table {}B, color groups {}B, macros {}B; expected 128/2048/512/{}/<={}",
                                            profile.led.len(),
                                            profile.matrix.len(),
                                            profile.rgb.len(),
                                            profile.color_groups.len(),
                                            profile.macro_blob.len(),
                                            COLOR_GROUP_BODY_LEN,
                                            MACRO_MAX_LEN
                                        )
                                    } else {
                                        let results = [
                                            ("Matrix", transport::write_all_matrix(&profile.matrix)),
                                            ("LED", transport::write_led(&profile.led)),
                                            (
                                                "RGB",
                                                if profile.rgb.is_empty() {
                                                    Ok(())
                                                } else {
                                                    transport::write_rgb(&profile.rgb)
                                                },
                                            ),
                                            (
                                                "Color groups",
                                                if profile.color_groups.is_empty() {
                                                    Ok(())
                                                } else {
                                                    transport::write_color_groups(&profile.color_groups)
                                                },
                                            ),
                                            (
                                                "Macro",
                                                if profile.macro_blob.is_empty() {
                                                    Ok(())
                                                } else {
                                                    transport::write_macro_blob(&profile.macro_blob)
                                                },
                                            ),
                                        ];
                                        let written = Written {
                                            matrix: results[0].1.is_ok(),
                                            led: results[1].1.is_ok(),
                                            rgb: results[2].1.is_ok(),
                                            color_groups: results[3].1.is_ok(),
                                            macro_blob: results[4].1.is_ok(),
                                        };
                                        if written.any() {
                                            workspace_bg.update(cx, |ws, cx| {
                                                if written.led {
                                                    ws.set_led_block(profile.led.clone());
                                                }
                                                if written.matrix {
                                                    ws.matrix_body = None;
                                                    ws.matrix_device = None;
                                                }
                                                if written.rgb || written.color_groups {
                                                    ws.rgb_body = None;
                                                    ws.rgb_device_body = None;
                                                }
                                                if written.rgb {
                                                    ws.fx_rgb_table = None;
                                                }
                                                if written.macro_blob {
                                                    ws.macro_device_blob = None;
                                                    ws.macros = None;
                                                    ws.macro_selected = None;
                                                    ws.macro_renaming = None;
                                                }
                                                cx.notify();
                                            });
                                        }
                                        match results
                                            .iter()
                                            .find_map(|(label, res)| res.as_ref().err().map(|e| (label, e)))
                                        {
                                            Some((label, e)) => format!("{label} error: {e}"),
                                            None => "Flashed selected profile".to_string(),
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

pub(crate) struct SettingsPanelState {
    pub(crate) block: Option<Vec<u8>>,
    pub(crate) device_name: Option<String>,
    pub(crate) tap_last_value: u8,
}

pub(crate) fn settings_panel(
    workspace: Entity<Workspace>,
    state: SettingsPanelState,
) -> impl IntoElement {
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
    let is_mac = state.block.is_some() && byte(LED_OS_MODE_OFFSET) != 0;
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
                        let msg = match transport::read_led() {
                            Ok(block) => {
                                workspace_bg.update(cx, |ws, cx| {
                                    ws.set_led_block(block);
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
                .child(ui::device_dot(state.device_name.is_some(), 10.0)),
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
    let sensitivity_display = if sensitivity == 0 {
        state.tap_last_value
    } else {
        sensitivity
    };
    let sleep_value = if sleep_code == 0 {
        "Off".to_string()
    } else {
        format!("{}s", sleep_code as u16 * 30)
    };
    let tap_label = if sensitivity == 0 {
        "Tap sensitivity off (0-127)".to_string()
    } else {
        format!(
            "Tap sensitivity \u{2248}{:.2}s (0-127)",
            sensitivity as f32 * 0.02
        )
    };
    let sleep_secs = sleep_code as u16 * 30;
    let sleep_label = if sleep_code == 0 {
        "Sleep after off (0-40)".to_string()
    } else if sleep_secs < 60 {
        format!("Sleep after {sleep_secs}s (0-40)")
    } else if sleep_secs.is_multiple_of(60) {
        format!("Sleep after {}min (0-40)", sleep_secs / 60)
    } else {
        format!(
            "Sleep after {}m{}s (0-40)",
            sleep_secs / 60,
            sleep_secs % 60
        )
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
                .flex_wrap()
                .gap_3()
                .child(ui::numeric_stepper(ui::NumericStepperParams {
                    id: "set-sensitivity",
                    label: &tap_label,
                    value: sensitivity_value,
                    workspace: workspace.clone(),
                    label_width: 210.0,
                    input: Some((
                        sensitivity_display,
                        127,
                        std::rc::Rc::new(|ws: &mut Workspace, v: u8| {
                            ws.edit_tap_sensitivity(|_| if v == 0 { 0 } else { v.max(10) });
                        }) as ui::NumericApply,
                    )),
                    dec: std::rc::Rc::new(|ws: &mut Workspace| {
                        ws.edit_tap_sensitivity(|v| if v <= 10 { 0 } else { v - 1 });
                    }) as ui::StepApply,
                    inc: std::rc::Rc::new(|ws: &mut Workspace| {
                        let restore = ws.tap_last_value;
                        ws.edit_tap_sensitivity(|v| {
                            if v == 0 { restore } else { (v + 1).min(127) }
                        });
                    }) as ui::StepApply,
                }))
                .child(ui::button(
                    "set-tap".to_string(),
                    "Tap mode".to_string(),
                    tap_enabled,
                    workspace.clone(),
                    |ws| ws.toggle_tap(),
                )),
        )
        .child(
            gpui::div()
                .text_sm()
                .text_color(theme::COLOR_TEXT_MUTED)
                .child(
                    "Tap mode: keys assigned in the tap layer fire on a quick tap; holding past the threshold fires the normal key instead.",
                ),
        )
        .child(
            gpui::div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_3()
                .child(ui::numeric_stepper(ui::NumericStepperParams {
                    id: "set-sleep",
                    label: &sleep_label,
                    value: sleep_value,
                    workspace: workspace.clone(),
                    label_width: 210.0,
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
                .flex()
                .items_center()
                .gap_3()
                .child(
                    gpui::div()
                        .text_sm()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child("OS mode:"),
                )
                .child(ui::icon(
                    if is_mac {
                        ui::ICON_APPLE
                    } else {
                        ui::ICON_WINDOWS11
                    },
                    15.0,
                    theme::COLOR_TEXT_MUTED,
                ))
                .child(
                    gpui::div()
                        .w(px(210.))
                        .text_sm()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child(if is_mac { "Mac" } else { "Windows" }),
                )
                .child(ui::button_icon(
                    "set-osmode".to_string(),
                    "Mac mode",
                    Some(ui::ICON_APPLE),
                    is_mac,
                    workspace.clone(),
                    |ws| {
                        ws.edit_led_byte(LED_OS_MODE_OFFSET, |v| if v == 0 { 1 } else { 0 });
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
