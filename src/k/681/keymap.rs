#![allow(dead_code)]
//! Matrix key-entry encoding/decoding and action tables.
//!
//! Entries are the 4-byte hardware codes stored per matrix slot.
//! The tables list the action codes the firmware accepts for each
//! family, with display names for pickers.

use super::layout::KEYS;
use super::protocol::{hid_usage_to_vk, vk_to_hid_usage};

/// One 4-byte matrix entry.
pub type KeyEntry = [u8; 4];

/// Picker action: action code, hardware entry, display name.
pub struct Action {
    pub code: u32,
    pub entry: KeyEntry,
    pub name: &'static str,
}

/// Mouse action table entry.
pub type MouseAction = Action;
/// Media action table entry.
pub type MediaAction = Action;
/// System command table entry.
pub type CommandAction = Action;

/// Mouse actions. Byte 1 of the entry behaves like a button number
/// (1 = left); byte 2 is a
/// click count on the double/triple-click entries.
pub const MOUSE_ACTIONS: &[MouseAction] = &[
    MouseAction {
        code: 0x11,
        entry: [0x01, 0x01, 0x01, 0x00],
        name: "Left button",
    },
    MouseAction {
        code: 0x12,
        entry: [0x01, 0x03, 0x01, 0x00],
        name: "Middle button",
    },
    MouseAction {
        code: 0x13,
        entry: [0x01, 0x02, 0x01, 0x00],
        name: "Right button",
    },
    MouseAction {
        code: 0x14,
        entry: [0x01, 0x04, 0x01, 0x00],
        name: "Back button",
    },
    MouseAction {
        code: 0x15,
        entry: [0x01, 0x05, 0x01, 0x00],
        name: "Forward button",
    },
    MouseAction {
        code: 0x16,
        entry: [0x01, 0x01, 0x02, 0x00],
        name: "Triple-click left",
    },
    MouseAction {
        code: 0x17,
        entry: [0x01, 0x01, 0x03, 0x32],
        name: "Left click (hold-repeat)",
    },
    MouseAction {
        code: 0x19,
        entry: [0x01, 0x08, 0x00, 0x00],
        name: "Scroll up",
    },
    MouseAction {
        code: 0x1a,
        entry: [0x01, 0x09, 0x00, 0x00],
        name: "Scroll down",
    },
    MouseAction {
        code: 0x1b,
        entry: [0x01, 0x07, 0xff, 0x32],
        name: "Tilt left",
    },
    MouseAction {
        code: 0x1c,
        entry: [0x01, 0x06, 0xff, 0x32],
        name: "Tilt right",
    },
    // Firmware-only cursor-move arms (byte1 10-13); codes continue
    // the sequence above 0x1c.
    MouseAction {
        code: 0x1d,
        entry: [0x01, 0x0a, 0xff, 0x32],
        name: "Move left",
    },
    MouseAction {
        code: 0x1e,
        entry: [0x01, 0x0b, 0xff, 0x32],
        name: "Move right",
    },
    MouseAction {
        code: 0x1f,
        entry: [0x01, 0x0c, 0xff, 0x32],
        name: "Move up",
    },
    MouseAction {
        code: 0x20,
        entry: [0x01, 0x0d, 0xff, 0x32],
        name: "Move down",
    },
];

/// Media actions. Entry bytes 2-3 are the big-endian HID consumer
/// usage; names follow the standard HID usage meanings.
pub const MEDIA_ACTIONS: &[MediaAction] = &[
    MediaAction {
        code: 0x21,
        entry: [0x02, 0x00, 0x01, 0x83],
        name: "Media player",
    },
    MediaAction {
        code: 0x22,
        entry: [0x02, 0x00, 0x00, 0xcd],
        name: "Play/Pause",
    },
    MediaAction {
        code: 0x23,
        entry: [0x02, 0x00, 0x00, 0xb7],
        name: "Stop",
    },
    MediaAction {
        code: 0x24,
        entry: [0x02, 0x00, 0x00, 0xb6],
        name: "Previous track",
    },
    MediaAction {
        code: 0x25,
        entry: [0x02, 0x00, 0x00, 0xb5],
        name: "Next track",
    },
    MediaAction {
        code: 0x26,
        entry: [0x02, 0x00, 0x00, 0xe9],
        name: "Volume up",
    },
    MediaAction {
        code: 0x27,
        entry: [0x02, 0x00, 0x00, 0xea],
        name: "Volume down",
    },
    MediaAction {
        code: 0x28,
        entry: [0x02, 0x00, 0x00, 0xe2],
        name: "Mute",
    },
    MediaAction {
        code: 0x29,
        entry: [0x02, 0x00, 0x00, 0x6f],
        name: "Brightness up",
    },
    MediaAction {
        code: 0x2a,
        entry: [0x02, 0x00, 0x00, 0x70],
        name: "Brightness down",
    },
    MediaAction {
        code: 0x30,
        entry: [0x02, 0x00, 0x01, 0x8a],
        name: "Email",
    },
    MediaAction {
        code: 0x31,
        entry: [0x02, 0x00, 0x01, 0x92],
        name: "Calculator",
    },
    MediaAction {
        code: 0x32,
        entry: [0x02, 0x00, 0x01, 0x94],
        name: "My computer",
    },
    MediaAction {
        code: 0x33,
        entry: [0x02, 0x00, 0x02, 0x21],
        name: "Consumer 0x0221",
    },
    MediaAction {
        code: 0x34,
        entry: [0x02, 0x00, 0x02, 0x23],
        name: "Home page",
    },
    MediaAction {
        code: 0x35,
        entry: [0x02, 0x00, 0x02, 0x24],
        name: "Search",
    },
    MediaAction {
        code: 0x36,
        entry: [0x02, 0x00, 0x02, 0x25],
        name: "Commands",
    },
    MediaAction {
        code: 0x37,
        entry: [0x02, 0x00, 0x02, 0x26],
        name: "History",
    },
    MediaAction {
        code: 0x38,
        entry: [0x02, 0x00, 0x02, 0x27],
        name: "Bookmarks",
    },
    MediaAction {
        code: 0x39,
        entry: [0x02, 0x00, 0x02, 0x2a],
        name: "Favorites",
    },
];

/// System commands. Entries with code 0 are written directly as
/// hardware entries (combo or firmware-command forms).
pub const COMMAND_ACTIONS: &[CommandAction] = &[
    CommandAction {
        code: 0x43,
        entry: [0x00, 0x01, 0x1d, 0x00],
        name: "Undo",
    },
    CommandAction {
        code: 0x48,
        entry: [0x00, 0x01, 0x16, 0x00],
        name: "Save",
    },
    CommandAction {
        code: 0x51,
        entry: [0x00, 0x04, 0x3d, 0x00],
        name: "Close window",
    },
    CommandAction {
        code: 0x52,
        entry: [0x00, 0x08, 0x0f, 0x00],
        name: "Lock computer",
    },
    CommandAction {
        code: 0x54,
        entry: [0x00, 0x08, 0x15, 0x00],
        name: "Run",
    },
    CommandAction {
        code: 0x55,
        entry: [0x00, 0x08, 0x07, 0x00],
        name: "Show desktop",
    },
    CommandAction {
        code: 0x56,
        entry: [0x00, 0x01, 0x2e, 0x00],
        name: "Zoom in",
    },
    CommandAction {
        code: 0x57,
        entry: [0x00, 0x01, 0x2d, 0x00],
        name: "Zoom out",
    },
    CommandAction {
        code: 0x5a,
        entry: [0x00, 0x05, 0x4c, 0x00],
        name: "Task manager",
    },
    CommandAction {
        code: 0x60,
        entry: [0x07, 0x00, 0x00, 0x00],
        name: "Command 0x60",
    },
    CommandAction {
        code: 0x61,
        entry: [0x07, 0x00, 0x00, 0x01],
        name: "Lock Win",
    },
    CommandAction {
        code: 0x62,
        entry: [0x07, 0x00, 0x00, 0x02],
        name: "Lock keyboard",
    },
    CommandAction {
        code: 0x63,
        entry: [0x07, 0x00, 0x00, 0x04],
        name: "Reset",
    },
    CommandAction {
        code: 0x64,
        entry: [0x10, 0x00, 0x00, 0x02],
        name: "Command 0x64",
    },
    CommandAction {
        code: 0x65,
        entry: [0x10, 0x00, 0x00, 0x04],
        name: "Command 0x65",
    },
    CommandAction {
        code: 0x66,
        entry: [0x05, 0x00, 0x00, 0x07],
        name: "Command 0x66",
    },
    CommandAction {
        code: 0x67,
        entry: [0x06, 0x00, 0x00, 0x07],
        name: "Command 0x67",
    },
    CommandAction {
        code: 0x68,
        entry: [0x07, 0x00, 0x00, 0x07],
        name: "Command 0x68",
    },
    CommandAction {
        code: 0x69,
        entry: [0x08, 0x00, 0x00, 0x07],
        name: "Command 0x69",
    },
    CommandAction {
        code: 0x6a,
        entry: [0x09, 0x00, 0x00, 0x07],
        name: "Command 0x6A",
    },
    CommandAction {
        code: 0x00,
        entry: [0x07, 0x00, 0x00, 0x0e],
        name: "Switch to Windows",
    },
    CommandAction {
        code: 0x00,
        entry: [0x07, 0x00, 0x00, 0x0f],
        name: "Switch to Mac",
    },
];

/// Empty entry (no assignment).
pub const EMPTY_ENTRY: KeyEntry = [0x00, 0x00, 0x00, 0x00];

/// Key or combo entry from VK codes: `[00, modifiers, hid(vk2), hid(vk1)]`.
/// A VK of 0 means no key in that slot. Returns `None` if a nonzero VK
/// has no HID conversion in the conversion table.
pub fn key_entry(modifiers: u8, vk1: u8, vk2: u8) -> Option<KeyEntry> {
    let hid = |vk: u8| -> Option<u8> {
        if vk == 0 {
            Some(0)
        } else {
            vk_to_hid_usage(vk)
        }
    };
    Some([0x00, modifiers, hid(vk2)?, hid(vk1)?])
}

/// Modifier-only entry (e.g. assigning LShift): mask byte, no usage.
pub fn modifier_entry(mask: u8) -> KeyEntry {
    [0x00, mask, 0x00, 0x00]
}

/// Macro reference entry: `[03, loop_subaction, loop_count, buffer_index]`.
/// Subaction 1 = fixed count (byte 2 = count), 2 = until any key,
/// 4 = until key released. Count 0 under subaction 1 loops indefinitely
/// in firmware (decrement-wrap quirk); clamp cycle counts to 1..=255.
pub fn macro_entry(subaction: u8, count: u8, id: u8) -> KeyEntry {
    [0x03, subaction, count, id]
}

/// FN-layer assignment entry: `[0D, variant, 00, 00]`.
pub fn fn_entry(variant: u8) -> KeyEntry {
    [0x0d, variant, 0x00, 0x00]
}

/// Raw entry from a stored dword: verbatim, or
/// byte-swapped when the stored form is swapped.
pub fn raw_entry(dword: u32, swapped: bool) -> KeyEntry {
    let value = if swapped { dword.swap_bytes() } else { dword };
    value.to_le_bytes()
}

/// Decoded matrix entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    /// No assignment.
    Empty,
    /// Keyboard key/combo by HID usages (0 = absent slot).
    Key {
        modifiers: u8,
        second: u8,
        first: u8,
    },
    /// Mouse action entry (type `0x01`).
    Mouse(KeyEntry),
    /// Media action by HID consumer usage (type `0x02`).
    Media(u16),
    /// Macro reference (type `0x03`): loop subaction, loop count, buffer index.
    Macro { kind: u8, count: u8, id: u8 },
    /// System/modified action entry (types `0x05`..`0x10`).
    Command(KeyEntry),
    /// FN-layer assignment (type `0x0D`).
    FnKey(u8),
    /// Anything else, preserved verbatim.
    Raw(KeyEntry),
}

/// Decode one matrix entry.
pub fn decode_entry(entry: &KeyEntry) -> KeyAction {
    match *entry {
        EMPTY_ENTRY => KeyAction::Empty,
        [0x00, modifiers, second, first] => KeyAction::Key {
            modifiers,
            second,
            first,
        },
        [0x01, ..] => KeyAction::Mouse(*entry),
        [0x02, _, hi, lo] => KeyAction::Media(u16::from_be_bytes([hi, lo])),
        [0x03, kind, count, id] => KeyAction::Macro { kind, count, id },
        [0x0d, variant, _, _] => KeyAction::FnKey(variant),
        [0x05 | 0x06 | 0x07 | 0x08 | 0x09 | 0x0e | 0x10, ..] => KeyAction::Command(*entry),
        _ => KeyAction::Raw(*entry),
    }
}

/// VK code for a HID usage in a decoded key entry, if convertible.
pub fn hid_to_vk(hid: u8) -> Option<u8> {
    hid_usage_to_vk(hid)
}

pub const LAYER_NAMES: [&str; 4] = ["Default", "FN1", "FN2", "Tap"];

/// Modifier bits in entry byte 1, in display order.
pub const MODIFIERS: [(&str, u8); 8] = [
    ("LCtrl", 0x01),
    ("LShift", 0x02),
    ("LAlt", 0x04),
    ("LWin", 0x08),
    ("RCtrl", 0x10),
    ("RShift", 0x20),
    ("RAlt", 0x40),
    ("RWin", 0x80),
];

/// VK codes that encode as modifier-only entries, not plain keys.
pub const MODIFIER_VKS: [u8; 8] = [0xA2, 0xA0, 0xA4, 0x5B, 0xA3, 0xA1, 0xA5, 0x5C];

/// Numpad VK choices with display labels (no physical keys on the board).
pub const NUMPAD_CHOICES: &[(&str, u8)] = &[
    ("Num0", 0x60),
    ("Num1", 0x61),
    ("Num2", 0x62),
    ("Num3", 0x63),
    ("Num4", 0x64),
    ("Num5", 0x65),
    ("Num6", 0x66),
    ("Num7", 0x67),
    ("Num8", 0x68),
    ("Num9", 0x69),
    ("NumLock", 0x90),
    ("Num/", 0x6F),
    ("Num*", 0x6A),
    ("Num-", 0x6D),
    ("Num+", 0x6B),
    ("Num.", 0x6E),
    ("NumEnter", 0xFD),
];

pub(crate) fn vk_name(vk: u8) -> String {
    if let Some(key) = KEYS.iter().find(|k| k.vk == vk) {
        return key.label.to_string();
    }
    if let Some((name, _)) = NUMPAD_CHOICES.iter().find(|(_, v)| *v == vk) {
        return name.to_string();
    }
    format!("VK 0x{vk:02X}")
}

/// Human-readable label for one matrix entry.
pub fn entry_label(entry: &KeyEntry) -> String {
    match decode_entry(entry) {
        KeyAction::Empty => "No assignment".to_string(),
        KeyAction::Key {
            modifiers,
            second,
            first,
        } => {
            let mut parts: Vec<String> = MODIFIERS
                .iter()
                .filter(|(_, bit)| modifiers & bit != 0)
                .map(|(name, _)| name.to_string())
                .collect();
            for hid in [second, first] {
                if hid != 0 {
                    match hid_to_vk(hid) {
                        Some(vk) => parts.push(vk_name(vk)),
                        None => parts.push(format!("HID 0x{hid:02X}")),
                    }
                }
            }
            if parts.is_empty() {
                "No assignment".to_string()
            } else {
                parts.join(" + ")
            }
        }
        KeyAction::Mouse(_) => {
            // Scroll/tilt entries repeat byte2+1 steps when byte3 == 0;
            // byte3 != 0 gates to a single step per activation.
            let steps = if entry[3] != 0 {
                1
            } else {
                entry[2] as u16 + 1
            };
            if entry[0] == 0x01 && (entry[1] == 0x08 || entry[1] == 0x09) {
                let name = if entry[1] == 0x08 {
                    "Scroll up"
                } else {
                    "Scroll down"
                };
                format!("{name} ×{steps}")
            } else if entry[0] == 0x01 && (entry[1] == 0x06 || entry[1] == 0x07) {
                let name = if entry[1] == 0x06 {
                    "Tilt right"
                } else {
                    "Tilt left"
                };
                format!("{name} ×{steps}")
            } else if entry[0] == 0x01 && (0x0a..=0x0d).contains(&entry[1]) {
                let name =
                    ["Move left", "Move right", "Move up", "Move down"][(entry[1] - 0x0a) as usize];
                format!("{name} \u{00d7}{steps}")
            } else if let Some(a) = MOUSE_ACTIONS.iter().find(|a| &a.entry == entry) {
                a.name.to_string()
            } else if entry[0] == 0x01 && (1..=5).contains(&entry[1]) {
                let name = ["", "Left", "Right", "Middle", "Back", "Forward"][entry[1] as usize];
                let clicks = if entry[3] != 0 || entry[2] <= 1 {
                    1
                } else {
                    entry[2] as u16 + 1
                };
                if clicks > 1 {
                    format!("{name} click ×{clicks}")
                } else {
                    format!("{name} click")
                }
            } else {
                "Mouse action".to_string()
            }
        }
        KeyAction::Media(usage) => MEDIA_ACTIONS
            .iter()
            .find(|a| &a.entry == entry)
            .map(|a| a.name.to_string())
            .unwrap_or_else(|| format!("Media 0x{usage:04X}")),
        KeyAction::Command(_) => COMMAND_ACTIONS
            .iter()
            .find(|a| &a.entry == entry)
            .map(|a| a.name.to_string())
            .unwrap_or_else(|| "Command".to_string()),
        KeyAction::Macro { kind, count, id } => match kind {
            1 => format!("Macro {id} ×{count}"),
            2 => format!("Macro {id} (until any key)"),
            4 => format!("Macro {id} (until released)"),
            _ => format!("Macro {id} (kind {kind})"),
        },
        KeyAction::FnKey(0) => "FN1 layer key".to_string(),
        KeyAction::FnKey(1) => "FN2 layer key".to_string(),
        KeyAction::FnKey(v) => format!("Layer key variant {v}"),
        KeyAction::Raw(_) => format!(
            "{:02X} {:02X} {:02X} {:02X}",
            entry[0], entry[1], entry[2], entry[3]
        ),
    }
}

type KeyGroups = Vec<(&'static str, Vec<(&'static str, u8)>)>;

pub fn key_groups() -> &'static KeyGroups {
    static GROUPS: std::sync::OnceLock<KeyGroups> = std::sync::OnceLock::new();
    GROUPS.get_or_init(build_key_groups)
}

fn build_key_groups() -> KeyGroups {
    let mut letters = Vec::new();
    let mut numbers = Vec::new();
    let mut function = Vec::new();
    let mut navigation = Vec::new();
    let mut symbols = Vec::new();
    for key in KEYS {
        if key.vk == 0 || key.vk == 0xFA || MODIFIER_VKS.contains(&key.vk) {
            continue;
        }
        let label = key.label;
        let is_fkey = label.len() > 1
            && label.starts_with('F')
            && label[1..].chars().all(|c| c.is_ascii_digit());
        if label == "Esc" || is_fkey {
            function.push((label, key.vk));
        } else if label.len() == 1
            && label
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic())
        {
            letters.push((label, key.vk));
        } else if label.len() == 1
            && label
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit() || c == '-' || c == '=')
        {
            numbers.push((label, key.vk));
        } else if matches!(
            label,
            "Tab"
                | "CapsLock"
                | "Space"
                | "Enter"
                | "Backspace"
                | "Insert"
                | "Delete"
                | "PgUp"
                | "PgDn"
                | "Up"
                | "Down"
                | "Left"
                | "Right"
        ) {
            navigation.push((label, key.vk));
        } else {
            symbols.push((label, key.vk));
        }
    }
    vec![
        ("Letters", letters),
        ("Numbers", numbers),
        ("Function", function),
        ("Navigation", navigation),
        ("Symbols", symbols),
        ("Numpad", NUMPAD_CHOICES.to_vec()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_key_entries_encode() {
        // VK_B=0x42, VK_C=0x43: A->B and A->C plain remaps.
        assert_eq!(key_entry(0, 0x42, 0), Some([0x00, 0x00, 0x00, 0x05]));
        assert_eq!(key_entry(0, 0x43, 0), Some([0x00, 0x00, 0x00, 0x06]));
        // Ctrl+C combo: LCtrl mask 0x01, VK_C -> HID 0x06 in byte 3.
        assert_eq!(key_entry(0x01, 0x43, 0), Some([0x00, 0x01, 0x00, 0x06]));
        // Unconvertible VK fails rather than writing a wrong usage.
        assert_eq!(key_entry(0, 0, 0x07), None);
    }

    #[test]
    fn table_entries_match_expected() {
        let mouse = |code| MOUSE_ACTIONS.iter().find(|a| a.code == code).unwrap().entry;
        let media = |code| MEDIA_ACTIONS.iter().find(|a| a.code == code).unwrap().entry;
        let command = |code| {
            COMMAND_ACTIONS
                .iter()
                .find(|a| a.code == code)
                .unwrap()
                .entry
        };
        assert_eq!(mouse(0x11), [0x01, 0x01, 0x01, 0x00]); // left button
        assert_eq!(media(0x22), [0x02, 0x00, 0x00, 0xcd]); // Play/Pause
        assert_eq!(command(0x61), [0x07, 0x00, 0x00, 0x01]); // Lock Win
        assert!(
            COMMAND_ACTIONS
                .iter()
                .any(|a| a.entry == [0x07, 0x00, 0x00, 0x0e])
        );
        assert!(
            COMMAND_ACTIONS
                .iter()
                .any(|a| a.entry == [0x07, 0x00, 0x00, 0x0f])
        );
    }

    #[test]
    fn factory_special_entries_encode() {
        // LShift factory entry is mask-only; FN at slot 59 is type 0x0D.
        assert_eq!(modifier_entry(0x02), [0x00, 0x02, 0x00, 0x00]);
        assert_eq!(fn_entry(0), [0x0d, 0x00, 0x00, 0x00]);
        assert_eq!(fn_entry(1), [0x0d, 0x01, 0x00, 0x00]);
        assert_eq!(decode_entry(&fn_entry(1)), KeyAction::FnKey(1));
        assert_eq!(
            decode_entry(&modifier_entry(0x02)),
            KeyAction::Key {
                modifiers: 0x02,
                second: 0,
                first: 0
            }
        );
        assert_eq!(decode_entry(&EMPTY_ENTRY), KeyAction::Empty);
        assert_eq!(
            decode_entry(&macro_entry(1, 8, 7)),
            KeyAction::Macro {
                kind: 1,
                count: 8,
                id: 7
            }
        );
        assert_eq!(
            decode_entry(&[0x02, 0x00, 0x00, 0xcd]),
            KeyAction::Media(0xcd)
        );
    }
}
