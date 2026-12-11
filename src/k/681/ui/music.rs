//! Music mode panel: streamed visualization settings and playback.

use crate::k::k681::music::engine::{MODE_NAMES, gain_value};
use crate::k::k681::music::{
    BAND_COUNT, GAIN_MAX_INDEX, SMOOTHNESS_MAX, SMOOTHNESS_MIN, SinkInfo, list_output_sinks,
};
use crate::theme;
use crate::ui;
use crate::workspace::Workspace;
use gpui::prelude::*;
use gpui::{Entity, IntoElement, SharedString, Styled, px};

#[derive(Clone)]
pub(crate) struct MusicPanelState {
    pub(crate) mode: u8,
    pub(crate) gain_index: u8,
    pub(crate) smoothness: u8,
    pub(crate) color: [u8; 3],
    pub(crate) colorful: bool,
    pub(crate) sink: Option<String>,
    pub(crate) sink_open: bool,
    pub(crate) sink_toggle_bounds:
        std::rc::Rc<std::cell::RefCell<Option<gpui::Bounds<gpui::Pixels>>>>,
    pub(crate) running: bool,
    pub(crate) levels: [u16; BAND_COUNT],
}

pub(crate) fn music_panel(
    workspace: Entity<Workspace>,
    state: MusicPanelState,
) -> impl IntoElement {
    let running = state.running;

    // Playback group: start/stop, output sink picker, level meter.
    let start_button = gpui::div()
        .id(SharedString::from("music-toggle"))
        .px_4()
        .py_2()
        .rounded_sm()
        .cursor_pointer()
        .bg(if running {
            theme::COLOR_BG_DANGER
        } else {
            theme::COLOR_BG_START
        })
        .text_color(theme::COLOR_TEXT_ACTIVE)
        .child(if running { "Stop" } else { "Start" })
        .on_click({
            let workspace = workspace.clone();
            move |_event, _window, cx| {
                workspace.update(cx, |ws, cx| {
                    if ws.music_streamer.as_ref().is_some_and(|s| s.is_running()) {
                        ws.stop_music();
                    } else {
                        ws.music_streamer = None;
                        ws.start_music();
                    }
                    cx.notify();
                });
            }
        });

    let sinks = list_output_sinks();
    let sink_label = |sink: &SinkInfo| {
        if sink.description.is_empty() {
            sink.name.clone()
        } else if sink.is_default {
            format!("{} (default)", sink.description)
        } else {
            sink.description.clone()
        }
    };
    let default_label = sinks
        .iter()
        .find(|s| s.is_default)
        .map(&sink_label)
        .unwrap_or_else(|| "system default".to_string());
    let current_label = match &state.sink {
        None => format!("Default sink ({default_label})"),
        Some(name) => sinks
            .iter()
            .find(|s| &s.name == name)
            .map(&sink_label)
            .unwrap_or_else(|| name.clone()),
    };
    let mut sink_dropdown = gpui::div()
        .w_full()
        .max_w(px(theme::DROPDOWN_WIDTH))
        .on_children_prepainted({
            let bounds_slot = state.sink_toggle_bounds.clone();
            move |bounds, _window, _cx| {
                if let Some(bounds) = bounds.first().copied() {
                    *bounds_slot.borrow_mut() = Some(bounds);
                }
            }
        })
        .child(ui::dropdown_button(
            "music-sink-toggle".to_string(),
            current_label,
            state.sink_open,
            workspace.clone(),
            |ws| {
                if ws.music_sink_open {
                    ws.music_sink_open = false;
                } else if ws
                    .music_sink_closed_at
                    .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(500))
                {
                    // The menu's outside-click handler just closed it on
                    // this same press; swallow the toggle click.
                    ws.music_sink_closed_at = None;
                } else {
                    ws.music_sink_open = true;
                }
            },
        ));
    if state.sink_open {
        let mut options = gpui::div()
            .id(SharedString::from("music-sink-options"))
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .max_w(px(theme::DROPDOWN_WIDTH))
            .p_2()
            .rounded_sm()
            .bg(theme::COLOR_BG_SIDEBAR)
            .border_1()
            .border_color(theme::COLOR_BORDER)
            .max_h(px(theme::DROPDOWN_MAX_HEIGHT))
            .overflow_y_scroll();
        options = options.child(ui::button(
            "music-sink-default".to_string(),
            format!("Default sink ({default_label})"),
            state.sink.is_none(),
            workspace.clone(),
            |ws| {
                ws.music_sink = None;
                ws.music_sink_open = false;
            },
        ));
        for (index, sink) in sinks.into_iter().enumerate() {
            let selected = state.sink.as_deref() == Some(sink.name.as_str());
            let label = sink_label(&sink);
            let sink_name = sink.name.clone();
            options = options.child(ui::button(
                format!("music-sink-{index}"),
                label,
                selected,
                workspace.clone(),
                move |ws| {
                    ws.music_sink = Some(sink_name.clone());
                    ws.music_sink_open = false;
                },
            ));
        }
        let options = options.on_mouse_down_out({
            let workspace = workspace.clone();
            move |_event, _window, cx| {
                workspace.update(cx, |ws, cx| {
                    if ws.music_sink_open {
                        ws.music_sink_open = false;
                        ws.music_sink_closed_at = Some(std::time::Instant::now());
                        cx.notify();
                    }
                });
            }
        });
        // Float below the toggle: menu top-left on the toggle's
        // bottom-left corner (+4px gap), flipping above if it
        // does not fit in the window.
        let toggle_bounds = *state.sink_toggle_bounds.borrow();
        let anchored_menu = match toggle_bounds {
            Some(bounds) => gpui::anchored()
                .anchor(gpui::Anchor::TopLeft)
                .attach(bounds, gpui::Anchor::BottomLeft)
                .offset(gpui::point(px(0.), px(4.))),
            None => gpui::anchored()
                .anchor(gpui::Anchor::TopLeft)
                .offset(gpui::point(px(0.), px(30.))),
        };
        sink_dropdown = sink_dropdown.child(
            gpui::deferred(
                anchored_menu
                    .snap_to_window_with_margin(px(8.))
                    .child(options),
            )
            .with_priority(1),
        );
    }

    // Always-visible status line and level meter (grayed while idle) so
    // starting/stopping never shifts the layout.
    let hint = gpui::div()
        .h(px(20.))
        .flex()
        .items_center()
        .text_sm()
        .text_color(theme::COLOR_TEXT_MUTED)
        .child(if running {
            "Streaming. Mode/gain/smoothness/color apply immediately; sink applies on restart."
        } else {
            "Idle - press Start to stream."
        });

    let mut meter = gpui::div()
        .flex()
        .items_end()
        .gap_1()
        .h(px(theme::LEVEL_METER_HEIGHT));
    for &level in &state.levels {
        meter = meter.child(
            gpui::div()
                .w(px(theme::LEVEL_BAR_WIDTH))
                .h(px(2.0 + level.min(100) as f32 * 0.22))
                .bg(if running {
                    theme::level_color(level)
                } else {
                    theme::COLOR_BORDER_RAISED
                }),
        );
    }
    let meter_row = gpui::div()
        .flex()
        .items_end()
        .gap_2()
        .child(
            gpui::div()
                .h(px(theme::LEVEL_METER_HEIGHT))
                .flex()
                .items_end()
                .child(ui::section_label("Output levels")),
        )
        .child(meter);

    let playback = gpui::div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            gpui::div()
                .flex()
                .items_start()
                .gap_3()
                .child(start_button)
                .child(
                    gpui::div()
                        .pt(px(4.))
                        .child(ui::section_label("Output sink")),
                )
                .child(sink_dropdown),
        )
        .child(hint)
        .child(meter_row);
    let playback_group = ui::group("Playback", playback);

    // Effect group: mode, then audio response (gain/smoothness).
    let mut mode_row = gpui::div().flex().flex_wrap().gap_2();
    for (index, name) in MODE_NAMES.iter().enumerate() {
        let idx = index as u8;
        mode_row = mode_row.child(ui::button(
            format!("music-mode-{index}"),
            name.to_string(),
            state.mode == idx,
            workspace.clone(),
            move |ws| ws.music_mode = idx,
        ));
    }
    let effect = gpui::div()
        .flex()
        .flex_col()
        .gap_2()
        .child(ui::section_label("Mode"))
        .child(mode_row)
        .child(ui::numeric_stepper(ui::NumericStepperParams {
            id: "music-gain",
            label: "Gain (0.5-2.0x)",
            value: format!("{:.1}x", gain_value(state.gain_index)),
            workspace: workspace.clone(),
            label_width: theme::LABEL_WIDTH,
            input: None,
            dec: std::rc::Rc::new(|ws: &mut Workspace| {
                ws.music_gain_index = ws.music_gain_index.saturating_sub(1)
            }) as ui::StepApply,
            inc: std::rc::Rc::new(|ws: &mut Workspace| {
                ws.music_gain_index = ws
                    .music_gain_index
                    .min(GAIN_MAX_INDEX - 1)
                    .saturating_add(1)
            }) as ui::StepApply,
        }))
        .child(ui::numeric_stepper(ui::NumericStepperParams {
            id: "music-smoothness",
            label: &format!("Smoothness ({SMOOTHNESS_MIN}-{SMOOTHNESS_MAX})"),
            value: format!("{}", state.smoothness),
            workspace: workspace.clone(),
            label_width: theme::LABEL_WIDTH,
            input: Some((
                state.smoothness,
                SMOOTHNESS_MAX,
                std::rc::Rc::new(|ws: &mut Workspace, v: u8| {
                    ws.music_smoothness = v.clamp(SMOOTHNESS_MIN, SMOOTHNESS_MAX);
                }) as ui::NumericApply,
            )),
            dec: std::rc::Rc::new(|ws: &mut Workspace| {
                ws.music_smoothness = ws.music_smoothness.saturating_sub(1).max(SMOOTHNESS_MIN)
            }) as ui::StepApply,
            inc: std::rc::Rc::new(|ws: &mut Workspace| {
                ws.music_smoothness = ws
                    .music_smoothness
                    .min(SMOOTHNESS_MAX - 1)
                    .saturating_add(1)
            }) as ui::StepApply,
        }));
    let effect_group = ui::group("Effect", effect);

    // Color group: presets + Colorful chip, then custom RGB channels.

    let dimmed = if state.colorful { 0.45 } else { 1.0 };
    let mut preset_row = gpui::div().flex().flex_wrap().gap_2().opacity(dimmed);
    for (name, color) in theme::COLOR_PRESETS {
        preset_row = preset_row.child(ui::button(
            format!("music-color-{name}"),
            name.to_string(),
            !state.colorful && state.color == color,
            workspace.clone(),
            move |ws| {
                ws.music_color = color;
                ws.music_colorful = false;
            },
        ));
    }
    let base_row = gpui::div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(ui::section_label("Base color"))
        .child(preset_row)
        .child(ui::button(
            "music-colorful".to_string(),
            "Colorful".to_string(),
            state.colorful,
            workspace.clone(),
            |ws| ws.music_colorful = !ws.music_colorful,
        ));

    let mut custom_row = gpui::div().flex().items_center().gap_4().opacity(dimmed);
    for (ch, name) in [(0usize, "R"), (1, "G"), (2, "B")] {
        let value = state.color[ch];
        custom_row = custom_row.child(ui::numeric_stepper(ui::NumericStepperParams {
            id: &format!("music-ch-{name}"),
            label: name,
            value: format!("{value}"),
            workspace: workspace.clone(),
            label_width: theme::CHANNEL_LABEL_WIDTH,
            input: Some((
                value,
                255,
                std::rc::Rc::new(move |ws: &mut Workspace, v: u8| {
                    ws.music_color[ch] = v;
                    ws.music_colorful = false;
                }) as ui::NumericApply,
            )),
            dec: std::rc::Rc::new(move |ws: &mut Workspace| {
                ws.music_color[ch] = ws.music_color[ch].saturating_sub(1);
                ws.music_colorful = false;
            }) as ui::StepApply,
            inc: std::rc::Rc::new(move |ws: &mut Workspace| {
                ws.music_color[ch] = ws.music_color[ch].saturating_add(1);
                ws.music_colorful = false;
            }) as ui::StepApply,
        }));
    }

    let color = gpui::div()
        .flex()
        .flex_col()
        .gap_2()
        .child(base_row)
        .child(custom_row);
    let color_group = ui::group("Color", color);

    gpui::div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            gpui::div()
                .flex()
                .flex_col()
                .gap_1()
                .child(gpui::div().text_xl().child("Music"))
                .child(
                    gpui::div()
                        .text_sm()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child("Colors are computed from the output sink audio and streamed to the keyboard."),
                ),
        )
        .child(playback_group)
        .child(effect_group)
        .child(color_group)
}
