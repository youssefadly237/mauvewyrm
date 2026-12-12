//! Shared UI components built on `theme`.
//!
//! Every control of a given kind (toggle button, numeric up/down) goes
//! through these helpers so styles stay consistent across panels.

#![allow(dead_code)]

use crate::Workspace;
use crate::theme;
use gpui::prelude::*;
use gpui::{
    App, Bounds, ClipboardItem, Context, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, GlobalElementId, IntoElement, LayoutId, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine, SharedString, Style,
    Styled, TextRun, UTF16Selection, UnderlineStyle, Window, fill, point, px, relative, size,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

fn group_shell(header: impl IntoElement, content: impl IntoElement) -> impl IntoElement {
    gpui::div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_sm()
        .bg(theme::COLOR_BG_SIDEBAR)
        .border_1()
        .border_color(theme::COLOR_BORDER)
        .child(header)
        .child(content)
}

/// Bordered section card with a heading, for grouping related controls.
pub fn group(title: &str, content: impl IntoElement) -> impl IntoElement {
    group_shell(section_label(title), content)
}

/// Section card with an icon heading.
pub fn group_icon(glyph: char, title: &str, content: impl IntoElement) -> impl IntoElement {
    group_shell(
        gpui::div()
            .flex()
            .items_center()
            .gap_2()
            .child(icon(glyph, 14.0, theme::COLOR_TEXT_MUTED))
            .child(section_label(title)),
        content,
    )
}

/// Muted small section heading.
pub fn section_label(text: &str) -> impl IntoElement {
    gpui::div()
        .text_sm()
        .text_color(theme::COLOR_TEXT_MUTED)
        .child(text.to_string())
}

/// Embedded icon font family (subset Nerd Font registered in `main`).
pub const ICON_FONT: &str = "Mauvewyrm Icons";

/// Monospaced font with fallbacks to the mono fonts each OS ships, for
/// code listings (the raw hex block).
pub fn mono_font() -> gpui::Font {
    let mut font = gpui::font("JetBrains Mono");
    font.fallbacks = Some(gpui::FontFallbacks::from_fonts(
        [
            "Consolas",
            "Menlo",
            "DejaVu Sans Mono",
            "Liberation Mono",
            "Courier New",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect(),
    ));
    font
}

/// Icon glyphs in the embedded subset font.
pub const ICON_KEYBOARD: char = '\u{f11c}';
/// Mouse category.
pub const ICON_MOUSE: char = '\u{f037d}';
/// Mouse-pointer click.
pub const ICON_CLICK: char = '\u{f0cfd}';
/// Media category (compact disc).
pub const ICON_DISC: char = '\u{ede9}';
/// Command category (terminal).
pub const ICON_TERMINAL: char = '\u{ea85}';
/// Ordered list (macro category).
pub const ICON_LIST: char = '\u{eb16}';
/// Layers (FN layer selector).
pub const ICON_LAYERS: char = '\u{ebd2}';
/// Timer (tap layer).
pub const ICON_TIMER: char = '\u{f051b}';
/// Settings gear.
pub const ICON_GEAR: char = '\u{eaf8}';
/// Save (floppy).
pub const ICON_SAVE: char = '\u{eb4b}';
/// Trash (delete).
pub const ICON_TRASH: char = '\u{ea81}';
/// Copy (duplicate).
pub const ICON_COPY: char = '\u{ebcc}';
/// Check (apply/confirm).
pub const ICON_CHECK: char = '\u{eab2}';
/// Close (cancel).
pub const ICON_CLOSE: char = '\u{ea76}';
/// Add (plus).
pub const ICON_ADD: char = '\u{ea60}';
/// Refresh (reset).
pub const ICON_REFRESH: char = '\u{eb37}';
/// Ban (disable).
pub const ICON_BAN: char = '\u{f05e}';
/// Lock.
pub const ICON_LOCK: char = '\u{f023}';
/// Play.
pub const ICON_PLAY: char = '\u{eb2c}';
/// Pause.
pub const ICON_PAUSE: char = '\u{ead1}';
/// Next track.
pub const ICON_NEXT: char = '\u{f04ad}';
/// Previous track.
pub const ICON_PREV: char = '\u{f04ae}';
/// Stop.
pub const ICON_STOP: char = '\u{eba5}';
/// Volume up.
pub const ICON_VOLUME_UP: char = '\u{f028}';
/// Volume down.
pub const ICON_VOLUME_DOWN: char = '\u{f027}';
/// Mute.
pub const ICON_MUTE: char = '\u{eb24}';
/// Brightness.
pub const ICON_BRIGHTNESS: char = '\u{f00de}';
/// Email.
pub const ICON_EMAIL: char = '\u{f01ee}';
/// Home page.
pub const ICON_HOME: char = '\u{e617}';
/// Calculator.
pub const ICON_CALCULATOR: char = '\u{f1ec}';
/// Favorites.
pub const ICON_STAR: char = '\u{f005}';
/// Search.
pub const ICON_SEARCH: char = '\u{ea6d}';
/// History.
pub const ICON_HISTORY: char = '\u{ea82}';
/// Bookmark.
pub const ICON_BOOKMARK: char = '\u{eaa5}';
/// Pulse (task manager).
pub const ICON_PULSE: char = '\u{eb31}';
/// Dashboard.
pub const ICON_DASHBOARD: char = '\u{eacd}';
/// Desktop.
pub const ICON_DESKTOP: char = '\u{f108}';
/// Zoom in.
pub const ICON_ZOOM_IN: char = '\u{eb81}';
/// Zoom out.
pub const ICON_ZOOM_OUT: char = '\u{eb82}';
/// Undo.
pub const ICON_UNDO: char = '\u{f0e2}';
/// Mouse variant (scroll).
pub const ICON_MOUSE_VARIANT: char = '\u{f037f}';
/// Palette (RGB tab).
pub const ICON_PALETTE: char = '\u{f03d8}';
/// Mouse move up (scroll up).
pub const ICON_MOUSE_MOVE_UP: char = '\u{f1551}';
/// Mouse move down (scroll down).
pub const ICON_MOUSE_MOVE_DOWN: char = '\u{f1550}';
/// Chrome close (close window).
pub const ICON_CHROME_CLOSE: char = '\u{eab8}';
/// Brightness low.
pub const ICON_BRIGHTNESS_LOW: char = '\u{f00db}';
/// Lock (codicons).
pub const ICON_LOCK_COD: char = '\u{ea75}';
/// Arrow left (back).
pub const ICON_ARROW_LEFT: char = '\u{f060}';
/// Arrow right (forward).
pub const ICON_ARROW_RIGHT: char = '\u{f061}';
/// Arrow up (scroll up, Y+).
pub const ICON_ARROW_UP: char = '\u{f062}';
/// Arrow down (scroll down, Y-).
pub const ICON_ARROW_DOWN: char = '\u{f063}';
/// Arrows up-down (vertical scroll axis).
pub const ICON_ARROWS_UP_DOWN: char = '\u{f07d}';
/// Arrows left-right (horizontal scroll axis).
pub const ICON_ARROWS_LEFT_RIGHT: char = '\u{f07e}';
/// Apple logo (Mac OS mode).
pub const ICON_APPLE: char = '\u{f179}';
/// Windows 11 logo (Windows OS mode).
pub const ICON_WINDOWS11: char = '\u{e8e5}';
/// Linux (Tux) logo.
pub const ICON_LINUX: char = '\u{f17c}';

/// Icon glyph rendered in the embedded subset font at the given size.
pub fn icon(glyph: char, size: f32, color: gpui::Rgba) -> impl IntoElement {
    gpui::div()
        .w(px(size))
        .h(px(size))
        .flex()
        .items_center()
        .justify_center()
        .child(
            gpui::div()
                .font_family(ICON_FONT)
                .text_size(px(size))
                .text_color(color)
                .pt(px(size * 0.15))
                .child(glyph.to_string()),
        )
}

/// Keycap chip: bordered raised cell with optional icon and label.
pub fn keycap(label: &str, glyph: Option<char>) -> impl IntoElement {
    let mut row = gpui::div().flex().items_center().justify_center().gap_1();
    if let Some(glyph) = glyph {
        row = row.child(icon(glyph, 13.0, theme::COLOR_TEXT));
    }
    row = row.child(label.to_string());
    gpui::div()
        .px_2()
        .py_1()
        .min_w(px(28.))
        .flex()
        .justify_center()
        .rounded_sm()
        .bg(theme::COLOR_BG_RAISED)
        .border_1()
        .border_color(theme::COLOR_BORDER_RAISED)
        .text_sm()
        .child(row)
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

pub(crate) struct HintTooltip {
    lines: Vec<String>,
    emphasize_first: bool,
}

impl HintTooltip {
    pub(crate) fn new(lines: Vec<String>, emphasize_first: bool) -> Self {
        Self {
            lines,
            emphasize_first,
        }
    }

    pub(crate) fn text(text: &str) -> Self {
        Self {
            lines: vec![text.to_string()],
            emphasize_first: false,
        }
    }
}

impl gpui::Render for HintTooltip {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<Self>,
    ) -> impl IntoElement {
        gpui::div()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded_sm()
            .bg(theme::COLOR_BG_INSET)
            .border_1()
            .border_color(theme::COLOR_BORDER_RAISED)
            .children(self.lines.iter().enumerate().map(|(idx, line)| {
                gpui::div()
                    .text_xs()
                    .text_color(if idx == 0 && self.emphasize_first {
                        theme::COLOR_TEXT_ACTIVE
                    } else {
                        theme::COLOR_TEXT
                    })
                    .child(line.clone())
            }))
    }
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
        ws.music_config_changed();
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
        .border_1()
        .border_color(theme::COLOR_BORDER_RAISED)
        .text_color(theme::button_text(active))
        .child(label)
        .on_click({
            let workspace = workspace.clone();
            move |_event, _window, cx| {
                apply_and_push_music_config(&workspace, cx, &apply);
            }
        })
}

/// Toggle/push button with an optional leading icon glyph.
pub fn button_icon(
    id: String,
    label: &str,
    glyph: Option<char>,
    active: bool,
    workspace: Entity<Workspace>,
    apply: impl Fn(&mut Workspace) + 'static,
) -> impl IntoElement {
    let fg = theme::button_text(active);
    let mut row = gpui::div().flex().items_center().gap_1();
    if let Some(glyph) = glyph {
        row = row.child(icon(glyph, 13.0, fg));
    }
    row = row.child(label.to_string());
    gpui::div()
        .id(SharedString::from(id))
        .px_3()
        .py_1()
        .rounded_sm()
        .cursor_pointer()
        .bg(theme::button_bg(active))
        .border_1()
        .border_color(theme::COLOR_BORDER_RAISED)
        .text_color(fg)
        .child(row)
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

/// A small numeric text field on the shared editor element: click to
/// edit (digits only), Enter commits clamped to `0..=max`, Esc reverts.
/// Scroll wheel steps the value. Also shows +/- buttons via the
/// surrounding stepper layout when composed there.
struct NumericStep<'a> {
    state: &'a Entity<TextInputState>,
    workspace: &'a Entity<Workspace>,
    apply: &'a NumericApply,
    max: u8,
    fallback: u8,
}

fn numeric_step(ctx: NumericStep, delta: i16, window: &mut Window, cx: &mut App) {
    let current = ctx
        .state
        .read(cx)
        .content
        .trim()
        .parse::<i16>()
        .unwrap_or(ctx.fallback as i16);
    let value = (current + delta).clamp(0, ctx.max as i16) as u8;
    ctx.workspace.update(cx, |ws, _cx| {
        (ctx.apply)(ws, value);
        ws.music_config_changed();
    });
    let committed = value.to_string();
    ctx.state.update(cx, |state, cx| {
        state.committed = committed.clone();
        state.content = committed.clone().into();
        let end = state.content.len();
        state.move_to(end, window, cx);
    });
}

#[derive(gpui::IntoElement)]
pub struct NumericInput {
    id: SharedString,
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
            edit_value: value,
            max,
            workspace,
            apply,
        }
    }
}

impl gpui::RenderOnce for NumericInput {
    fn render(self, window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, cx| {
            TextInputState::new(
                self.edit_value.to_string(),
                String::new(),
                true,
                self.max.to_string().len(),
                cx,
            )
        });
        let focus_handle = state.read(cx).focus_handle.clone();
        let focused = window.focused(cx).is_some_and(|h| h == focus_handle);
        let committed = self.edit_value.to_string();
        if !focused && state.read(cx).blink_running {
            state.update(cx, |state, _cx| state.stop_blink());
        }
        if state.read(cx).committed != committed {
            let value = committed.clone();
            state.update(cx, |state, cx| {
                state.committed = value.clone();
                state.content = value.clone().into();
                let end = state.content.len();
                state.selected_range = end..end;
                state.selection_reversed = false;
                state.marked_range = None;
                cx.notify();
            });
        }
        let state_key = state.clone();
        let workspace_key = self.workspace.clone();
        let apply_key = self.apply.clone();
        let max = self.max;
        let edit_value = self.edit_value;
        gpui::div()
            .id(self.id.clone())
            .key_context("TextInput")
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
            .px_2()
            .overflow_hidden()
            .cursor(gpui::CursorStyle::IBeam)
            .text_sm()
            .child(TextElement {
                input: state.clone(),
                centered: true,
            })
            .on_mouse_down(gpui::MouseButton::Left, {
                let state = state.clone();
                move |event, window, cx| {
                    focus_handle.focus(window, cx);
                    state.update(cx, |state, cx| {
                        state.is_selecting = true;
                        let idx = state.index_for_mouse_position(event.position);
                        if event.modifiers.shift {
                            state.select_to(idx, window, cx);
                        } else {
                            state.move_to(idx, window, cx);
                        }
                    });
                    window.refresh();
                }
            })
            .on_mouse_up(gpui::MouseButton::Left, {
                let state = state.clone();
                move |_event, _window, cx| {
                    state.update(cx, |state, _cx| state.is_selecting = false);
                }
            })
            .on_mouse_up_out(gpui::MouseButton::Left, {
                let state = state.clone();
                move |_event, _window, cx| {
                    state.update(cx, |state, _cx| state.is_selecting = false);
                }
            })
            .on_mouse_move({
                let state = state.clone();
                move |event, window, cx| {
                    if state.read(cx).is_selecting {
                        state.update(cx, |state, cx| {
                            let idx = state.index_for_mouse_position(event.position);
                            state.select_to(idx, window, cx);
                        });
                        window.refresh();
                    }
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Backspace, window, cx| {
                    state.update(cx, |state, cx| state.backspace(&Backspace, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Delete, window, cx| {
                    state.update(cx, |state, cx| state.delete(&Delete, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Left, window, cx| {
                    state.update(cx, |state, cx| state.left(&Left, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Right, window, cx| {
                    state.update(cx, |state, cx| state.right(&Right, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &SelectLeft, window, cx| {
                    state.update(cx, |state, cx| state.select_left(&SelectLeft, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &SelectRight, window, cx| {
                    state.update(cx, |state, cx| state.select_right(&SelectRight, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &SelectAll, window, cx| {
                    state.update(cx, |state, cx| state.select_all(&SelectAll, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Home, window, cx| {
                    state.update(cx, |state, cx| state.home(&Home, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &End, window, cx| {
                    state.update(cx, |state, cx| state.end(&End, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Copy, window, cx| {
                    state.update(cx, |state, cx| state.copy(&Copy, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Cut, window, cx| {
                    state.update(cx, |state, cx| state.cut(&Cut, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Paste, window, cx| {
                    let text: String = cx
                        .read_from_clipboard()
                        .and_then(|item| item.text())
                        .map(|t| t.chars().filter(|c| c.is_ascii_digit()).collect())
                        .unwrap_or_default();
                    if !text.is_empty() {
                        state.update(cx, |state, cx| state.insert_text(&text, window, cx));
                    }
                }
            })
            .on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                match key {
                    "enter" => {
                        let parsed = state_key.read(cx).content.trim().parse::<u16>();
                        match parsed {
                            Ok(parsed) => {
                                let value = parsed.min(max as u16) as u8;
                                workspace_key.update(cx, |ws, _cx| {
                                    apply_key(ws, value);
                                    ws.music_config_changed();
                                });
                                let committed = value.to_string();
                                state_key.update(cx, |state, cx| {
                                    state.committed = committed.clone();
                                    state.content = committed.clone().into();
                                    let end = state.content.len();
                                    state.move_to(end, window, cx);
                                });
                            }
                            Err(_) => {
                                state_key.update(cx, |state, cx| {
                                    state.content = state.committed.clone().into();
                                    let end = state.content.len();
                                    state.move_to(end, window, cx);
                                });
                            }
                        }
                    }
                    "escape" => {
                        state_key.update(cx, |state, cx| {
                            state.content = state.committed.clone().into();
                            let end = state.content.len();
                            state.move_to(end, window, cx);
                        });
                    }
                    "up" => {
                        numeric_step(
                            NumericStep {
                                state: &state_key,
                                workspace: &workspace_key,
                                apply: &apply_key,
                                max,
                                fallback: edit_value,
                            },
                            1,
                            window,
                            cx,
                        );
                    }
                    "down" => {
                        numeric_step(
                            NumericStep {
                                state: &state_key,
                                workspace: &workspace_key,
                                apply: &apply_key,
                                max,
                                fallback: edit_value,
                            },
                            -1,
                            window,
                            cx,
                        );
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
                let edit_value = self.edit_value;
                move |event, window, cx| {
                    let dy = match event.delta {
                        gpui::ScrollDelta::Lines(point) => point.y,
                        gpui::ScrollDelta::Pixels(point) => f32::from(point.y),
                    };
                    if dy == 0.0 {
                        return;
                    }
                    let delta: i16 = if dy > 0.0 { 1 } else { -1 };
                    numeric_step(
                        NumericStep {
                            state: &state,
                            workspace: &workspace,
                            apply: &apply,
                            max,
                            fallback: edit_value,
                        },
                        delta,
                        window,
                        cx,
                    );
                    cx.stop_propagation();
                    window.refresh();
                }
            })
    }
}

gpui::actions!(
    text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        ShowCharacterPalette,
        Paste,
        Cut,
        Copy,
    ]
);

/// Apply callback for text inputs: set a string value on the workspace.
pub type TextApply = std::rc::Rc<dyn Fn(&mut Workspace, String)>;

struct TextInputState {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    committed: String,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
    blink_visible: bool,
    blink_generation: usize,
    blink_running: bool,
    auto_focused: bool,
    digits_only: bool,
    max_len: usize,
}

impl TextInputState {
    fn new(
        content: String,
        placeholder: String,
        digits_only: bool,
        max_len: usize,
        cx: &mut gpui::Context<Self>,
    ) -> Self {
        let len = content.len();
        Self {
            focus_handle: cx.focus_handle(),
            committed: content.clone(),
            content: content.into(),
            placeholder: placeholder.into(),
            selected_range: len..len,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
            blink_visible: true,
            blink_generation: 0,
            blink_running: false,
            auto_focused: false,
            digits_only,
            max_len,
        }
    }

    fn restart_blink(&mut self, cx: &mut Context<Self>) {
        self.blink_visible = true;
        self.blink_running = true;
        self.spawn_blink_timer(cx);
    }

    /// Stop the blink ticker (called on focus loss).
    fn stop_blink(&mut self) {
        self.blink_running = false;
        self.blink_generation = self.blink_generation.wrapping_add(1);
    }

    fn spawn_blink_timer(&mut self, cx: &mut Context<Self>) {
        self.blink_generation = self.blink_generation.wrapping_add(1);
        let generation = self.blink_generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(500))
                .await;
            let Some(this) = this.upgrade() else {
                return;
            };
            this.update(cx, |state, cx| {
                if state.blink_running && state.blink_generation == generation {
                    state.blink_visible = !state.blink_visible;
                    cx.notify();
                    cx.refresh_windows();
                    state.spawn_blink_timer(cx);
                }
            });
        })
        .detach();
    }

    fn insert_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.restart_blink(cx);
        self.replace_text_in_range(None, text, window, cx);
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx)
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx)
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let prev = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == prev {
                window.play_system_bell();
                return;
            }
            self.select_to(prev, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                window.play_system_bell();
                return;
            }
            self.select_to(next, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = true;
        window.request_virtual_keyboard();

        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), window, cx)
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn show_character_palette(
        &mut self,
        _: &ShowCharacterPalette,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.show_character_palette();
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &text.replace("\n", " "), window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }
    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.restart_blink(cx);
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }

        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        line.closest_index_for_x(position.x - bounds.left())
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.restart_blink(cx);
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;

        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }

        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;

        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }

        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }

    fn reset(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.content = "".into();
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.last_layout = None;
        self.last_bounds = None;
        self.is_selecting = false;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }
}

impl EntityInputHandler for TextInputState {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let filtered;
        let new_text = if self.digits_only {
            filtered = new_text
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect::<String>();
            &filtered
        } else {
            new_text
        };
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        let truncated;
        let new_text = if self.digits_only && self.max_len > 0 {
            let room = self
                .max_len
                .saturating_sub(self.content.len() - range.len());
            if new_text.len() > room {
                truncated = new_text[..room].to_string();
                &truncated
            } else {
                new_text
            }
        } else {
            new_text
        };
        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let filtered;
        let new_text = if self.digits_only {
            filtered = new_text
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect::<String>();
            &filtered
        } else {
            new_text
        };
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        let truncated;
        let new_text = if self.digits_only && self.max_len > 0 {
            let room = self
                .max_len
                .saturating_sub(self.content.len() - range.len());
            if new_text.len() > room {
                truncated = new_text[..room].to_string();
                &truncated
            } else {
                new_text
            }
        } else {
            new_text
        };
        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        let insertion_start_utf16 = self.offset_to_utf16(range.start);
        let inserted_length_utf16 = new_text.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(insertion_start_utf16 + selected.start.min(inserted_length_utf16)
                        ..insertion_start_utf16 + selected.end.min(inserted_length_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;

        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let last_layout = self.last_layout.as_ref()?;
        if last_layout.text != self.content {
            return None;
        }
        let range = self.range_from_utf16(&range_utf16);
        Some(Bounds::from_corners(
            point(
                bounds.left() + last_layout.x_for_index(range.start),
                bounds.top(),
            ),
            point(
                bounds.left() + last_layout.x_for_index(range.end),
                bounds.bottom(),
            ),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let line_point = self.last_bounds?.localize(&point)?;
        let last_layout = self.last_layout.as_ref()?;

        if last_layout.text != self.content {
            return None;
        }
        let utf8_index = last_layout.closest_index_for_x(line_point.x);
        Some(self.offset_to_utf16(utf8_index))
    }
}

struct TextElement {
    input: Entity<TextInputState>,
    centered: bool,
}

struct TextPrepaintState {
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    x_offset: Pixels,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = TextPrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let style = window.text_style();

        let (display_text, text_color) = if content.is_empty() {
            let mut faint = style.color;
            faint.a *= 0.5;
            (input.placeholder.clone(), faint)
        } else {
            (content, style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked_range) = input.marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked_range.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked_range.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let font_size = style.font_size.to_pixels(window.rem_size());
        let text_len = display_text.len();
        let line = window
            .text_system()
            .shape_line(display_text, font_size, &runs, None);
        let x_offset = if self.centered {
            let off = (bounds.size.width - line.x_for_index(text_len)) / 2.0;
            if off < px(0.) { px(0.) } else { off }
        } else {
            px(0.)
        };
        let cursor_pos = line.x_for_index(cursor);
        let caret_h = (bounds.bottom() - bounds.top()) * 0.8;
        let (selection, cursor) = if selected_range.is_empty() {
            (
                None,
                input.blink_visible.then_some(fill(
                    Bounds::new(
                        point(
                            bounds.left() + x_offset + cursor_pos,
                            bounds.top() + (bounds.bottom() - bounds.top() - caret_h) / 2.0,
                        ),
                        size(px(2.), caret_h),
                    ),
                    theme::COLOR_TEXT_ACTIVE,
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() + x_offset + line.x_for_index(selected_range.start),
                            bounds.top(),
                        ),
                        point(
                            bounds.left() + x_offset + line.x_for_index(selected_range.end),
                            bounds.bottom(),
                        ),
                    ),
                    gpui::rgba(0x3a5a8a90),
                )),
                None,
            )
        };
        TextPrepaintState {
            line: Some(line),
            cursor,
            selection,
            x_offset,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        if let Some(selection) = prepaint.selection.take() {
            window.paint_quad(selection)
        }
        let line = prepaint.line.take().unwrap();
        line.paint(
            bounds.origin + point(prepaint.x_offset, px(0.)),
            window.line_height(),
            gpui::TextAlign::Left,
            None,
            window,
            cx,
        )
        .unwrap();

        if focus_handle.is_focused(window)
            && let Some(cursor) = prepaint.cursor.take()
        {
            window.paint_quad(cursor);
        }

        self.input.update(cx, |input, _cx| {
            input.last_layout = Some(line);
            input.last_bounds = Some(bounds);
        });
    }
}

/// A text field with a real caret: click to place, arrows/home/end move,
/// shift selects, Enter commits, Esc reverts to the committed value.
#[derive(gpui::IntoElement)]
pub struct TextInput {
    id: SharedString,
    value: String,
    placeholder: String,
    width: f32,
    workspace: Entity<Workspace>,
    apply: TextApply,
    auto_focus: bool,
}

impl TextInput {
    pub fn new(
        id: impl Into<SharedString>,
        value: String,
        placeholder: &str,
        width: f32,
        workspace: Entity<Workspace>,
        apply: TextApply,
    ) -> Self {
        Self {
            id: id.into(),
            value,
            placeholder: placeholder.to_string(),
            width,
            workspace,
            apply,
            auto_focus: false,
        }
    }

    /// Focus the field the first time this instance renders. Give each
    /// editing session a fresh id so the focus happens once per session.
    pub fn with_auto_focus(mut self) -> Self {
        self.auto_focus = true;
        self
    }
}

impl gpui::RenderOnce for TextInput {
    fn render(self, window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, cx| {
            TextInputState::new(self.value.clone(), self.placeholder.clone(), false, 0, cx)
        });
        let focus_handle = state.read(cx).focus_handle.clone();
        let focused = window.focused(cx).is_some_and(|h| h == focus_handle);
        if self.auto_focus && !focused && !state.read(cx).auto_focused {
            state.update(cx, |state, _cx| state.auto_focused = true);
            window.focus(&focus_handle, cx);
        }
        if !focused && state.read(cx).blink_running {
            state.update(cx, |state, _cx| state.stop_blink());
        }
        if state.read(cx).committed != self.value {
            let value = self.value.clone();
            state.update(cx, |state, cx| {
                state.committed = value.clone();
                state.content = value.clone().into();
                let end = state.content.len();
                state.selected_range = end..end;
                state.selection_reversed = false;
                state.marked_range = None;
                cx.notify();
            });
        }
        let workspace_key = self.workspace.clone();
        let apply_key = self.apply.clone();
        let state_key = state.clone();
        gpui::div()
            .id(self.id.clone())
            .key_context("TextInput")
            .track_focus(&focus_handle)
            .w(px(self.width))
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
            .px_2()
            .overflow_hidden()
            .cursor(gpui::CursorStyle::IBeam)
            .text_sm()
            .child(TextElement {
                input: state.clone(),
                centered: false,
            })
            .on_mouse_down(gpui::MouseButton::Left, {
                let state = state.clone();
                move |event, window, cx| {
                    state.update(cx, |state, cx| state.on_mouse_down(event, window, cx));
                    window.refresh();
                }
            })
            .on_mouse_up(gpui::MouseButton::Left, {
                let state = state.clone();
                move |event, window, cx| {
                    state.update(cx, |state, cx| state.on_mouse_up(event, window, cx));
                }
            })
            .on_mouse_up_out(gpui::MouseButton::Left, {
                let state = state.clone();
                move |event, window, cx| {
                    state.update(cx, |state, cx| state.on_mouse_up(event, window, cx));
                }
            })
            .on_mouse_move({
                let state = state.clone();
                move |event, window, cx| {
                    state.update(cx, |state, cx| state.on_mouse_move(event, window, cx));
                    window.refresh();
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Backspace, window, cx| {
                    state.update(cx, |state, cx| state.backspace(&Backspace, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Delete, window, cx| {
                    state.update(cx, |state, cx| state.delete(&Delete, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Left, window, cx| {
                    state.update(cx, |state, cx| state.left(&Left, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Right, window, cx| {
                    state.update(cx, |state, cx| state.right(&Right, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &SelectLeft, window, cx| {
                    state.update(cx, |state, cx| state.select_left(&SelectLeft, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &SelectRight, window, cx| {
                    state.update(cx, |state, cx| state.select_right(&SelectRight, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &SelectAll, window, cx| {
                    state.update(cx, |state, cx| state.select_all(&SelectAll, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Home, window, cx| {
                    state.update(cx, |state, cx| state.home(&Home, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &End, window, cx| {
                    state.update(cx, |state, cx| state.end(&End, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Paste, window, cx| {
                    state.update(cx, |state, cx| state.paste(&Paste, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Copy, window, cx| {
                    state.update(cx, |state, cx| state.copy(&Copy, window, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &Cut, window, cx| {
                    state.update(cx, |state, cx| state.cut(&Cut, window, cx));
                }
            })
            .on_key_down(move |event, window, cx| {
                match event.keystroke.key.as_str() {
                    "enter" => {
                        let text = state_key.read(cx).content.to_string();
                        workspace_key.update(cx, |ws, cx| {
                            apply_key(ws, text.clone());
                            cx.notify();
                        });
                        state_key.update(cx, |state, _cx| {
                            state.committed = text;
                        });
                    }
                    "escape" => {
                        state_key.update(cx, |state, cx| {
                            state.content = state.committed.clone().into();
                            let end = state.content.len();
                            state.move_to(end, window, cx);
                        });
                    }
                    _ => {}
                }
                window.refresh();
            })
    }
}

/// Workspace mutation callback for [`InlineRename`] cancel.
pub type WorkspaceApply = std::rc::Rc<dyn Fn(&mut Workspace)>;

/// What a click on a renameable list row means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowClick {
    Ignore,
    Select,
    BeginRename,
}

pub fn row_click(editing_this: bool, click_count: usize) -> RowClick {
    if editing_this {
        RowClick::Ignore
    } else if click_count == 2 {
        RowClick::BeginRename
    } else {
        RowClick::Select
    }
}

/// Inline rename editor: an auto-focused text field plus a cancel
/// glyph. `apply` runs on Enter, `cancel` on the glyph. Give each
/// editing session a fresh `id` so the field mounts (and focuses)
/// once per session.
const RENAME_WIDTH: f32 = 148.0;

#[derive(gpui::IntoElement)]
pub struct InlineRename {
    id: SharedString,
    value: String,
    placeholder: String,
    workspace: Entity<Workspace>,
    apply: TextApply,
    cancel: WorkspaceApply,
}

impl InlineRename {
    pub fn new(
        id: impl Into<SharedString>,
        value: String,
        placeholder: &str,
        workspace: Entity<Workspace>,
        apply: TextApply,
        cancel: impl Fn(&mut Workspace) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            value,
            placeholder: placeholder.to_string(),
            workspace,
            apply,
            cancel: std::rc::Rc::new(cancel),
        }
    }
}

impl gpui::RenderOnce for InlineRename {
    fn render(self, _window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        let workspace_cancel = self.workspace.clone();
        let cancel = self.cancel.clone();
        let cancel_id = SharedString::from(format!("{}-cancel", self.id));
        gpui::div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                TextInput::new(
                    self.id.clone(),
                    self.value.clone(),
                    &self.placeholder,
                    RENAME_WIDTH,
                    self.workspace.clone(),
                    self.apply.clone(),
                )
                .with_auto_focus(),
            )
            .child(
                gpui::div()
                    .id(cancel_id)
                    .px_1()
                    .cursor_pointer()
                    .text_color(theme::COLOR_TEXT_MUTED)
                    .child(icon(ICON_CLOSE, 11.0, theme::COLOR_TEXT_MUTED))
                    .on_click(move |_event, _window, cx| {
                        workspace_cancel.update(cx, |ws, cx| {
                            cancel(ws);
                            cx.notify();
                        });
                    }),
            )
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
                ws.music_config_changed();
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
