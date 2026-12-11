//! Shared UI components built on `theme`.
//!
//! Every control of a given kind (toggle button, numeric up/down) goes
//! through these helpers so styles stay consistent across panels.

#![allow(dead_code)]

use crate::Workspace;
use crate::theme;
use gpui::prelude::*;
use gpui::{Entity, IntoElement, SharedString, Styled, px};

/// Bordered section card with a heading, for grouping related controls.
pub fn group(title: &str, content: impl IntoElement) -> impl IntoElement {
    gpui::div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_sm()
        .bg(theme::COLOR_BG_SIDEBAR)
        .border_1()
        .border_color(theme::COLOR_BORDER)
        .child(section_label(title))
        .child(content)
}

/// Muted small section heading.
pub fn section_label(text: &str) -> impl IntoElement {
    gpui::div()
        .text_sm()
        .text_color(theme::COLOR_TEXT_MUTED)
        .child(text.to_string())
}

pub fn device_dot(connected: bool, size: f32) -> impl IntoElement {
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

/// Run a button apply callback, then push any running music stream a
/// fresh config and notify.
fn apply_and_push_music_config(
    workspace: &Entity<Workspace>,
    cx: &mut gpui::App,
    apply: &dyn Fn(&mut Workspace),
) {
    workspace.update(cx, |ws, cx| {
        apply(ws);
        ws.push_music_config();
        cx.notify();
    });
}

/// Toggle/push button. `apply` runs on click, then any running music
/// stream picks up the workspace's current music settings.
pub fn button(
    id: String,
    label: String,
    active: bool,
    workspace: Entity<Workspace>,
    apply: impl Fn(&mut Workspace) + 'static,
) -> impl IntoElement {
    gpui::div()
        .id(SharedString::from(id))
        .px_3()
        .py_1()
        .rounded_sm()
        .cursor_pointer()
        .bg(theme::button_bg(active))
        .text_color(theme::button_text(active))
        .child(label)
        .on_click({
            let workspace = workspace.clone();
            move |_event, _window, cx| {
                apply_and_push_music_config(&workspace, cx, &apply);
            }
        })
}

/// Dropdown field: label on the left, open/closed arrow on the right edge.
pub fn dropdown_button(
    id: String,
    label: String,
    open: bool,
    workspace: Entity<Workspace>,
    apply: impl Fn(&mut Workspace) + 'static,
) -> impl IntoElement {
    gpui::div()
        .id(SharedString::from(id))
        .px_3()
        .py_1()
        .rounded_sm()
        .cursor_pointer()
        .bg(theme::button_bg(open))
        .text_color(theme::button_text(open))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(label)
        .child(if open { "▴" } else { "▾" })
        .on_click({
            let workspace = workspace.clone();
            move |_event, _window, cx| {
                apply_and_push_music_config(&workspace, cx, &apply);
            }
        })
}

/// Small square stepper button (up/down glyph) with a custom click
/// handler, for steppers that need window access (debounced writes).
pub fn step_button(
    id: String,
    glyph: &str,
    on_click: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    gpui::div()
        .id(SharedString::from(id))
        .w(px(theme::STEPPER_BUTTON_WIDTH))
        .h(px(theme::STEPPER_BUTTON_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .cursor_pointer()
        .bg(theme::button_bg(false))
        .text_color(theme::button_text(false))
        .text_xs()
        .child(glyph.to_string())
        .on_click(move |_event, window, cx| {
            on_click(window, cx);
        })
}

/// Apply callback for numeric inputs: set a channel value on the workspace.
pub type NumericApply = std::rc::Rc<dyn Fn(&mut Workspace, u8)>;

/// Step callback for stepper buttons: adjust a value on the workspace.
pub type StepApply = std::rc::Rc<dyn Fn(&mut Workspace)>;

struct NumericInputState {
    focus_handle: gpui::FocusHandle,
    text: String,
    editing: bool,
}

/// A small numeric text field: click to edit, Enter commits
/// (clamped to `0..=max`), Esc cancels. Also shows +/- buttons via
/// the surrounding stepper layout when composed there.
#[derive(gpui::IntoElement)]
pub struct NumericInput {
    id: SharedString,
    display: String,
    edit_value: u8,
    max: u8,
    workspace: Entity<Workspace>,
    apply: NumericApply,
}

impl NumericInput {
    pub fn new(
        id: impl Into<SharedString>,
        value: u8,
        max: u8,
        workspace: Entity<Workspace>,
        apply: NumericApply,
    ) -> Self {
        Self {
            id: id.into(),
            display: value.to_string(),
            edit_value: value,
            max,
            workspace,
            apply,
        }
    }
}

impl gpui::RenderOnce for NumericInput {
    fn render(self, window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, cx| NumericInputState {
            focus_handle: cx.focus_handle(),
            text: self.edit_value.to_string(),
            editing: false,
        });
        let focus_handle = state.read(cx).focus_handle.clone();
        let focused = window.focused(cx).is_some_and(|h| h == focus_handle);
        let text = {
            let state_ref = state.read(cx);
            if state_ref.editing {
                state_ref.text.clone()
            } else {
                self.display.clone()
            }
        };
        let state_for_key = state.clone();
        let workspace_for_key = self.workspace.clone();
        let apply_for_key = self.apply.clone();
        let max = self.max;
        let edit_value = self.edit_value;
        gpui::div()
            .id(self.id.clone())
            .track_focus(&focus_handle)
            .w(px(theme::NUMERIC_VALUE_WIDTH))
            .h(px(theme::NUMERIC_ROW_HEIGHT))
            .rounded_sm()
            .bg(theme::COLOR_BG_INSET)
            .border_1()
            .border_color(if focused {
                theme::COLOR_BG_ACTIVE
            } else {
                theme::COLOR_BORDER
            })
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .cursor_text()
            .child(text)
            .on_mouse_down(gpui::MouseButton::Left, {
                let state = state.clone();
                move |_event, window, cx| {
                    state.update(cx, |state, _cx| {
                        state.editing = true;
                        state.text = edit_value.to_string();
                    });
                    focus_handle.focus(window, cx);
                    window.refresh();
                }
            })
            .on_mouse_down_out({
                let state = state.clone();
                move |_event, _window, cx| {
                    state.update(cx, |state, _cx| {
                        state.editing = false;
                        state.text = edit_value.to_string();
                    });
                }
            })
            .on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                match key {
                    "backspace" => {
                        state_for_key.update(cx, |state, _cx| {
                            state.text.pop();
                            if state.text.is_empty() {
                                state.text = "0".to_string();
                            }
                        });
                    }
                    "enter" => {
                        if let Ok(parsed) = state_for_key.read(cx).text.parse::<u16>() {
                            let value = parsed.min(max as u16) as u8;
                            workspace_for_key.update(cx, |ws, _cx| {
                                apply_for_key(ws, value);
                                ws.push_music_config();
                            });
                            state_for_key.update(cx, |state, _cx| {
                                state.editing = false;
                                state.text = value.to_string();
                            });
                        }
                    }
                    "escape" => {
                        state_for_key.update(cx, |state, _cx| {
                            state.editing = false;
                            state.text = edit_value.to_string();
                        });
                    }
                    _ if key.chars().count() == 1
                        && key.chars().next().is_some_and(|c| c.is_ascii_digit()) =>
                    {
                        state_for_key.update(cx, |state, _cx| {
                            if state.text == "0" {
                                state.text = key.to_string();
                            } else if state.text.len() < 3 {
                                state.text.push_str(key);
                            }
                        });
                    }
                    _ => {}
                }
                window.refresh();
            })
            .on_scroll({
                let state = state.clone();
                let workspace = self.workspace.clone();
                let apply = self.apply.clone();
                let max = self.max;
                move |event, window, cx| {
                    let dy = match event.delta {
                        gpui::ScrollDelta::Lines(point) => point.y,
                        gpui::ScrollDelta::Pixels(point) => f32::from(point.y),
                    };
                    if dy == 0.0 {
                        return;
                    }
                    let step: i16 = if dy > 0.0 { 1 } else { -1 };
                    let current = state.read(cx).text.parse::<i16>().unwrap_or(0);
                    let value = (current + step).clamp(0, max as i16) as u8;
                    workspace.update(cx, |ws, _cx| {
                        apply(ws, value);
                        ws.push_music_config();
                    });
                    state.update(cx, |state, _cx| {
                        state.text = value.to_string();
                    });
                    cx.stop_propagation();
                    window.refresh();
                }
            })
    }
}

/// Parameters for [`numeric_stepper`].
pub struct NumericStepperParams<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub value: String,
    pub workspace: Entity<Workspace>,
    pub label_width: f32,
    pub input: Option<(u8, u8, NumericApply)>,
    pub dec: StepApply,
    pub inc: StepApply,
}

/// Numeric value with up/down buttons. The value box and the button
/// column have the same total height so the row stays compact.
pub fn numeric_stepper(params: NumericStepperParams) -> impl IntoElement {
    let NumericStepperParams {
        id,
        label,
        value,
        workspace,
        label_width,
        input,
        dec,
        inc,
    } = params;
    fn small_button(
        button_id: String,
        glyph: &'static str,
        apply: StepApply,
        workspace: &Entity<Workspace>,
    ) -> impl IntoElement {
        let workspace = workspace.clone();
        step_button(button_id, glyph, move |_window, cx| {
            apply_and_push_music_config(&workspace, cx, &*apply);
        })
    }
    let mut row = gpui::div().flex().items_center().gap_2().child(
        gpui::div()
            .w(px(label_width))
            .text_sm()
            .text_color(theme::COLOR_TEXT_MUTED)
            .child(label.to_string()),
    );
    let has_input = input.is_some();
    if let Some((edit_value, max, apply)) = input {
        row = row.child(NumericInput::new(
            format!("{id}-input"),
            edit_value,
            max,
            workspace.clone(),
            apply,
        ));
    } else {
        row = row.child(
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
                .child(value),
        );
    }
    let row = if !has_input {
        let workspace_scroll = workspace.clone();
        let dec_scroll = dec.clone();
        let inc_scroll = inc.clone();
        row.on_scroll(move |event, _window, cx| {
            let dy = match event.delta {
                gpui::ScrollDelta::Lines(point) => point.y,
                gpui::ScrollDelta::Pixels(point) => f32::from(point.y),
            };
            if dy == 0.0 {
                return;
            }
            workspace_scroll.update(cx, |ws, cx| {
                if dy > 0.0 {
                    inc_scroll(ws);
                } else {
                    dec_scroll(ws);
                }
                ws.push_music_config();
                cx.notify();
            });
            cx.stop_propagation();
        })
    } else {
        row
    };
    row.child(
        gpui::div()
            .flex()
            .flex_col()
            .gap_1()
            .child(small_button(format!("{id}-inc"), "▲", inc, &workspace))
            .child(small_button(format!("{id}-dec"), "▼", dec, &workspace)),
    )
}
