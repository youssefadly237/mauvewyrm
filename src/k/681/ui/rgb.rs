//! Per-key RGB color editor panel.

use crate::k::k681::layout::KEYS;
use crate::k::k681::planar::{planar_to_interleaved, set_slot_color};
use crate::k::k681::protocol::SELF_DEFINE_LED;
use crate::k::k681::transport;
use crate::k::k681::ui::preview::{GridClick, GridOptions, keyboard_grid};
use crate::theme;
use crate::ui;
use crate::workspace::Workspace;
use gpui::prelude::*;
use gpui::{Entity, IntoElement, SharedString, Styled};

pub(crate) struct RgbPanelState {
    pub(crate) body: Option<Vec<u8>>,
    pub(crate) selected: Option<u8>,
    pub(crate) edit: [u8; 3],
    pub(crate) dirty: [bool; 126],
}

/// Preset click behavior: clicking the already-active color turns the
/// key off (black); otherwise the key takes the preset color.
fn toggled_preset_color(current: [u8; 3], preset: [u8; 3]) -> [u8; 3] {
    if current == preset { [0, 0, 0] } else { preset }
}

pub(crate) fn rgb_panel(
    workspace: Entity<Workspace>,
    scale: f32,
    state: RgbPanelState,
) -> impl IntoElement {
    let colors = state
        .body
        .as_deref()
        .map(planar_to_interleaved)
        .unwrap_or_default();
    let selected_label = state
        .selected
        .and_then(|s| {
            KEYS.iter()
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
                    let msg = match transport::read_color_groups() {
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
                    let result = (|body_opt: &Option<Vec<u8>>| -> transport::Result<(
                            Vec<u8>,
                            Option<Vec<u8>>,
                        )> {
                            let mut stored = backup.clone();
                            if !was_active {
                                let previous = transport::read_led()?;
                                transport::write_led(&SELF_DEFINE_LED)?;
                                stored = Some(previous);
                            }
                            let mut body = match body_opt {
                                Some(body) => body.clone(),
                                None => transport::read_color_groups()?,
                            };
                            if let Some(slot) = selected {
                                set_slot_color(&mut body, slot as usize, edit);
                            }
                            transport::write_color_groups(&body)?;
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
                                ws.fx_rgb_pending = false;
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

    let mut preset_row = gpui::div().flex().flex_wrap().gap_2();
    for (name, color) in theme::COLOR_PRESETS {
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
        .child(
            gpui::div()
                .flex()
                .justify_center()
                .w_full()
                .child(keyboard_grid(
                    scale,
                    colors,
                    GridOptions {
                        selected: state.selected,
                        dirty: Some(&state.dirty),
                        click: Some(GridClick::Rgb),
                        ..Default::default()
                    },
                    Some(workspace.clone()),
                )),
        )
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
        .w_full()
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

#[cfg(test)]
mod tests {
    use super::toggled_preset_color;

    #[test]
    fn preset_click_toggles_off_when_active() {
        assert_eq!(
            toggled_preset_color([255, 255, 0], [255, 255, 0]),
            [0, 0, 0]
        );
        assert_eq!(
            toggled_preset_color([255, 0, 0], [255, 255, 0]),
            [255, 255, 0]
        );
    }
}
