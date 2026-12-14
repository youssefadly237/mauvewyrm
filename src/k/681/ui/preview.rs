//! Keyboard preview grid rendering.

use crate::k::k681::keymap::LAYER_NAMES;
use crate::k::k681::layout::{CANVAS_H, CANVAS_W, KEYS, KNOB};
use crate::k::k681::protocol::MUSIC_FRAME_LEN;
use crate::k::k681::transport;
use crate::theme;
use crate::ui;
use crate::workspace::Workspace;
use gpui::prelude::*;
use gpui::{Entity, IntoElement, RenderOnce, SharedString, Styled, Window};

#[derive(Clone, Debug, PartialEq, IntoElement)]
pub(crate) struct KeyboardPreview {
    pub(crate) scale: f32,
    /// Live frame colors (`378` bytes interleaved, empty when none).
    pub(crate) colors: Vec<u8>,
    /// When present, key clicks register Reaction preview presses.
    pub(crate) workspace: Option<Entity<Workspace>>,
}

impl RenderOnce for KeyboardPreview {
    fn render(self, _window: &mut Window, _cx: &mut gpui::App) -> impl IntoElement {
        let mut options = GridOptions::default();
        if self.workspace.is_some() {
            options.click = Some(GridClick::PreviewPress);
        }
        keyboard_grid(self.scale, self.colors, options, self.workspace.clone())
    }
}

/// Keyboard grid rendering. `colors` is interleaved RGB per slot
/// (378 bytes). With a workspace, keys are clickable per `GridOptions`.
/// What clicking a key does in the grid.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum GridClick {
    /// RGB editor color selection.
    Rgb,
    /// Mapping slot selection.
    Mapping,
    /// Register a key press for the Reaction preview effect.
    PreviewPress,
}

/// Dot color per layer for remapped-entry indicators.
pub(crate) const LAYER_DOT_COLORS: [gpui::Rgba; 4] = [
    theme::COLOR_TEXT_ACTIVE,
    theme::COLOR_LEVEL_MID,
    theme::COLOR_LEVEL_LOW,
    theme::COLOR_BG_ACTIVE,
];

/// Display options for the keyboard grid.
#[derive(Default)]
pub(crate) struct GridOptions<'a> {
    pub selected: Option<u8>,
    pub dirty: Option<&'a [bool; 126]>,
    /// Per-slot per-layer remapped flags for dot indicators.
    pub layer_dots: Option<&'a [[bool; 4]]>,
    /// Per-slot per-layer labels across the four layers, for hover text.
    pub hover_entries: Option<&'a [std::rc::Rc<[String; 4]>]>,
    pub click: Option<GridClick>,
}

fn key_label_for_slot(slot: u8) -> String {
    KEYS.iter()
        .find(|k| k.slot == slot)
        .map(|k| format!("{} (slot {})", k.label, slot))
        .unwrap_or_else(|| format!("slot {slot}"))
}

pub(crate) fn keyboard_grid(
    scale: f32,
    colors: Vec<u8>,
    options: GridOptions,
    workspace: Option<Entity<Workspace>>,
) -> impl IntoElement {
    let GridOptions {
        selected,
        dirty,
        layer_dots,
        hover_entries,
        click,
    } = options;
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
        let lit = colors.len() == MUSIC_FRAME_LEN && slot * 3 + 2 < colors.len();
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
                    .flex_col()
                    .child(glyph)
                    .child({
                        let mut row = gpui::div().flex().items_center().justify_center();
                        if let Some(dots) = layer_dots
                            && let Some(slot_dots) = dots.get(slot)
                        {
                            for (idx, on) in slot_dots.iter().enumerate() {
                                if *on {
                                    row = row.child(
                                        gpui::div()
                                            .w(gpui::px(2.5 * scale))
                                            .h(gpui::px(2.5 * scale))
                                            .mx(gpui::px(0.75 * scale))
                                            .rounded_full()
                                            .bg(LAYER_DOT_COLORS[idx]),
                                    );
                                }
                            }
                        }
                        row
                    }),
            );
        if let Some(entries) = hover_entries
            && let Some(slot_entries) = entries.get(slot)
        {
            let slot_entries = slot_entries.clone();
            let slot_label = key_label_for_slot(key.slot);
            key_div = key_div.tooltip(move |_window, cx| {
                let mut lines = vec![slot_label.clone()];
                for (idx, name) in LAYER_NAMES.iter().enumerate() {
                    lines.push(format!("{name}: {}", slot_entries[idx]));
                }
                let lines = lines.clone();
                cx.new(|_| ui::HintTooltip::new(lines, true)).into()
            });
        }
        if let Some(workspace) = &workspace {
            let workspace = workspace.clone();
            let slot_u8 = key.slot;
            key_div = key_div
                .cursor_pointer()
                .on_click(move |_event, window, cx| {
                    if click == Some(GridClick::PreviewPress) {
                        workspace.update(cx, |ws, cx| {
                            if ws.active_tab == crate::workspace::DeviceTab::ReflexTap {
                                if ws.reflex_game.is_active() {
                                    ws.reflex_click(slot_u8);
                                } else {
                                    ws.toggle_game_custom_slot(slot_u8);
                                }
                            } else {
                                ws.preview_presses.push((slot_u8, ws.preview_tick));
                                if ws.preview_presses.len() > 32 {
                                    ws.preview_presses.remove(0);
                                }
                            }
                            cx.notify();
                        });
                        return;
                    }
                    if click == Some(GridClick::Mapping) {
                        workspace.update(cx, |ws, cx| {
                            ws.mapping_selected = Some(slot_u8);
                            cx.notify();
                        });
                        return;
                    }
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
                            .spawn(cx, async move |cx| match transport::read_color_groups() {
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
                                        ws.fail(e);
                                        cx.notify();
                                    });
                                }
                            })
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
