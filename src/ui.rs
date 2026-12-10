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
                workspace.update(cx, |ws, cx| {
                    apply(ws);
                    ws.push_music_config();
                    cx.notify();
                });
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
                workspace.update(cx, |ws, cx| {
                    apply(ws);
                    ws.push_music_config();
                    cx.notify();
                });
            }
        })
}

/// Numeric value with up/down buttons. The value box and the button
/// column have the same total height so the row stays compact.
pub fn numeric_stepper(
    id: &str,
    label: &str,
    value: String,
    workspace: Entity<Workspace>,
    label_width: f32,
    dec: impl Fn(&mut Workspace) + 'static,
    inc: impl Fn(&mut Workspace) + 'static,
) -> impl IntoElement {
    fn small_button<A: Fn(&mut Workspace) + 'static>(
        button_id: String,
        glyph: &'static str,
        apply: A,
        workspace: &Entity<Workspace>,
        button_height: f32,
    ) -> impl IntoElement {
        let workspace = workspace.clone();
        gpui::div()
            .id(SharedString::from(button_id))
            .w(px(28.))
            .h(px(button_height))
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .cursor_pointer()
            .bg(theme::button_bg(false))
            .text_color(theme::button_text(false))
            .text_xs()
            .child(glyph)
            .on_click(move |_event, _window, cx| {
                workspace.update(cx, |ws, cx| {
                    apply(ws);
                    ws.push_music_config();
                    cx.notify();
                });
            })
    }
    let button_height = (theme::NUMERIC_ROW_HEIGHT - 4.0) / 2.0;
    gpui::div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            gpui::div()
                .w(px(label_width))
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
                .child(value),
        )
        .child(
            gpui::div()
                .flex()
                .flex_col()
                .gap_1()
                .child(small_button(
                    format!("{id}-inc"),
                    "▲",
                    inc,
                    &workspace,
                    button_height,
                ))
                .child(small_button(
                    format!("{id}-dec"),
                    "▼",
                    dec,
                    &workspace,
                    button_height,
                )),
        )
}
