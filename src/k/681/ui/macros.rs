//! Macro definitions panel: create, edit, and save macros to the
//! device. Assigning macros to keys lives in the Mapping tab.

use crate::k;
use crate::k::k681::keymap::{key_groups, vk_name};
use crate::k::k681::macros::{MacroDef, MacroEvent, encode_blob};
use crate::k::k681::protocol::{MACRO_ASSIGNMENT_LIMIT, MACRO_MAX_LEN, vk_to_hid_usage};
use crate::theme;
use crate::ui;
use crate::workspace::Workspace;
use gpui::prelude::*;
use gpui::{Entity, IntoElement, SharedString, Styled, px};

pub(crate) struct MacrosPanelState {
    pub(crate) macros: Option<Vec<MacroDef>>,
    pub(crate) device_blob: Option<Vec<u8>>,
    pub(crate) selected: Option<usize>,
    pub(crate) renaming: Option<usize>,
    pub(crate) rename_seq: u64,
}

fn modifier_bit_for_vk(vk: u8) -> Option<u8> {
    Some(match vk {
        0xA2 => 0x01,
        0xA0 => 0x02,
        0xA4 => 0x04,
        0x5B => 0x08,
        0xA3 => 0x10,
        0xA1 => 0x20,
        0xA5 => 0x40,
        0x5C => 0x80,
        _ => return None,
    })
}

fn key_events_for(vk: u8) -> Vec<MacroEvent> {
    let usage = vk_to_hid_usage(vk).unwrap_or(0);
    let kind = if modifier_bit_for_vk(vk).is_some() {
        1
    } else {
        0
    };
    vec![
        MacroEvent {
            kind,
            up: false,
            delay_ms: 100,
            usage,
        },
        MacroEvent {
            kind,
            up: true,
            delay_ms: 0,
            usage,
        },
    ]
}

fn event_keycaps(event: &MacroEvent) -> Vec<(String, Option<char>)> {
    match event.kind {
        0 | 1 => vec![(
            k::k681::keymap::hid_to_vk(event.usage)
                .map(vk_name)
                .unwrap_or_else(|| format!("HID 0x{:02X}", event.usage)),
            None,
        )],
        2 => {
            // Mask bit -> mouse action code (shared icon mapping in mapping.rs).
            // Bits 0x20/0x40/0x80 have no known button meaning (builder only
            // emits 0x01-0x10); show them as raw masks.
            const MASK_NAMES: [(&str, u8, u32); 5] = [
                ("Left", 0x01, 0x11),
                ("Right", 0x02, 0x13),
                ("Middle", 0x04, 0x12),
                ("Back", 0x08, 0x14),
                ("Forward", 0x10, 0x15),
            ];
            let mut caps: Vec<(String, Option<char>)> = MASK_NAMES
                .iter()
                .filter(|(_, bit, _)| event.usage & bit != 0)
                .map(|(name, _, code)| (name.to_string(), super::mapping::mouse_icon(*code)))
                .collect();
            for bit in [0x20u8, 0x40, 0x80] {
                if event.usage & bit != 0 {
                    caps.push((format!("Mask {bit:02X}"), None));
                }
            }
            caps
        }
        3 => vec![(
            "X".to_string(),
            Some(if (event.usage as i8) < 0 {
                ui::ICON_ARROW_LEFT
            } else {
                ui::ICON_ARROW_RIGHT
            }),
        )],
        4 => vec![(
            "Y".to_string(),
            Some(if (event.usage as i8) < 0 {
                ui::ICON_ARROW_UP
            } else {
                ui::ICON_ARROW_DOWN
            }),
        )],
        5 => vec![("Wheel".to_string(), Some(ui::ICON_ARROWS_UP_DOWN))],
        6 => vec![("Pan".to_string(), Some(ui::ICON_ARROWS_LEFT_RIGHT))],
        _ => vec![(format!("Kind {}", event.kind), None)],
    }
}

/// Read the macro blob from the device and store it in the workspace.
pub(crate) fn spawn_read_macros(
    workspace: Entity<Workspace>,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    workspace.update(cx, |ws, cx| {
        ws.status = "Reading macros...".to_string();
        cx.notify();
    });
    let workspace_bg = workspace.clone();
    window
        .spawn(cx, async move |cx| {
            let msg = match k::k681::transport::read_macro_blob() {
                Ok(blob) => match k::k681::macros::decode_blob(&blob) {
                    Ok(defs) => {
                        let count = defs.len();
                        workspace_bg.update(cx, |ws, cx| {
                            ws.macro_device_blob = Some(blob);
                            ws.macro_selected = if count > 0 { Some(0) } else { None };
                            ws.macro_renaming = None;
                            ws.macros = Some(defs);
                            ws.status = format!("Read {count} macros");
                            cx.notify();
                        });
                        return;
                    }
                    Err(e) => format!("Error: {e}"),
                },
                Err(e) => format!("Error: {e}"),
            };
            workspace_bg.update(cx, |ws, cx| {
                ws.status = msg;
                cx.notify();
            });
        })
        .detach();
}

pub(crate) fn macros_panel(
    workspace: Entity<Workspace>,
    state: MacrosPanelState,
) -> impl IntoElement {
    let loaded = state.macros.is_some();
    let dimmed = if loaded { 1.0 } else { 0.45 };
    let macros: &Vec<MacroDef> = state.macros.as_ref().unwrap_or(&EMPTY);
    let selected = state.selected.filter(|i| *i < macros.len());
    let dirty = match (&state.macros, &state.device_blob) {
        (Some(m), Some(d)) => encode_blob(m) != *d,
        _ => false,
    };
    let button = |id: &str, label: &str, active: bool| {
        gpui::div()
            .id(SharedString::from(id.to_string()))
            .px_3()
            .py_1()
            .rounded_sm()
            .cursor_pointer()
            .bg(theme::button_bg(active))
            .border_1()
            .border_color(theme::COLOR_BORDER_RAISED)
            .text_color(theme::button_text(active))
            .child(label.to_string())
    };

    let read_button = button("macro-read", "Read device macros", false).on_click({
        let workspace = workspace.clone();
        move |_event, window, cx| {
            spawn_read_macros(workspace.clone(), window, cx);
        }
    });

    let save_button = button("macro-save", "Save to device", dirty).on_click({
        let workspace = workspace.clone();
        move |_event, window, cx| {
            let macros = workspace.read(cx).macros.clone();
            let Some(macros) = macros else {
                workspace.update(cx, |ws, cx| {
                    ws.status = "No macros loaded".to_string();
                    cx.notify();
                });
                return;
            };
            if macros.len() > MACRO_ASSIGNMENT_LIMIT {
                workspace.update(cx, |ws, cx| {
                    ws.status = format!(
                        "Too many macros ({} > {MACRO_ASSIGNMENT_LIMIT})",
                        macros.len()
                    );
                    cx.notify();
                });
                return;
            }
            let encoded = encode_blob(&macros);
            if encoded.len() > MACRO_MAX_LEN {
                workspace.update(cx, |ws, cx| {
                    ws.status = format!(
                        "Macro blob too large ({} > {MACRO_MAX_LEN} bytes)",
                        encoded.len()
                    );
                    cx.notify();
                });
                return;
            }
            workspace.update(cx, |ws, cx| {
                ws.status = "Saving macros...".to_string();
                cx.notify();
            });
            let workspace_bg = workspace.clone();
            window
                .spawn(cx, async move |cx| {
                    let msg = match k::k681::transport::write_macro_blob(&encoded) {
                        Ok(()) => {
                            workspace_bg.update(cx, |ws, cx| {
                                ws.macro_device_blob = Some(encoded.clone());
                                ws.status = "Macros saved".to_string();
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

    let new_button = ui::button_icon(
        "macro-new".to_string(),
        "New macro",
        Some(ui::ICON_ADD),
        false,
        workspace.clone(),
        |ws| {
            let Some(macros) = &mut ws.macros else { return };
            macros.push(MacroDef {
                name: "New Macro".to_string(),
                events: Vec::new(),
            });
            ws.macro_selected = Some(macros.len() - 1);
            ws.macro_renaming = None;
        },
    );

    let delete_button = ui::button_icon(
        "macro-delete".to_string(),
        "Delete",
        Some(ui::ICON_TRASH),
        false,
        workspace.clone(),
        |ws| {
            let Some(idx) = ws.macro_selected else { return };
            let removed = match &mut ws.macros {
                Some(macros) if idx < macros.len() => {
                    macros.remove(idx);
                    true
                }
                _ => false,
            };
            if removed {
                ws.macro_renaming = None;
                ws.remap_after_macro_delete(idx);
                ws.status = "Deleted macro; assignments remapped".to_string();
            }
            ws.macro_selected = match &ws.macros {
                Some(macros) if !macros.is_empty() => Some(idx.min(macros.len() - 1)),
                _ => None,
            };
        },
    );

    // Macro list column.
    let mut list_rows = gpui::div().flex().flex_col().gap_1();
    if macros.is_empty() {
        list_rows = list_rows.child(
            gpui::div()
                .text_sm()
                .text_color(theme::COLOR_TEXT_MUTED)
                .child(if loaded {
                    "No macros stored on the device."
                } else {
                    "No macros read yet."
                }),
        );
    }
    for (idx, def) in macros.iter().enumerate() {
        let active = selected == Some(idx);
        let editing_this = state.renaming == Some(idx);
        let workspace_b = workspace.clone();
        let mut row = gpui::div()
            .id(SharedString::from(format!("macro-item-{idx}")))
            .px_2()
            .py_1()
            .rounded_sm()
            .cursor_pointer()
            .bg(theme::button_bg(active))
            .text_color(theme::button_text(active))
            .flex()
            .items_center()
            .gap_2();
        if editing_this {
            row = row.child(ui::InlineRename::new(
                format!("macro-rename-{idx}-{}", state.rename_seq),
                def.name.clone(),
                "Macro name",
                workspace.clone(),
                std::rc::Rc::new(move |ws: &mut Workspace, value: String| {
                    if !value.trim().is_empty()
                        && let Some(macros) = &mut ws.macros
                        && let Some(def) = macros.get_mut(idx)
                    {
                        def.name = value;
                    }
                    ws.macro_renaming = None;
                }) as ui::TextApply,
                |ws: &mut Workspace| ws.macro_renaming = None,
            ));
        } else {
            row = row
                .child(
                    gpui::div()
                        .flex_1()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .child(def.name.clone()),
                )
                .child(
                    gpui::div()
                        .text_xs()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child(format!("{} steps", def.events.len())),
                );
        }
        if !editing_this {
            row = row.tooltip(move |_window, cx| {
                cx.new(|_| ui::HintTooltip::text("Double-click to rename"))
                    .into()
            });
        }
        list_rows = list_rows.child(row.on_click(move |event: &gpui::ClickEvent, _window, cx| {
            workspace_b.update(cx, |ws, cx| {
                match ui::row_click(editing_this, event.click_count()) {
                    ui::RowClick::Ignore => {}
                    ui::RowClick::BeginRename => {
                        ws.macro_selected = Some(idx);
                        ws.macro_renaming = Some(idx);
                        ws.macro_rename_seq += 1;
                    }
                    ui::RowClick::Select => {
                        ws.macro_selected = Some(idx);
                        ws.macro_renaming = None;
                    }
                }
                cx.notify();
            });
        }));
    }
    let list_card = ui::group_icon(ui::ICON_LIST, "Macros", list_rows);

    // Editor column for the selected macro.
    let mut editor = gpui::div().flex().flex_col().gap_3().flex_1().min_w(px(0.));
    if let Some(idx) = selected {
        let def = &macros[idx];
        let mut steps = gpui::div().flex().flex_col().gap_1();
        steps = steps.child(
            gpui::div()
                .flex()
                .items_center()
                .gap_2()
                .pb_1()
                .child(
                    gpui::div()
                        .w(px(24.))
                        .flex_none()
                        .text_xs()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child("#"),
                )
                .child(
                    gpui::div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_xs()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child("Step"),
                )
                .child(
                    gpui::div()
                        .w(px(28.))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .text_xs()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child("Dir"),
                )
                .child(
                    gpui::div()
                        .w(px(84.))
                        .flex_none()
                        .text_xs()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child("Value"),
                )
                .child(
                    gpui::div()
                        .w(px(140.))
                        .flex_none()
                        .text_xs()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child("Delay"),
                )
                .child(gpui::div().w(px(40.)).flex_none()),
        );
        if def.events.is_empty() {
            steps = steps.child(
                gpui::div()
                    .text_sm()
                    .text_color(theme::COLOR_TEXT_MUTED)
                    .child("No steps yet. Add a key press below."),
            );
        }
        for (eidx, event) in def.events.iter().enumerate() {
            let delay = event.delay_ms;
            let workspace_del = workspace.clone();
            let mut cap_row = gpui::div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_1()
                .flex_1()
                .min_w(px(0.));
            for (ci, (cap_label, cap_icon)) in event_keycaps(event).iter().enumerate() {
                if ci > 0 {
                    cap_row = cap_row.child(
                        gpui::div()
                            .text_xs()
                            .text_color(theme::COLOR_TEXT_MUTED)
                            .child("+"),
                    );
                }
                cap_row = cap_row.child(ui::keycap(cap_label, *cap_icon));
            }
            let value_cell = if event.kind >= 3 {
                let delta = event.usage as i8;
                let ws_up = workspace.clone();
                let ws_dn = workspace.clone();
                gpui::div()
                    .w(px(84.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        gpui::div()
                            .w(px(48.))
                            .h(px(theme::NUMERIC_ROW_HEIGHT))
                            .rounded_sm()
                            .bg(theme::COLOR_BG_INSET)
                            .border_1()
                            .border_color(theme::COLOR_BORDER)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .child(format!("{delta:+}")),
                    )
                    .child(
                        gpui::div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(ui::step_button(
                                format!("macro-delta-up-{idx}-{eidx}"),
                                "\u{25b2}",
                                move |_window, cx| {
                                    ws_up.update(cx, |ws, cx| {
                                        if let Some(macros) = &mut ws.macros
                                            && let Some(def) = macros.get_mut(idx)
                                            && let Some(ev) = def.events.get_mut(eidx)
                                        {
                                            ev.usage = (ev.usage as i8).saturating_add(1) as u8;
                                        }
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(ui::step_button(
                                format!("macro-delta-dn-{idx}-{eidx}"),
                                "\u{25bc}",
                                move |_window, cx| {
                                    ws_dn.update(cx, |ws, cx| {
                                        if let Some(macros) = &mut ws.macros
                                            && let Some(def) = macros.get_mut(idx)
                                            && let Some(ev) = def.events.get_mut(eidx)
                                        {
                                            ev.usage = (ev.usage as i8).saturating_sub(1) as u8;
                                        }
                                        cx.notify();
                                    });
                                },
                            )),
                    )
            } else {
                gpui::div().w(px(84.)).flex_none()
            };
            steps = steps.child(
                gpui::div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        gpui::div()
                            .w(px(24.))
                            .flex_none()
                            .text_xs()
                            .text_color(theme::COLOR_TEXT_MUTED)
                            .child(format!("{}.", eidx + 1)),
                    )
                    .child(cap_row)
                    .child(
                        gpui::div()
                            .w(px(28.))
                            .flex_none()
                            .flex()
                            .justify_center()
                            .text_xs()
                            .text_color(theme::COLOR_TEXT_MUTED)
                            .child(if event.kind < 3 {
                                if event.up { "\u{2191}" } else { "\u{2193}" }
                            } else {
                                ""
                            }),
                    )
                    .child(value_cell)
                    .child(
                        gpui::div()
                            .w(px(140.))
                            .flex_none()
                            .child(ui::numeric_stepper(ui::NumericStepperParams {
                                id: &format!("macro-delay-{idx}-{eidx}"),
                                label: "",
                                value: format!("{delay} ms"),
                                workspace: workspace.clone(),
                                label_width: 0.0,
                                input: None,
                                dec: std::rc::Rc::new(move |ws: &mut Workspace| {
                                    if let Some(macros) = &mut ws.macros
                                        && let Some(def) = macros.get_mut(idx)
                                        && let Some(ev) = def.events.get_mut(eidx)
                                    {
                                        ev.delay_ms = ev.delay_ms.saturating_sub(10);
                                    }
                                }) as ui::StepApply,
                                inc: std::rc::Rc::new(move |ws: &mut Workspace| {
                                    if let Some(macros) = &mut ws.macros
                                        && let Some(def) = macros.get_mut(idx)
                                        && let Some(ev) = def.events.get_mut(eidx)
                                    {
                                        ev.delay_ms = (ev.delay_ms + 10).min(0xF_FFFF);
                                    }
                                }) as ui::StepApply,
                            })),
                    )
                    .child(ui::button_icon(
                        format!("macro-step-del-{idx}-{eidx}"),
                        "",
                        Some(ui::ICON_TRASH),
                        false,
                        workspace_del,
                        move |ws| {
                            if let Some(macros) = &mut ws.macros
                                && let Some(def) = macros.get_mut(idx)
                                && eidx < def.events.len()
                            {
                                def.events.remove(eidx);
                            }
                        },
                    )),
            );
        }
        editor = editor.child(ui::group_icon(ui::ICON_LIST, "Steps", steps));

        // Add-key picker (grouped like Mapping).
        let mut add_keys = gpui::div().flex().flex_col().gap_2();
        for (group_name, choices) in key_groups().iter() {
            let mut row = gpui::div().flex().flex_wrap().gap_1();
            for (name, vk) in choices {
                let events = key_events_for(*vk);
                let workspace_b = workspace.clone();
                row = row.child(ui::button_icon(
                    format!("macro-addkey-{vk}"),
                    name,
                    None,
                    false,
                    workspace_b,
                    move |ws| {
                        if let Some(macros) = &mut ws.macros
                            && let Some(def) = macros.get_mut(idx)
                        {
                            def.events.extend(events.iter().copied());
                        }
                    },
                ));
            }
            add_keys = add_keys.child(ui::section_label(group_name)).child(row);
        }
        editor = editor.child(ui::group_icon(ui::ICON_KEYBOARD, "Add key step", add_keys));

        let mut mouse_buttons = gpui::div().flex().flex_wrap().gap_1();
        for (label, mask, glyph) in [
            ("Left button", 0x01u8, ui::ICON_CLICK),
            ("Right button", 0x02, ui::ICON_CLICK),
            ("Middle button", 0x04, ui::ICON_CLICK),
            ("Back button", 0x08, ui::ICON_ARROW_LEFT),
            ("Forward button", 0x10, ui::ICON_ARROW_RIGHT),
        ] {
            let workspace_b = workspace.clone();
            mouse_buttons = mouse_buttons.child(ui::button_icon(
                format!("macro-mousebtn-{mask}"),
                label,
                Some(glyph),
                false,
                workspace_b,
                move |ws| {
                    if let Some(macros) = &mut ws.macros
                        && let Some(def) = macros.get_mut(idx)
                    {
                        def.events.push(MacroEvent {
                            kind: 2,
                            up: false,
                            delay_ms: 100,
                            usage: mask,
                        });
                        def.events.push(MacroEvent {
                            kind: 2,
                            up: true,
                            delay_ms: 0,
                            usage: mask,
                        });
                    }
                },
            ));
        }
        editor = editor.child(ui::group_icon(
            ui::ICON_MOUSE,
            "Mouse buttons",
            mouse_buttons,
        ));

        // Mouse-move steps: kind 3 = X delta, kind 4 = Y delta (signed byte).
        let mut move_rows = gpui::div().flex().flex_col().gap_1();
        for (axis, kind, neg_icon, pos_icon) in [
            ("X", 3u8, ui::ICON_ARROW_LEFT, ui::ICON_ARROW_RIGHT),
            ("Y", 4u8, ui::ICON_ARROW_UP, ui::ICON_ARROW_DOWN),
        ] {
            let mut row = gpui::div().flex().flex_wrap().items_center().gap_1().child(
                gpui::div()
                    .w(px(28.))
                    .flex_none()
                    .child(ui::section_label(axis)),
            );
            for (label, delta) in [("-10", -10i8), ("-1", -1), ("+1", 1), ("+10", 10)] {
                let workspace_b = workspace.clone();
                row = row.child(ui::button_icon(
                    format!("macro-move-{axis}{label}"),
                    label,
                    Some(if delta < 0 { neg_icon } else { pos_icon }),
                    false,
                    workspace_b,
                    move |ws| {
                        if let Some(macros) = &mut ws.macros
                            && let Some(def) = macros.get_mut(idx)
                        {
                            def.events.push(MacroEvent {
                                kind,
                                up: false,
                                delay_ms: 100,
                                usage: delta as u8,
                            });
                        }
                    },
                ));
            }
            move_rows = move_rows.child(row);
        }
        editor = editor.child(ui::group_icon(ui::ICON_MOUSE, "Mouse move", move_rows));

        // Scroll steps: kind 5 = wheel (vertical), kind 6 = pan (horizontal).
        let mut scroll_rows = gpui::div().flex().flex_col().gap_1();
        for (axis, kind, axis_icon) in [
            ("Wheel", 5u8, ui::ICON_ARROWS_UP_DOWN),
            ("Pan", 6u8, ui::ICON_ARROWS_LEFT_RIGHT),
        ] {
            let mut row = gpui::div().flex().flex_wrap().items_center().gap_1().child(
                gpui::div()
                    .w(px(40.))
                    .flex_none()
                    .child(ui::section_label(axis)),
            );
            for (label, delta) in [("-10", -10i8), ("-1", -1), ("+1", 1), ("+10", 10)] {
                let workspace_b = workspace.clone();
                row = row.child(ui::button_icon(
                    format!("macro-{axis}{label}"),
                    label,
                    Some(axis_icon),
                    false,
                    workspace_b,
                    move |ws| {
                        if let Some(macros) = &mut ws.macros
                            && let Some(def) = macros.get_mut(idx)
                        {
                            def.events.push(MacroEvent {
                                kind,
                                up: false,
                                delay_ms: 100,
                                usage: delta as u8,
                            });
                        }
                    },
                ));
            }
            scroll_rows = scroll_rows.child(row);
        }
        editor = editor.child(ui::group_icon(ui::ICON_MOUSE, "Scroll", scroll_rows));
    } else {
        editor = editor.child(
            gpui::div()
                .text_sm()
                .text_color(theme::COLOR_TEXT_MUTED)
                .child("Select a macro, or create a new one."),
        );
    }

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
                .child(gpui::div().text_xl().child("Macros"))
                .child(
                    gpui::div()
                        .text_sm()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child(
                            "Create and save macros on the device. Assign them to keys in the Mapping tab.",
                        ),
                ),
        )
        .child(
            gpui::div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(read_button)
                .child(new_button)
                .child(gpui::div().flex_1())
                .child(delete_button)
                .child(save_button),
        )
        .child(
            gpui::div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_3()
                .opacity(dimmed)
                .child(
                    gpui::div()
                        .w(px(220.))
                        .flex_none()
                        .child(list_card),
                )
                .child(editor),
        )
}

static EMPTY: Vec<MacroDef> = Vec::new();
