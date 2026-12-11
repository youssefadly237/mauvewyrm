//! Stored LED effect selection and parameters panel.

use crate::k::k681::protocol::{
    LED_BRIGHTNESS_MAX, LED_COLOR_MAX, LED_CUSTOM_FLAG_OFFSET, LED_EFFECT_ID_OFFSET,
    LED_EFFECT_SELF_DEFINE, LED_EFFECTS, LED_SPEED_MAX, LedParams, RGB_RECORD_LEN, led_effect_id,
    led_effect_info, led_params, set_led_params,
};
use crate::k::k681::transport;
use crate::theme;
use crate::ui;
use crate::workspace::{LED_WRITE_DEBOUNCE, Workspace};
use gpui::prelude::*;
use gpui::{Entity, IntoElement, SharedString, Styled, Window, px};

pub(crate) struct EffectsPanelState {
    pub(crate) block: Option<Vec<u8>>,
    pub(crate) rgb_table: Option<Vec<u8>>,
}

fn write_rgb_table(table: &[u8], led_block: Option<&[u8]>) -> transport::Result<()> {
    transport::write_rgb(table)?;
    if let Some(block) = led_block {
        transport::write_led(block)?;
    }
    Ok(())
}

pub(crate) fn effects_panel(
    workspace: Entity<Workspace>,
    state: EffectsPanelState,
) -> impl IntoElement {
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
                    let result = (|block: &Vec<u8>| -> transport::Result<Option<Vec<u8>>> {
                        transport::write_led(block)?;
                        if custom && write_colors {
                            let mut cx2 = cx.clone();
                            let existing =
                                workspace_bg.update(&mut cx2, |ws, _cx| ws.rgb_body.clone());
                            let body = match existing {
                                Some(body) => body,
                                None => transport::read_color_groups()?,
                            };
                            transport::write_color_groups(&body)?;
                            return Ok(Some(body));
                        }
                        Ok(None)
                    })(&block);
                    let msg = match result {
                        Ok(custom_body) => {
                            workspace_bg.update(cx, |ws, cx| {
                                ws.set_led_block(block);
                                if let Some(body) = custom_body {
                                    ws.rgb_device_body = Some(body.clone());
                                    ws.rgb_body = Some(body);
                                    ws.rgb_dirty = [false; 126];
                                }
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
                            None => match transport::read_led() {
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
            ui::step_button(button_id, glyph, move |window, cx| {
                let generation = workspace.update(cx, |ws, _cx| {
                    ws.led_write_gen += 1;
                    ws.led_write_gen
                });
                workspace.update(cx, |ws, _cx| {
                    ws.edit_led_params(|p| {
                        let get = |p: &LedParams| match field {
                            0 => p.brightness,
                            1 => p.speed,
                            _ => p.color,
                        };
                        let max: i16 = match field {
                            0 => LED_BRIGHTNESS_MAX as i16,
                            1 => LED_SPEED_MAX as i16,
                            _ => LED_COLOR_MAX as i16,
                        };
                        let v = (get(p) as i16 + delta).clamp(0, max) as u8;
                        match field {
                            0 => p.brightness = v,
                            1 => p.speed = v,
                            _ => p.color = v,
                        }
                    });
                });
                // Debounce: one LED write per adjustment burst
                // instead of one per click (each write briefly
                // restarts the effect on the device).
                let workspace_bg = workspace.clone();
                window
                    .spawn(cx, async move |cx| {
                        cx.background_executor().timer(LED_WRITE_DEBOUNCE).await;
                        let mut cx2 = cx.clone();
                        let current = workspace_bg.update(&mut cx2, |ws, _cx| {
                            (ws.led_write_gen == generation)
                                .then(|| ws.led_block.clone())
                                .flatten()
                        });
                        if let Some(block) = current
                            && let Err(e) = transport::write_led(&block)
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
                        let msg = match transport::read_led() {
                            Ok(block) => {
                                let rgb_table = transport::read_rgb().ok();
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
            }
        });

    // Color controls: preset buttons and R/G/B steppers edit triplet 0
    // of the current effect's record in the RGB table (like the RGB
    // tab's per-key editor), rather than a raw index stepper.
    let fx_triplet: [u8; 3] = current_id
        .and_then(|id| LED_EFFECTS.iter().position(|e| e.id == id))
        .and_then(|pos| {
            state.rgb_table.as_ref().map(|table| {
                let offset = RGB_RECORD_LEN * (pos + 1);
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

    for (name, color) in theme::COLOR_PRESETS {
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
                            .map(|pos| RGB_RECORD_LEN * (pos + 1))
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
                                let result = write_rgb_table(&table, Some(&block));
                                let msg = match result {
                                    Ok(()) => {
                                        workspace_bg.update(cx, |ws, cx| {
                                            ws.fx_rgb_table = Some(table);
                                            ws.set_led_block(block);
                                            ws.led_write_gen += 1;
                                            ws.status = "Effect color applied".to_string();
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
            ui::step_button(button_id, glyph, move |window, cx| {
                let generation = workspace.update(cx, |ws, _cx| {
                    ws.led_write_gen += 1;
                    let offset = ws.effect_rgb_record_offset();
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
                        cx.background_executor().timer(LED_WRITE_DEBOUNCE).await;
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
                            let result = write_rgb_table(&table, led_write.as_deref());
                            let msg = match result {
                                Ok(()) => {
                                    workspace_bg.update(cx, |ws, cx| {
                                        ws.fx_rgb_table = Some(table);
                                        if let Some(block) = led_write {
                                            ws.set_led_block(block);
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
                        let Some(offset) = ws.effect_rgb_record_offset() else {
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
                        let result = write_rgb_table(&table_clone, led_write.as_deref());
                        match result {
                            Ok(()) => {
                                if let Some(block) = led_write {
                                    ws.set_led_block(block);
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
