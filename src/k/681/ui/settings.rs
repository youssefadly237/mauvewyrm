//! Device status, hardware settings, and profile capture/flash panel.

use crate::k::k681::protocol::{LED_SENSITIVITY_OFFSET, LED_SLEEP_OFFSET, LED_TOGGLE_OFFSET};
use crate::k::k681::transport;
use crate::theme;
use crate::ui;
use crate::workspace::Workspace;
use gpui::prelude::*;
use gpui::{Entity, IntoElement, SharedString, Styled};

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
                                                ws.set_led_block(led.clone());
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
                                            transport::write_all_matrix(&matrix);
                                        let led_res = transport::write_led(&led);
                                        let rgb_res = if rgb.is_empty() {
                                            Ok(())
                                        } else {
                                            transport::write_rgb(&rgb)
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

pub(crate) struct SettingsPanelState {
    pub(crate) block: Option<Vec<u8>>,
    pub(crate) device_name: Option<String>,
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
