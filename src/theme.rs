//! Shared UI theme: colors and dimensions used across the app.
//!
//! Referencing these constants instead of literals keeps the palette in
//! one place and makes restyling a one-line change.

#![allow(dead_code)]

use gpui::Rgba;

/// Const-convert an RGB hex literal to a color (gpui's `rgb()` is not const).
const fn rgb_const(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

// Colors

/// Main window background.
pub const COLOR_BG: Rgba = rgb_const(0x101014);
/// Header bar background.
pub const COLOR_BG_HEADER: Rgba = rgb_const(0x18181c);
/// Sidebar background.
pub const COLOR_BG_SIDEBAR: Rgba = rgb_const(0x14141a);
/// Tab bar background.
pub const COLOR_BG_TABBAR: Rgba = rgb_const(0x16161a);
/// Inset areas (preview canvas, status box).
pub const COLOR_BG_INSET: Rgba = rgb_const(0x0a0a0f);
/// Raised surfaces: buttons and idle keys.
pub const COLOR_BG_RAISED: Rgba = rgb_const(0x2a2a3a);
/// Secondary raised surface (inactive devices/profiles).
pub const COLOR_BG_RAISED_ALT: Rgba = rgb_const(0x202030);
/// Selected/active button background.
pub const COLOR_BG_ACTIVE: Rgba = rgb_const(0x3a5a8a);
/// Destructive action background (stop, factory reset).
pub const COLOR_BG_DANGER: Rgba = rgb_const(0x5a2020);
/// Start action background.
pub const COLOR_BG_START: Rgba = rgb_const(0x20502a);

/// Default border color.
pub const COLOR_BORDER: Rgba = rgb_const(0x2a2a2e);
/// Border on raised elements (keys, knob).
pub const COLOR_BORDER_RAISED: Rgba = rgb_const(0x3a3a4a);
/// Knob border color.
pub const COLOR_BORDER_KNOB: Rgba = rgb_const(0x5a5a6a);

/// Primary text.
pub const COLOR_TEXT: Rgba = rgb_const(0xe0e0e0);
/// Secondary text (status output, idle key labels).
pub const COLOR_TEXT_DIM: Rgba = rgb_const(0xd0d0e0);
/// Faint text (inactive toggle buttons).
pub const COLOR_TEXT_FAINT: Rgba = rgb_const(0xc0c0d0);
/// Muted text (section labels, hints).
pub const COLOR_TEXT_MUTED: Rgba = rgb_const(0x808090);
/// Text on active/bright backgrounds.
pub const COLOR_TEXT_ACTIVE: Rgba = rgb_const(0xffffff);
/// Knob label color.
pub const COLOR_TEXT_KNOB: Rgba = rgb_const(0xf0f0f0);

/// Level meter: high band level.
pub const COLOR_LEVEL_HIGH: Rgba = rgb_const(0xd04040);
/// Level meter: mid band level.
pub const COLOR_LEVEL_MID: Rgba = rgb_const(0xd0a040);
/// Level meter: low band level.
pub const COLOR_LEVEL_LOW: Rgba = rgb_const(0x40a050);

// Dimensions (px)

/// Application window width.
pub const WINDOW_WIDTH: f32 = 1200.0;
/// Application window height.
pub const WINDOW_HEIGHT: f32 = 800.0;
/// Header bar height.
pub const HEADER_HEIGHT: f32 = 48.0;
/// Sidebar width.
pub const SIDEBAR_WIDTH: f32 = 220.0;
/// Stepper row label width.
pub const LABEL_WIDTH: f32 = 150.0;
/// Compact stepper label width (channel names like "Green").
pub const CHANNEL_LABEL_WIDTH: f32 = 48.0;
/// Dropdown field width.
pub const DROPDOWN_WIDTH: f32 = 420.0;
/// Dropdown list maximum height before scrolling.
pub const DROPDOWN_MAX_HEIGHT: f32 = 200.0;
/// Level meter bar width.
pub const LEVEL_BAR_WIDTH: f32 = 8.0;
/// Level meter height.
pub const LEVEL_METER_HEIGHT: f32 = 26.0;
/// Numeric up/down value box width.
pub const NUMERIC_VALUE_WIDTH: f32 = 96.0;
/// Numeric up/down control row height (value box and button column match).
pub const NUMERIC_ROW_HEIGHT: f32 = 36.0;
/// Small stepper button width.
pub const STEPPER_BUTTON_WIDTH: f32 = 28.0;
/// Small stepper button height (two buttons fill the numeric row).
pub const STEPPER_BUTTON_HEIGHT: f32 = (NUMERIC_ROW_HEIGHT - 4.0) / 2.0;

/// Named preset colors offered by the color panels.
pub const COLOR_PRESETS: [(&str, [u8; 3]); 7] = [
    ("Red", [255, 0, 0]),
    ("Green", [0, 255, 0]),
    ("Blue", [0, 0, 255]),
    ("Yellow", [255, 255, 0]),
    ("Magenta", [255, 0, 255]),
    ("Cyan", [0, 255, 255]),
    ("White", [255, 255, 255]),
];

/// Background for a toggle button in the given state.
pub fn button_bg(active: bool) -> Rgba {
    if active {
        COLOR_BG_ACTIVE
    } else {
        COLOR_BG_RAISED
    }
}

/// Text color for a toggle button in the given state.
pub fn button_text(active: bool) -> Rgba {
    if active {
        COLOR_TEXT_ACTIVE
    } else {
        COLOR_TEXT_DIM
    }
}

/// Color for a level meter bar at the given band level (`0..=100`).
pub fn level_color(level: u16) -> Rgba {
    if level >= 70 {
        COLOR_LEVEL_HIGH
    } else if level >= 40 {
        COLOR_LEVEL_MID
    } else {
        COLOR_LEVEL_LOW
    }
}
