#![allow(dead_code)]
//! Exact K681 key geometry parsed from KB.ini.

#[derive(Debug, Clone, Copy)]
pub struct KeySpec {
    pub label: &'static str,
    /// Matrix slot / `0x06` color-group offset (0..=95).
    pub slot: u8,
    /// Default virtual-key code (factory assignment; 0 for the knob).
    pub vk: u8,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const SCALE: f32 = 1.0;

pub const KEYS: &[KeySpec] = &[
    KeySpec {
        label: "Esc",
        slot: 0,
        vk: 27,
        x: 29.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F1",
        slot: 12,
        vk: 112,
        x: 104.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F2",
        slot: 18,
        vk: 113,
        x: 141.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F3",
        slot: 24,
        vk: 114,
        x: 178.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F4",
        slot: 30,
        vk: 115,
        x: 215.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F5",
        slot: 36,
        vk: 116,
        x: 271.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F6",
        slot: 42,
        vk: 117,
        x: 308.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F7",
        slot: 48,
        vk: 118,
        x: 346.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F8",
        slot: 54,
        vk: 119,
        x: 383.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F9",
        slot: 60,
        vk: 120,
        x: 439.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F10",
        slot: 66,
        vk: 121,
        x: 476.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F11",
        slot: 72,
        vk: 122,
        x: 513.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F12",
        slot: 78,
        vk: 123,
        x: 550.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "`",
        slot: 1,
        vk: 192,
        x: 29.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "1",
        slot: 7,
        vk: 49,
        x: 66.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "2",
        slot: 13,
        vk: 50,
        x: 104.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "3",
        slot: 19,
        vk: 51,
        x: 141.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "4",
        slot: 25,
        vk: 52,
        x: 178.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "5",
        slot: 31,
        vk: 53,
        x: 215.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "6",
        slot: 37,
        vk: 54,
        x: 253.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "7",
        slot: 43,
        vk: 55,
        x: 289.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "8",
        slot: 49,
        vk: 56,
        x: 326.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "9",
        slot: 55,
        vk: 57,
        x: 364.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "0",
        slot: 61,
        vk: 48,
        x: 401.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "-",
        slot: 67,
        vk: 189,
        x: 438.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "=",
        slot: 73,
        vk: 187,
        x: 476.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Backspace",
        slot: 79,
        vk: 8,
        x: 513.0,
        y: 70.0,
        w: 62.0,
        h: 26.0,
    },
    KeySpec {
        label: "Insert",
        slot: 91,
        vk: 45,
        x: 603.0,
        y: 70.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "Tab",
        slot: 2,
        vk: 9,
        x: 28.0,
        y: 108.0,
        w: 46.0,
        h: 26.0,
    },
    KeySpec {
        label: "Q",
        slot: 8,
        vk: 81,
        x: 85.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "W",
        slot: 14,
        vk: 87,
        x: 121.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "E",
        slot: 20,
        vk: 69,
        x: 159.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "R",
        slot: 26,
        vk: 82,
        x: 197.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "T",
        slot: 32,
        vk: 84,
        x: 234.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Y",
        slot: 38,
        vk: 89,
        x: 271.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "U",
        slot: 44,
        vk: 85,
        x: 308.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "I",
        slot: 50,
        vk: 73,
        x: 346.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "O",
        slot: 56,
        vk: 79,
        x: 383.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "P",
        slot: 62,
        vk: 80,
        x: 420.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "[",
        slot: 68,
        vk: 219,
        x: 457.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "]",
        slot: 74,
        vk: 221,
        x: 495.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "\\",
        slot: 80,
        vk: 220,
        x: 531.0,
        y: 107.0,
        w: 45.0,
        h: 26.0,
    },
    KeySpec {
        label: "Delete",
        slot: 92,
        vk: 46,
        x: 603.0,
        y: 108.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "CapsLock",
        slot: 3,
        vk: 20,
        x: 28.0,
        y: 145.0,
        w: 53.0,
        h: 26.0,
    },
    KeySpec {
        label: "A",
        slot: 9,
        vk: 65,
        x: 94.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "S",
        slot: 15,
        vk: 83,
        x: 132.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "D",
        slot: 21,
        vk: 68,
        x: 169.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F",
        slot: 27,
        vk: 70,
        x: 206.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "G",
        slot: 33,
        vk: 71,
        x: 243.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "H",
        slot: 39,
        vk: 72,
        x: 280.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "J",
        slot: 45,
        vk: 74,
        x: 317.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "K",
        slot: 51,
        vk: 75,
        x: 354.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "L",
        slot: 57,
        vk: 76,
        x: 391.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: ";",
        slot: 63,
        vk: 186,
        x: 429.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "'",
        slot: 69,
        vk: 222,
        x: 466.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Enter",
        slot: 81,
        vk: 13,
        x: 504.0,
        y: 145.0,
        w: 71.0,
        h: 26.0,
    },
    KeySpec {
        label: "PgUp",
        slot: 93,
        vk: 33,
        x: 603.0,
        y: 145.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "LShift",
        slot: 4,
        vk: 160,
        x: 28.0,
        y: 182.0,
        w: 72.0,
        h: 26.0,
    },
    KeySpec {
        label: "Z",
        slot: 10,
        vk: 90,
        x: 113.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "X",
        slot: 16,
        vk: 88,
        x: 150.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "C",
        slot: 22,
        vk: 67,
        x: 187.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "V",
        slot: 28,
        vk: 86,
        x: 224.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "B",
        slot: 34,
        vk: 66,
        x: 261.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "N",
        slot: 40,
        vk: 78,
        x: 299.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "M",
        slot: 46,
        vk: 77,
        x: 336.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: ",",
        slot: 52,
        vk: 188,
        x: 374.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: ".",
        slot: 58,
        vk: 190,
        x: 410.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "/",
        slot: 64,
        vk: 191,
        x: 448.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "RShift",
        slot: 82,
        vk: 161,
        x: 484.0,
        y: 182.0,
        w: 52.0,
        h: 26.0,
    },
    KeySpec {
        label: "Up",
        slot: 88,
        vk: 38,
        x: 558.0,
        y: 188.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "PgDn",
        slot: 94,
        vk: 34,
        x: 603.0,
        y: 182.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "LCtrl",
        slot: 5,
        vk: 162,
        x: 29.0,
        y: 218.0,
        w: 35.0,
        h: 26.0,
    },
    KeySpec {
        label: "LWin",
        slot: 11,
        vk: 91,
        x: 75.0,
        y: 218.0,
        w: 35.0,
        h: 26.0,
    },
    KeySpec {
        label: "LAlt",
        slot: 17,
        vk: 164,
        x: 122.0,
        y: 218.0,
        w: 35.0,
        h: 26.0,
    },
    KeySpec {
        label: "Space",
        slot: 35,
        vk: 32,
        x: 168.0,
        y: 219.0,
        w: 220.0,
        h: 26.0,
    },
    KeySpec {
        label: "RAlt",
        slot: 53,
        vk: 165,
        x: 401.0,
        y: 218.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "FN",
        slot: 59,
        vk: 250,
        x: 438.0,
        y: 218.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Left",
        slot: 83,
        vk: 37,
        x: 521.0,
        y: 225.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Down",
        slot: 89,
        vk: 40,
        x: 558.0,
        y: 225.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Right",
        slot: 95,
        vk: 39,
        x: 595.0,
        y: 226.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "RCtrl",
        slot: 65,
        vk: 163,
        x: 476.0,
        y: 219.0,
        w: 24.0,
        h: 26.0,
    },
];

/// Matrix slot of the volume knob (KB.ini `K82`, type 9).
pub const KNOB_SLOT: u8 = 90;

/// The volume knob is not part of the 81-key grid.
/// It still owns [`KNOB_SLOT`].
pub const KNOB: KeySpec = KeySpec {
    label: "Knob",
    slot: KNOB_SLOT,
    vk: 0,
    x: 599.5,
    y: 24.0,
    w: 32.0,
    h: 32.0,
};

pub const CANVAS_W: f32 = 648.0;
pub const CANVAS_H: f32 = 272.0;

/// Physical matrix positions with no switch behind them (14 of 96).
pub const EMPTY_SLOTS: &[u8] = &[6, 23, 29, 41, 47, 70, 71, 75, 76, 77, 84, 85, 86, 87];

pub fn key_for_slot(slot: u8) -> Option<&'static KeySpec> {
    KEYS.iter().find(|key| key.slot == slot)
}

#[cfg(test)]
mod tests {
    use super::super::protocol::KEY_SLOT_COUNT;
    use super::{EMPTY_SLOTS, KEYS, KNOB, KNOB_SLOT, key_for_slot};
    use std::collections::HashSet;

    #[test]
    fn keyboard_has_eighty_one_keys() {
        assert_eq!(KEYS.len(), 81);
    }

    #[test]
    fn every_key_is_non_empty() {
        for key in KEYS {
            assert!(!key.label.is_empty());
            assert!(key.w > 0.0);
            assert!(key.h > 0.0);
        }
    }

    #[test]
    fn keys_do_not_overlap() {
        for (i, a) in KEYS.iter().enumerate() {
            for (j, b) in KEYS.iter().enumerate() {
                if i < j {
                    let overlap = a.x < (b.x + b.w)
                        && b.x < (a.x + a.w)
                        && a.y < (b.y + b.h)
                        && b.y < (a.y + a.h);
                    assert!(!overlap, "overlap between {} and {}", a.label, b.label);
                }
            }
        }
    }

    #[test]
    fn every_slot_is_unique_and_on_the_grid() {
        let mut seen = HashSet::new();
        for key in KEYS {
            assert!(
                key.slot < KEY_SLOT_COUNT,
                "{} has slot {}",
                key.label,
                key.slot
            );
            assert!(seen.insert(key.slot), "duplicate slot {}", key.slot);
        }
        assert!(seen.insert(KNOB.slot), "knob collides with a key");
        assert_eq!(seen.len(), KEYS.len() + 1);
    }

    #[test]
    fn empty_slots_are_really_empty() {
        assert_eq!(EMPTY_SLOTS.len(), 14);
        assert_eq!(
            EMPTY_SLOTS.len() + KEYS.len() + 1,
            usize::from(KEY_SLOT_COUNT)
        );
        for slot in EMPTY_SLOTS {
            assert!(key_for_slot(*slot).is_none(), "slot {slot} has a key");
        }
        assert!(key_for_slot(KNOB_SLOT).is_none());
    }
}
