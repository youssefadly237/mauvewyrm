//! Reflex Tap game panel: grid plus run controls and legend.

use crate::k::k681::ui::preview::KeyboardPreview;
use crate::reflex_game;
use crate::theme;
use crate::ui;
use crate::workspace::{GameRegionSel, Workspace};
use gpui::prelude::*;
use gpui::{Entity, IntoElement, SharedString, Styled, px};

pub(crate) struct ReflexPanelState {
    pub scale: f32,
    pub colors: Vec<u8>,
    pub active: bool,
    pub over: bool,
    pub score: u32,
    pub strikes: u32,
    pub combo: u32,
    pub best_combo: u32,
    pub best_score: u32,
    pub multiplier: f32,
    pub secs: u64,
    pub region_label: String,
    pub saved_custom: bool,
    pub region_open: bool,
    pub region_choices: Vec<(String, GameRegionSel)>,
    pub region_current: GameRegionSel,
    pub region_renaming: Option<String>,
    pub region_rename_seq: u64,
    pub toggle_bounds: std::rc::Rc<std::cell::RefCell<Option<gpui::Bounds<gpui::Pixels>>>>,
    pub warning: Option<String>,
}

fn rgb_of(color: [u8; 3]) -> gpui::Rgba {
    gpui::rgb(((color[0] as u32) << 16) | ((color[1] as u32) << 8) | color[2] as u32)
}

fn chip(
    id: &'static str,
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
                workspace.update(cx, |ws, cx| {
                    apply(ws);
                    cx.notify();
                });
            }
        })
}

fn legend_chip(color: [u8; 3], label: &str) -> impl IntoElement {
    gpui::div()
        .flex()
        .items_center()
        .gap_1()
        .child(
            gpui::div()
                .w(px(10.0))
                .h(px(10.0))
                .rounded_sm()
                .bg(rgb_of(color)),
        )
        .child(label.to_string())
}

pub(crate) fn reflex_panel(
    workspace: Entity<Workspace>,
    state: ReflexPanelState,
) -> impl IntoElement {
    let toggle = chip(
        "reflex-toggle",
        if state.active && !state.over {
            "Stop Reflex Tap".to_string()
        } else {
            "Start Reflex Tap".to_string()
        },
        state.active,
        workspace.clone(),
        |ws| ws.toggle_reflex_game(),
    );
    let mut dropdown = gpui::div()
        .w(px(theme::DROPDOWN_WIDTH))
        .flex()
        .flex_col()
        .gap_1()
        .on_children_prepainted({
            let bounds_slot = state.toggle_bounds.clone();
            move |bounds, _window, _cx| {
                if let Some(bounds) = bounds.first().copied() {
                    *bounds_slot.borrow_mut() = Some(bounds);
                }
            }
        })
        .child(ui::dropdown_button(
            "reflex-region-toggle".to_string(),
            state.region_label.clone(),
            state.region_open,
            workspace.clone(),
            |ws| {
                if ws.game_region_open {
                    ws.game_region_open = false;
                } else if ws
                    .game_region_closed_at
                    .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(500))
                {
                    ws.game_region_closed_at = None;
                } else {
                    ws.game_region_open = true;
                }
            },
        ));
    if state.region_open {
        let mut options = gpui::div()
            .id(SharedString::from("reflex-region-options"))
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .p_2()
            .rounded_sm()
            .bg(theme::COLOR_BG_SIDEBAR)
            .border_1()
            .border_color(theme::COLOR_BORDER)
            .max_h(px(theme::DROPDOWN_MAX_HEIGHT))
            .max_w(px(theme::DROPDOWN_WIDTH))
            .overflow_y_scroll();
        for (label, sel) in &state.region_choices {
            let selected = &state.region_current == sel;
            match sel {
                GameRegionSel::Saved(name) => {
                    let editing = state.region_renaming.as_deref() == Some(name.as_str());
                    let mut row = gpui::div()
                        .id(SharedString::from(format!("reflex-region-item-{name}")))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(theme::button_bg(selected))
                        .text_color(theme::button_text(selected))
                        .flex()
                        .items_center()
                        .gap_2();
                    if editing {
                        let old_name = name.clone();
                        row = row.child(ui::InlineRename::new(
                            format!("reflex-region-rename-{name}-{}", state.region_rename_seq),
                            name.clone(),
                            "Region name",
                            workspace.clone(),
                            std::rc::Rc::new(move |ws: &mut Workspace, value: String| {
                                ws.rename_game_region(&old_name, value);
                            }) as ui::TextApply,
                            |ws: &mut Workspace| ws.game_region_renaming = None,
                        ));
                    } else {
                        row = row
                            .child(
                                gpui::div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .overflow_hidden()
                                    .child(name.clone()),
                            )
                            .tooltip(move |_window, cx| {
                                cx.new(|_| ui::HintTooltip::text("Double-click to rename"))
                                    .into()
                            });
                    }
                    let ws_row = workspace.clone();
                    let name_click = name.clone();
                    let sel_click = sel.clone();
                    options = options.child(row.on_click(move |_event, _window, cx| {
                        ws_row.update(cx, |ws, cx| {
                            if !editing {
                                let now = std::time::Instant::now();
                                let is_double =
                                    ws.game_region_last_click.as_ref().is_some_and(|(n, t)| {
                                        n == &name_click
                                            && now.duration_since(*t)
                                                < std::time::Duration::from_millis(500)
                                    });
                                if is_double {
                                    ws.game_region_renaming = Some(name_click.clone());
                                    ws.game_region_rename_seq += 1;
                                    ws.game_region_last_click = None;
                                } else {
                                    // Select without closing, so a rapid
                                    // second click can rename.
                                    if !ws.reflex_game.is_active() {
                                        ws.game_region_sel = sel_click.clone();
                                    }
                                    ws.game_region_last_click = Some((name_click.clone(), now));
                                }
                            }
                            cx.notify();
                        });
                    }));
                }
                _ => {
                    let sel_click = sel.clone();
                    options = options.child(ui::button(
                        format!("reflex-region-opt-{label}"),
                        label.clone(),
                        selected,
                        workspace.clone(),
                        move |ws| ws.set_game_region(sel_click.clone()),
                    ));
                }
            }
        }
        let options = options.on_mouse_down_out({
            let workspace = workspace.clone();
            move |_event, _window, cx| {
                workspace.update(cx, |ws, cx| {
                    if ws.game_region_open {
                        ws.game_region_open = false;
                        ws.game_region_closed_at = Some(std::time::Instant::now());
                        cx.notify();
                    }
                });
            }
        });
        // Float below the toggle without pushing the layout around.
        let toggle_bounds = *state.toggle_bounds.borrow();
        let anchored_menu = match toggle_bounds {
            Some(bounds) => gpui::anchored()
                .anchor(gpui::Anchor::TopLeft)
                .attach(bounds, gpui::Anchor::BottomLeft)
                .offset(gpui::point(px(0.), px(4.))),
            None => gpui::anchored()
                .anchor(gpui::Anchor::TopLeft)
                .offset(gpui::point(px(0.), px(30.))),
        };
        dropdown = dropdown.child(
            gpui::deferred(
                anchored_menu
                    .snap_to_window_with_margin(px(8.))
                    .child(options),
            )
            .with_priority(1),
        );
    }
    let save = chip(
        "reflex-save-region",
        "Save region".to_string(),
        false,
        workspace.clone(),
        |ws| ws.save_game_region(),
    );
    let delete = state.saved_custom.then(|| {
        chip(
            "reflex-delete-region",
            "Delete region".to_string(),
            false,
            workspace.clone(),
            |ws| ws.delete_game_region(),
        )
        .into_any_element()
    });
    let stats = if state.active || state.over {
        let mut text = format!(
            "Score {} · Strikes {}/5 · Combo x{} · {}s",
            state.score, state.strikes, state.combo, state.secs
        );
        if state.over {
            text.push_str(&format!(" (game over, best combo x{})", state.best_combo));
        } else if state.best_score > state.score {
            text.push_str(&format!(" · Best {}", state.best_score));
        }
        if state.multiplier > 1.01 {
            text.push_str(&format!(" · Field x{:.2}", state.multiplier));
        }
        text
    } else if state.best_score > 0 {
        format!(
            "Best score: {} (best combo x{}).",
            state.best_score, state.best_combo
        )
    } else {
        String::new()
    };
    let legend = gpui::div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_center()
        .gap_2()
        .child(legend_chip(reflex_game::TARGET_COLOR, "Tap"))
        .child(legend_chip(reflex_game::DECOY_COLOR, "Skip"))
        .child(legend_chip(reflex_game::BONUS_COLOR, "Bonus"));
    let big_score = (state.active || state.over).then(|| {
        gpui::div()
            .w_full()
            .flex()
            .justify_center()
            .child(
                gpui::div()
                    .text_size(px(36.0))
                    .text_color(theme::COLOR_TEXT_ACTIVE)
                    .child(state.score.to_string()),
            )
            .into_any_element()
    });
    let warning = state.warning.as_ref().map(|warning| {
        gpui::div()
            .text_color(theme::COLOR_LEVEL_MID)
            .child(warning.clone())
            .into_any_element()
    });

    let header = gpui::div()
        .w_full()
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
                .child(gpui::div().text_xl().child("Reflex Tap"))
                .child(
                    gpui::div()
                        .text_sm()
                        .text_color(theme::COLOR_TEXT_MUTED)
                        .child(
                            "Tap keys as they light green before they fade; skip the red \
                             ones. Click keys to mark a custom region. Five misses end the run.",
                        ),
                ),
        )
        .child(
            gpui::div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(toggle)
                .child(dropdown)
                .child(save)
                .children(delete),
        );

    let mut column = gpui::div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(header)
        .child(
            gpui::div()
                .w_full()
                .flex()
                .justify_center()
                .child(KeyboardPreview {
                    scale: state.scale,
                    colors: state.colors,
                    workspace: Some(workspace),
                }),
        );
    if let Some(score_el) = big_score {
        column = column.child(score_el);
    }
    column = column.child(
        gpui::div()
            .w_full()
            .flex()
            .justify_center()
            .child(gpui::div().flex_1().min_w(px(0.)).child(stats)),
    );
    column = column.child(legend);
    if let Some(warning_el) = warning {
        column = column.child(warning_el);
    }
    column
}
