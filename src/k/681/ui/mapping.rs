//! Per-layer key mapping panel: grid selection plus entry editors
//! for keys, combinations, mouse, media, and system commands.
//! Clicking the active item again clears the entry, everywhere.

use crate::k;
use crate::k::k681::keymap::{
    Action, COMMAND_ACTIONS, EMPTY_ENTRY, KeyAction, KeyEntry, LAYER_NAMES, MEDIA_ACTIONS,
    MODIFIERS, MOUSE_ACTIONS, decode_entry, entry_label, fn_entry, key_entry, key_groups,
    macro_entry, modifier_entry,
};
use crate::k::k681::layout::key_for_slot;
use crate::k::k681::ui::preview::{GridClick, GridOptions, LAYER_DOT_COLORS, keyboard_grid};
use crate::theme;
use crate::ui;
use crate::workspace::Workspace;
use gpui::prelude::*;
use gpui::{Entity, IntoElement, SharedString, Styled, px};

/// Entry label with macro names resolved when the list is loaded.
fn display_label(
    entry: &crate::k::k681::keymap::KeyEntry,
    macro_names: Option<&[String]>,
) -> String {
    if let KeyAction::Macro { kind, count, id } = decode_entry(entry)
        && let Some(name) = macro_names.and_then(|m| m.get(id as usize))
    {
        return match kind {
            1 => format!("{name} ×{count}"),
            2 => format!("{name} (until any key)"),
            4 => format!("{name} (until released)"),
            _ => format!("{name} (kind {kind})"),
        };
    }
    entry_label(entry)
}

pub(crate) struct MappingPanelState {
    pub(crate) matrix: Option<Vec<u8>>,
    pub(crate) device: Option<Vec<u8>>,
    pub(crate) layer: u8,
    pub(crate) selected: Option<u8>,
    pub(crate) macro_names: Option<Vec<String>>,
}

/// Scroll/tilt/move entries: byte3 = 0 bursts byte2+1 steps per
/// activation; byte3 != 0 gates to one step. Only byte2=0xFF burst
/// entries repeat while held; all other forms fire once per press.
/// Steps=1 writes the stock gated form; Steps>1 the burst form.
/// (Buttons arms 1-5 share the dispatch but are excluded here:
/// their byte2=1 burst emits 1 click, not 2, so the steps formula
/// would mislabel counts.)
fn is_scroll_entry(e: &KeyEntry) -> bool {
    e[0] == 0x01 && (e[1] == 0x08 || e[1] == 0x09)
}

fn is_tilt_entry(e: &KeyEntry) -> bool {
    e[0] == 0x01 && (e[1] == 0x06 || e[1] == 0x07)
}

fn is_move_entry(e: &KeyEntry) -> bool {
    e[0] == 0x01 && (0x0a..=0x0d).contains(&e[1])
}

fn is_repeating_entry(e: &KeyEntry) -> bool {
    is_scroll_entry(e) || is_tilt_entry(e) || is_move_entry(e)
}

fn same_repeating(a: &KeyEntry, b: &KeyEntry) -> bool {
    is_repeating_entry(a) && is_repeating_entry(b) && a[1] == b[1]
}

/// Hold-to-repeat form: byte2=0xFF burst entries repeat whole bursts
/// back-to-back while held. All other repeating forms (gated,
/// finite burst, byte3=0xFF) fire once per press.
fn is_hold_repeat(e: &KeyEntry) -> bool {
    is_repeating_entry(e) && e[2] == 0xFF && e[3] == 0x00
}

fn entry_steps(e: &KeyEntry) -> u16 {
    if e[3] != 0 { 1 } else { e[2] as u16 + 1 }
}

fn with_steps(mut e: KeyEntry, steps: u16) -> KeyEntry {
    if steps <= 1 {
        if is_tilt_entry(&e) || is_move_entry(&e) {
            e[2] = 0xFF;
            e[3] = 0x32;
        } else {
            e[2] = 0;
            e[3] = 0;
        }
    } else {
        e[2] = (steps - 1) as u8;
        e[3] = 0;
    }
    e
}

/// Key choices grouped for findability: letters, numbers, function
/// row, navigation cluster, symbols, numpad.
fn toggle_entry(ws: &mut Workspace, layer: u8, slot: u8, entry: KeyEntry) {
    let cur = ws.matrix_entry(layer, slot);
    if cur == Some(entry) || cur.is_some_and(|c| same_repeating(&c, &entry)) {
        ws.set_matrix_entry(layer, slot, EMPTY_ENTRY);
    } else {
        ws.set_matrix_entry(layer, slot, entry);
    }
}

pub(crate) fn mouse_icon(code: u32) -> Option<char> {
    Some(match code {
        0x11..=0x13 => ui::ICON_CLICK,
        0x14 => ui::ICON_ARROW_LEFT,
        0x15 => ui::ICON_ARROW_RIGHT,
        0x16 | 0x17 => ui::ICON_CLICK,
        0x19 | 0x1a => ui::ICON_ARROWS_UP_DOWN,
        0x1b | 0x1c => ui::ICON_ARROWS_LEFT_RIGHT,
        0x1d => ui::ICON_ARROW_LEFT,
        0x1e => ui::ICON_ARROW_RIGHT,
        0x1f => ui::ICON_ARROW_UP,
        0x20 => ui::ICON_ARROW_DOWN,
        _ => return None,
    })
}

fn media_icon(code: u32) -> Option<char> {
    Some(match code {
        0x21 => ui::ICON_DISC,
        0x22 => ui::ICON_PLAY,
        0x23 => ui::ICON_STOP,
        0x24 => ui::ICON_PREV,
        0x25 => ui::ICON_NEXT,
        0x26 => ui::ICON_VOLUME_UP,
        0x27 => ui::ICON_VOLUME_DOWN,
        0x28 => ui::ICON_MUTE,
        0x29 => ui::ICON_BRIGHTNESS,
        0x2a => ui::ICON_BRIGHTNESS_LOW,
        0x30 => ui::ICON_EMAIL,
        0x31 => ui::ICON_CALCULATOR,
        0x32 => ui::ICON_DESKTOP,
        0x34 => ui::ICON_HOME,
        0x35 => ui::ICON_SEARCH,
        0x36 => ui::ICON_LIST,
        0x37 => ui::ICON_HISTORY,
        0x38 => ui::ICON_BOOKMARK,
        0x39 => ui::ICON_STAR,
        _ => return None,
    })
}

fn command_icon(code: u32, entry: &KeyEntry) -> Option<char> {
    if code == 0 {
        return Some(match entry {
            [0x00, 0x08, 0x0f, 0x00] => ui::ICON_LOCK,
            [0x07, 0x00, 0x00, 0x02] => ui::ICON_LOCK_COD,
            [0x07, 0x00, 0x00, 0x04] => ui::ICON_REFRESH,
            _ => ui::ICON_TERMINAL,
        });
    }
    Some(match code {
        0x43 => ui::ICON_UNDO,
        0x48 => ui::ICON_SAVE,
        0x51 => ui::ICON_CHROME_CLOSE,
        0x54 => ui::ICON_PLAY,
        0x55 => ui::ICON_DESKTOP,
        0x56 => ui::ICON_ZOOM_IN,
        0x57 => ui::ICON_ZOOM_OUT,
        0x5a => ui::ICON_PULSE,
        0x61 => ui::ICON_LOCK,
        0x64 => ui::ICON_ZOOM_IN,
        0x65 => ui::ICON_ZOOM_OUT,
        0x66 => ui::ICON_PULSE,
        _ => return None,
    })
}

fn factory_entry(layer: u8, slot: u8) -> KeyEntry {
    let factory = match layer {
        0 => k::k681::transport::FACTORY_LAYER0,
        1 => k::k681::transport::FACTORY_LAYER1,
        2 => k::k681::transport::FACTORY_LAYER2,
        _ => k::k681::transport::FACTORY_LAYER3,
    };
    let fo = slot as usize * 4;
    [
        factory[fo],
        factory[fo + 1],
        factory[fo + 2],
        factory[fo + 3],
    ]
}

/// Picker card; clicking the active item clears its entry.
struct PickerContext<'a> {
    current: Option<KeyEntry>,
    workspace: &'a Entity<Workspace>,
    layer: u8,
    slot: u8,
}

fn picker_row(
    id_prefix: &str,
    actions: &[Action],
    icon_for: impl Fn(&Action) -> Option<char>,
    ctx: PickerContext,
) -> impl IntoElement {
    let mut row = gpui::div().flex().flex_wrap().gap_1();
    for action in actions {
        let entry = action.entry;
        row = row.child(ui::button_icon(
            format!(
                "{id_prefix}-{}-{}",
                action.code,
                action.name.replace(' ', "-")
            ),
            action.name,
            icon_for(action),
            ctx.current
                .is_some_and(|c| c == entry || same_repeating(&c, &entry)),
            ctx.workspace.clone(),
            move |ws| toggle_entry(ws, ctx.layer, ctx.slot, entry),
        ));
    }
    row
}

fn ws_layer0_entry(state: &MappingPanelState, slot: u8) -> Option<KeyEntry> {
    let m = state.matrix.as_ref()?;
    let off = slot as usize * 4;
    m.get(off..off + 4).map(|b| [b[0], b[1], b[2], b[3]])
}

pub(crate) fn mapping_panel(
    workspace: Entity<Workspace>,
    scale: f32,
    state: MappingPanelState,
) -> impl IntoElement {
    let loaded = state.matrix.is_some();
    let dimmed = if loaded { 1.0 } else { 0.45 };
    let layer = state.layer as usize;
    let slot = state.selected;
    let current: Option<KeyEntry> = slot.zip(state.matrix.as_ref()).and_then(|(s, m)| {
        let off = layer * k::k681::protocol::MATRIX_LEN + s as usize * 4;
        m.get(off..off + 4).map(|b| [b[0], b[1], b[2], b[3]])
    });

    // Per-layer remapped flags: entry differs from the factory entry.
    let mut remapped = [[false; 4]; 96];
    if let Some(m) = &state.matrix {
        let factories: [&[u8]; 4] = [
            &k::k681::transport::FACTORY_LAYER0,
            &k::k681::transport::FACTORY_LAYER1,
            &k::k681::transport::FACTORY_LAYER2,
            &k::k681::transport::FACTORY_LAYER3,
        ];
        for (layer_idx, factory) in factories.iter().enumerate() {
            for (slot_idx, dots) in remapped.iter_mut().enumerate() {
                let off = layer_idx * k::k681::protocol::MATRIX_LEN + slot_idx * 4;
                let f = &factory[slot_idx * 4..slot_idx * 4 + 4];
                dots[layer_idx] = m.get(off..off + 4) != Some(f);
            }
        }
    }

    let mut dirty_array = [false; 126];
    if let (Some(w), Some(d)) = (&state.matrix, &state.device) {
        for (s, dirty_slot) in dirty_array.iter_mut().take(96).enumerate() {
            let off = layer * k::k681::protocol::MATRIX_LEN + s * 4;
            *dirty_slot = w.get(off..off + 4) != d.get(off..off + 4);
        }
    }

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

    let read_button = button("map-read", "Read device keys", false).on_click({
        let workspace = workspace.clone();
        move |_event, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.status = "Reading keys...".to_string();
                cx.notify();
            });
            let workspace_bg = workspace.clone();
            window
                .spawn(cx, async move |cx| {
                    let msg = match k::k681::transport::read_all_matrix() {
                        Ok(matrix) => {
                            let count = matrix.len();
                            workspace_bg.update(cx, |ws, cx| {
                                ws.matrix_device = Some(matrix.clone());
                                ws.matrix_body = Some(matrix);
                                ws.status = format!("Read {count} bytes of keys");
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

    let apply_button = button("map-apply", "Apply changes", true).on_click({
        let workspace = workspace.clone();
        move |_event, window, cx| {
            let (dirty_layers, matrix) = {
                let ws = workspace.read(cx);
                (ws.dirty_matrix_layers(), ws.matrix_body.clone())
            };
            if dirty_layers.is_empty() || matrix.is_none() {
                workspace.update(cx, |ws, cx| {
                    ws.status = "No mapping changes".to_string();
                    cx.notify();
                });
                return;
            }
            workspace.update(cx, |ws, cx| {
                ws.status = "Applying keys...".to_string();
                cx.notify();
            });
            let workspace_bg = workspace.clone();
            window
                .spawn(cx, async move |cx| {
                    let matrix = matrix.unwrap();
                    let mut result: Result<(), String> = Ok(());
                    for layer in &dirty_layers {
                        let start = *layer as usize * k::k681::protocol::MATRIX_LEN;
                        let slice = &matrix[start..start + k::k681::protocol::MATRIX_LEN];
                        if let Err(e) = k::k681::transport::write_matrix(*layer, slice) {
                            result = Err(format!("Error: {e}"));
                            break;
                        }
                    }
                    let msg = match result {
                        Ok(()) => {
                            workspace_bg.update(cx, |ws, cx| {
                                ws.matrix_device = Some(matrix.clone());
                                ws.status = "Mapping applied".to_string();
                                cx.notify();
                            });
                            return;
                        }
                        Err(e) => e,
                    };
                    workspace_bg.update(cx, |ws, cx| {
                        ws.status = msg;
                        cx.notify();
                    });
                })
                .detach();
        }
    });

    let clear_button = {
        let layer_b = state.layer;
        ui::button_icon(
            "map-clear".to_string(),
            "Clear to default",
            Some(ui::ICON_TRASH),
            false,
            workspace.clone(),
            move |ws| {
                if let Some(s) = slot {
                    ws.set_matrix_entry(layer_b, s, factory_entry(layer_b, s));
                }
            },
        )
    };

    let mut layer_row = gpui::div()
        .flex()
        .flex_wrap()
        .flex_none()
        .min_w(px(0.))
        .items_center()
        .gap_1();
    for (idx, name) in LAYER_NAMES.iter().enumerate() {
        let active = state.layer as usize == idx;
        let workspace_b = workspace.clone();
        layer_row = layer_row.child(
            gpui::div()
                .id(SharedString::from(format!("map-layer-{name}")))
                .px_3()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .bg(theme::button_bg(active))
                .text_color(theme::button_text(active))
                .flex()
                .items_center()
                .gap_1()
                .child(
                    gpui::div()
                        .w(px(8.))
                        .h(px(8.))
                        .rounded_full()
                        .bg(LAYER_DOT_COLORS[idx]),
                )
                .child(name.to_string())
                .on_click(move |_event, _window, cx| {
                    workspace_b.update(cx, |ws, cx| {
                        ws.mapping_layer = idx as u8;
                        cx.notify();
                    });
                }),
        );
    }

    let selected_label = slot
        .and_then(|s| key_for_slot(s).map(|k| format!("{} (slot {})", k.label, s)))
        .unwrap_or_else(|| "none".to_string());
    let current_label = current
        .as_ref()
        .map(|e| display_label(e, state.macro_names.as_deref()))
        .unwrap_or_else(|| "none".to_string());
    let current_mods = match current {
        Some(e) => match decode_entry(&e) {
            KeyAction::Key { modifiers, .. } => modifiers,
            _ => 0,
        },
        None => 0,
    };

    let groups = key_groups();

    // Grouped key picker. `combo` picks the entry written for a key
    // button: plain (mods 0, toggle clears) or combination (current
    // modifiers; toggling the active key off leaves a modifier-only
    // entry with those modifiers).
    let make_grouped_keys = |modifiers: u8, prefix: &str, combo: bool| {
        let mut root = gpui::div().flex().flex_col().gap_2();
        for (group_name, choices) in groups.iter() {
            let mut row = gpui::div().flex().flex_wrap().gap_1();
            for (name, vk) in choices {
                let layer_b = state.layer;
                let Some(slot_b) = slot else { continue };
                let Some(entry) = key_entry(modifiers, *vk, 0) else {
                    continue;
                };
                let active = current == Some(entry);
                let workspace_b = workspace.clone();
                let on_second = move |ws: &mut Workspace| {
                    if combo {
                        if ws.matrix_entry(layer_b, slot_b) == Some(entry) {
                            ws.set_matrix_entry(layer_b, slot_b, modifier_entry(modifiers));
                        } else {
                            ws.set_matrix_entry(layer_b, slot_b, entry);
                        }
                    } else {
                        toggle_entry(ws, layer_b, slot_b, entry);
                    }
                };
                row = row.child(ui::button_icon(
                    format!("{prefix}-{vk}"),
                    name,
                    None,
                    active,
                    workspace_b,
                    on_second,
                ));
            }
            root = root.child(ui::section_label(group_name)).child(row);
        }
        root
    };

    let mut editor = gpui::div().flex().flex_col().gap_3().opacity(dimmed);
    if let Some(s) = slot {
        let layer_b = state.layer;
        editor = editor.child(ui::group_icon(
            ui::ICON_KEYBOARD,
            "Key",
            make_grouped_keys(0, "map-key", false),
        ));

        let mut mod_row = gpui::div().flex().flex_wrap().gap_1();
        for (name, bit) in MODIFIERS {
            let active = current_mods & bit != 0;
            let workspace_b = workspace.clone();
            mod_row = mod_row.child(ui::button(
                format!("map-mod-{name}"),
                name.to_string(),
                active,
                workspace_b,
                move |ws| {
                    let cur = ws.matrix_entry(layer_b, s).unwrap_or([0, 0, 0, 0]);
                    if cur[0] == 0 {
                        let mods = cur[1] ^ bit;
                        ws.set_matrix_entry(layer_b, s, [cur[0], mods, cur[2], cur[3]]);
                    } else {
                        ws.status = "Modifiers apply to key entries".to_string();
                    }
                },
            ));
        }
        let combo_content = gpui::div()
            .flex()
            .flex_col()
            .gap_2()
            .child(mod_row)
            .child(make_grouped_keys(current_mods, "map-combo", true));
        editor = editor.child(ui::group_icon(ui::ICON_ADD, "Combination", combo_content));

        let mut mouse_content = gpui::div().flex().flex_col().gap_2().child(picker_row(
            "map-mouse",
            MOUSE_ACTIONS,
            |a| mouse_icon(a.code),
            PickerContext {
                current,
                workspace: &workspace,
                layer: layer_b,
                slot: s,
            },
        ));
        if let Some(e) = current
            && is_repeating_entry(&e)
        {
            let steps = entry_steps(&e);
            let hold_repeat = is_hold_repeat(&e);
            mouse_content = mouse_content
                .child(
                    gpui::div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(ui::button(
                            "map-repeat-hold".to_string(),
                            "Hold to repeat".to_string(),
                            hold_repeat,
                            workspace.clone(),
                            move |ws| {
                                if let Some(mut cur) = ws.matrix_entry(layer_b, s)
                                    && is_repeating_entry(&cur)
                                {
                                    cur[2] = 0xFF;
                                    cur[3] = 0x00;
                                    ws.set_matrix_entry(layer_b, s, cur);
                                }
                            },
                        ))
                        .child(ui::button(
                            "map-repeat-click".to_string(),
                            "Per click".to_string(),
                            !hold_repeat,
                            workspace.clone(),
                            move |ws| {
                                if let Some(cur) = ws.matrix_entry(layer_b, s)
                                    && is_repeating_entry(&cur)
                                {
                                    let next = entry_steps(&cur).min(255);
                                    ws.set_matrix_entry(layer_b, s, with_steps(cur, next));
                                }
                            },
                        )),
                )
                .child(ui::numeric_stepper(ui::NumericStepperParams {
                id: "map-scroll-steps",
                label: "Steps",
                value: format!("{steps}"),
                workspace: workspace.clone(),
                label_width: 48.0,
                input: None,
                dec: std::rc::Rc::new(move |ws: &mut Workspace| {
                    if let Some(e) = ws.matrix_entry(layer_b, s)
                        && is_repeating_entry(&e)
                    {
                        let next = entry_steps(&e).saturating_sub(1).max(1);
                        ws.set_matrix_entry(layer_b, s, with_steps(e, next));
                    }
                }) as ui::StepApply,
                inc: std::rc::Rc::new(move |ws: &mut Workspace| {
                    if let Some(e) = ws.matrix_entry(layer_b, s)
                        && is_repeating_entry(&e)
                    {
                        let next = (entry_steps(&e) + 1).min(256);
                        ws.set_matrix_entry(layer_b, s, with_steps(e, next));
                    }
                }) as ui::StepApply,
            }))
            .child(
                gpui::div()
                    .text_xs()
                    .text_color(theme::COLOR_TEXT_MUTED)
                    .child("Hold to repeat: continuous while held. Per click: one burst per press; Steps sets its size (1 = single step)."),
            );
        }
        editor = editor.child(ui::group_icon(ui::ICON_MOUSE, "Mouse", mouse_content));
        editor = editor.child(ui::group_icon(
            ui::ICON_DISC,
            "Media",
            picker_row(
                "map-media",
                MEDIA_ACTIONS,
                |a| media_icon(a.code),
                PickerContext {
                    current,
                    workspace: &workspace,
                    layer: layer_b,
                    slot: s,
                },
            ),
        ));
        editor = editor.child(ui::group_icon(
            ui::ICON_TERMINAL,
            "Command",
            picker_row(
                "map-command",
                COMMAND_ACTIONS,
                |a| command_icon(a.code, &a.entry),
                PickerContext {
                    current,
                    workspace: &workspace,
                    layer: layer_b,
                    slot: s,
                },
            ),
        ));

        let current_macro = match current {
            Some(e) => match decode_entry(&e) {
                KeyAction::Macro { kind, count, id } => Some((kind, count, id)),
                _ => None,
            },
            None => None,
        };
        let mut macro_content = gpui::div().flex().flex_col().gap_2();
        match &state.macro_names {
            None => {
                let workspace_b = workspace.clone();
                macro_content = macro_content
                    .child(
                        gpui::div()
                            .text_sm()
                            .text_color(theme::COLOR_TEXT_MUTED)
                            .child("No macros read yet."),
                    )
                    .child(
                        gpui::div()
                            .id(SharedString::from("map-macro-read"))
                            .px_3()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(theme::button_bg(false))
                            .border_1()
                            .border_color(theme::COLOR_BORDER_RAISED)
                            .text_color(theme::button_text(false))
                            .child("Read macros")
                            .on_click(move |_event, window, cx| {
                                super::macros::spawn_read_macros(workspace_b.clone(), window, cx);
                            }),
                    );
            }
            Some(names) if names.is_empty() => {
                macro_content = macro_content.child(
                    gpui::div()
                        .text_sm()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child("No macros stored. Create one in the Macros tab."),
                );
            }
            Some(names) => {
                let mut macro_row = gpui::div().flex().flex_wrap().gap_1();
                for (idx, name) in names.iter().enumerate() {
                    let active = current_macro.is_some_and(|(_, _, id)| id as usize == idx);
                    let workspace_b = workspace.clone();
                    macro_row = macro_row.child(ui::button_icon(
                        format!("map-macro-{idx}"),
                        name,
                        Some(ui::ICON_LIST),
                        active,
                        workspace_b,
                        move |ws| {
                            let is_current = matches!(
                                ws.matrix_entry(layer_b, s),
                                Some(e) if matches!(decode_entry(&e), KeyAction::Macro { id, .. } if id as usize == idx)
                            );
                            if is_current {
                                ws.set_matrix_entry(layer_b, s, EMPTY_ENTRY);
                            } else {
                                ws.set_matrix_entry(layer_b, s, macro_entry(1, 1, idx as u8));
                            }
                        },
                    ));
                }
                macro_content = macro_content.child(macro_row);
            }
        }
        if let Some((kind, count, id)) = current_macro {
            let label = state
                .macro_names
                .as_ref()
                .and_then(|names| names.get(id as usize))
                .map(|name| format!("Macro: {name}"))
                .unwrap_or_else(|| format!("Macro {id} (not in list)"));
            macro_content = macro_content.child(
                gpui::div()
                    .text_sm()
                    .text_color(theme::COLOR_TEXT_MUTED)
                    .child(label),
            );
            let cycles = if kind == 1 { count } else { 1 };
            let loop_row = gpui::div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(ui::button(
                    "map-macro-cycle".to_string(),
                    "Cycle times".to_string(),
                    kind == 1,
                    workspace.clone(),
                    move |ws| {
                        if let Some(e) = ws.matrix_entry(layer_b, s)
                            && matches!(decode_entry(&e), KeyAction::Macro { id: mid, .. } if mid == id)
                        {
                            ws.set_matrix_entry(layer_b, s, macro_entry(1, cycles, id));
                        }
                    },
                ))
                .child(ui::numeric_stepper(ui::NumericStepperParams {
                    id: "map-macro-cycles",
                    label: "",
                    value: format!("{cycles}"),
                    workspace: workspace.clone(),
                    label_width: 0.0,
                    input: None,
                    dec: std::rc::Rc::new(move |ws: &mut Workspace| {
                        if let Some(e) = ws.matrix_entry(layer_b, s)
                            && matches!(decode_entry(&e), KeyAction::Macro { id: mid, .. } if mid == id)
                        {
                            let cur = match decode_entry(&e) {
                                KeyAction::Macro { kind: 1, count, .. } => count,
                                _ => 1,
                            };
                            ws.set_matrix_entry(
                                layer_b,
                                s,
                                macro_entry(1, cur.saturating_sub(1).max(1), id),
                            );
                        }
                    }) as ui::StepApply,
                    inc: std::rc::Rc::new(move |ws: &mut Workspace| {
                        if let Some(e) = ws.matrix_entry(layer_b, s)
                            && matches!(decode_entry(&e), KeyAction::Macro { id: mid, .. } if mid == id)
                        {
                            let cur = match decode_entry(&e) {
                                KeyAction::Macro { kind: 1, count, .. } => count,
                                _ => 1,
                            };
                            ws.set_matrix_entry(
                                layer_b,
                                s,
                                macro_entry(1, cur.saturating_add(1), id),
                            );
                        }
                    }) as ui::StepApply,
                }))
                .child(ui::button(
                    "map-macro-until-any".to_string(),
                    "Until any key".to_string(),
                    kind == 2,
                    workspace.clone(),
                    move |ws| {
                        if let Some(e) = ws.matrix_entry(layer_b, s)
                            && matches!(decode_entry(&e), KeyAction::Macro { id: mid, .. } if mid == id)
                        {
                            ws.set_matrix_entry(layer_b, s, macro_entry(2, 0, id));
                        }
                    },
                ))
                .child(ui::button(
                    "map-macro-until-rel".to_string(),
                    "Until released".to_string(),
                    kind == 4,
                    workspace.clone(),
                    move |ws| {
                        if let Some(e) = ws.matrix_entry(layer_b, s)
                            && matches!(decode_entry(&e), KeyAction::Macro { id: mid, .. } if mid == id)
                        {
                            ws.set_matrix_entry(layer_b, s, macro_entry(4, 0, id));
                        }
                    },
                ));
            macro_content = macro_content.child(loop_row);
        }
        editor = editor.child(ui::group_icon(ui::ICON_LIST, "Macro", macro_content));

        let factory_entry = factory_entry(layer_b, s);
        let layer0_entry = ws_layer0_entry(&state, s);
        let layer_keys = gpui::div()
            .flex()
            .flex_wrap()
            .gap_1()
            .child(ui::button_icon(
                "map-fn1".to_string(),
                "FN1 layer key",
                Some(ui::ICON_LAYERS),
                layer0_entry == Some(fn_entry(0)),
                workspace.clone(),
                move |ws| {
                    if ws.matrix_entry(0, s) == Some(fn_entry(0)) {
                        for l in 0..=2 {
                            ws.set_matrix_entry(l, s, EMPTY_ENTRY);
                        }
                    } else {
                        ws.set_fn_assignment(s, 0);
                    }
                },
            ))
            .child(ui::button_icon(
                "map-fn2".to_string(),
                "FN2 layer key",
                Some(ui::ICON_LAYERS),
                layer0_entry == Some(fn_entry(1)),
                workspace.clone(),
                move |ws| {
                    if ws.matrix_entry(0, s) == Some(fn_entry(1)) {
                        for l in 0..=2 {
                            ws.set_matrix_entry(l, s, EMPTY_ENTRY);
                        }
                    } else {
                        ws.set_fn_assignment(s, 1);
                    }
                },
            ))
            .child(ui::button(
                "map-factory".to_string(),
                "Reset key to factory".to_string(),
                current == Some(factory_entry),
                workspace.clone(),
                move |ws| ws.set_matrix_entry(layer_b, s, factory_entry),
            ));
        editor = editor.child(ui::group_icon(ui::ICON_TIMER, "Layer keys", layer_keys));
    } else {
        editor = editor.child(
            gpui::div()
                .text_sm()
                .text_color(theme::COLOR_TEXT_MUTED)
                .child("Click a key on the keyboard to edit its assignment."),
        );
    }

    // Per-slot labels across layers for hover text (macro names resolved).
    let hover_entries: Vec<std::rc::Rc<[String; 4]>> = (0..96)
        .map(|slot_idx| {
            let mut labels = [String::new(), String::new(), String::new(), String::new()];
            if let Some(m) = &state.matrix {
                for (layer_idx, label) in labels.iter_mut().enumerate() {
                    let off = layer_idx * k::k681::protocol::MATRIX_LEN + slot_idx * 4;
                    if let Some(bytes) = m.get(off..off + 4) {
                        let e = [bytes[0], bytes[1], bytes[2], bytes[3]];
                        *label = display_label(&e, state.macro_names.as_deref());
                    }
                }
            }
            std::rc::Rc::new(labels)
        })
        .collect();

    gpui::div()
        .flex()
        .flex_col()
        .w_full()
        .gap_3()
        .child(
            gpui::div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_3()
                .child(
                    gpui::div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.))
                        .gap_1()
                        .child(gpui::div().text_xl().child("Mapping"))
                        .child(
                            gpui::div()
                                .text_sm()
                                .text_color(theme::COLOR_TEXT_MUTED)
                                .child(
                                    "Per-layer key assignments. Click the active item again to clear it. Apply writes changed layers in full from the device read-back.",
                                ),
                        ),
                )
                .child(layer_row),
        )
        .child(
            gpui::div()
                .flex()
                .items_center()
                .gap_2()
                .child(read_button)
                .child(gpui::div().flex_1())
                .child(
                    gpui::div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap_2()
                        .child(clear_button)
                        .child(apply_button),
                ),
        )
        .child(
            gpui::div()
                .flex()
                .justify_center()
                .w_full()
                .child(keyboard_grid(
                    scale,
                    Vec::new(),
                    GridOptions {
                        selected: state.selected,
                        dirty: Some(&dirty_array),
                        layer_dots: Some(&remapped),
                        hover_entries: state.matrix.as_ref().map(|_| &hover_entries[..]),
                        click: Some(GridClick::Mapping),
                    },
                    Some(workspace.clone()),
                )),
        )
        .child(
            gpui::div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(ui::section_label("Selected"))
                .child(selected_label)
                .child(ui::section_label("Assignment"))
                .child(current_label),
        )
        .child(editor)
}
