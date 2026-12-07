#![allow(dead_code)]
//! Exact K681 key geometry parsed from KB.ini.

#[derive(Debug, Clone, Copy)]
pub struct KeySpec {
    pub label: &'static str,
    /// Matrix slot / `0x06` colour-group offset (0..=95).
    pub slot: u8,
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
        x: 29.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F1",
        slot: 12,
        x: 104.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F2",
        slot: 18,
        x: 141.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F3",
        slot: 24,
        x: 178.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F4",
        slot: 30,
        x: 215.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F5",
        slot: 36,
        x: 271.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F6",
        slot: 42,
        x: 308.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F7",
        slot: 48,
        x: 346.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F8",
        slot: 54,
        x: 383.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F9",
        slot: 60,
        x: 439.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F10",
        slot: 66,
        x: 476.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F11",
        slot: 72,
        x: 513.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F12",
        slot: 78,
        x: 550.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "`",
        slot: 1,
        x: 29.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "1",
        slot: 7,
        x: 66.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "2",
        slot: 13,
        x: 104.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "3",
        slot: 19,
        x: 141.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "4",
        slot: 25,
        x: 178.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "5",
        slot: 31,
        x: 215.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "6",
        slot: 37,
        x: 253.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "7",
        slot: 43,
        x: 289.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "8",
        slot: 49,
        x: 326.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "9",
        slot: 55,
        x: 364.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "0",
        slot: 61,
        x: 401.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "-",
        slot: 67,
        x: 438.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "=",
        slot: 73,
        x: 476.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Backspace",
        slot: 79,
        x: 513.0,
        y: 70.0,
        w: 62.0,
        h: 26.0,
    },
    KeySpec {
        label: "Insert",
        slot: 91,
        x: 603.0,
        y: 70.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "Tab",
        slot: 2,
        x: 28.0,
        y: 108.0,
        w: 46.0,
        h: 26.0,
    },
    KeySpec {
        label: "Q",
        slot: 8,
        x: 85.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "W",
        slot: 14,
        x: 121.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "E",
        slot: 20,
        x: 159.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "R",
        slot: 26,
        x: 197.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "T",
        slot: 32,
        x: 234.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Y",
        slot: 38,
        x: 271.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "U",
        slot: 44,
        x: 308.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "I",
        slot: 50,
        x: 346.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "O",
        slot: 56,
        x: 383.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "P",
        slot: 62,
        x: 420.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "[",
        slot: 68,
        x: 457.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "]",
        slot: 74,
        x: 495.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "\\",
        slot: 80,
        x: 531.0,
        y: 107.0,
        w: 45.0,
        h: 26.0,
    },
    KeySpec {
        label: "Delete",
        slot: 92,
        x: 603.0,
        y: 108.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "CapsLock",
        slot: 3,
        x: 28.0,
        y: 145.0,
        w: 53.0,
        h: 26.0,
    },
    KeySpec {
        label: "A",
        slot: 9,
        x: 94.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "S",
        slot: 15,
        x: 132.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "D",
        slot: 21,
        x: 169.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F",
        slot: 27,
        x: 206.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "G",
        slot: 33,
        x: 243.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "H",
        slot: 39,
        x: 280.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "J",
        slot: 45,
        x: 317.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "K",
        slot: 51,
        x: 354.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "L",
        slot: 57,
        x: 391.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: ";",
        slot: 63,
        x: 429.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "'",
        slot: 69,
        x: 466.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Enter",
        slot: 81,
        x: 504.0,
        y: 145.0,
        w: 71.0,
        h: 26.0,
    },
    KeySpec {
        label: "PgUp",
        slot: 93,
        x: 603.0,
        y: 145.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "LShift",
        slot: 4,
        x: 28.0,
        y: 182.0,
        w: 72.0,
        h: 26.0,
    },
    KeySpec {
        label: "Z",
        slot: 10,
        x: 113.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "X",
        slot: 16,
        x: 150.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "C",
        slot: 22,
        x: 187.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "V",
        slot: 28,
        x: 224.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "B",
        slot: 34,
        x: 261.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "N",
        slot: 40,
        x: 299.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "M",
        slot: 46,
        x: 336.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: ",",
        slot: 52,
        x: 374.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: ".",
        slot: 58,
        x: 410.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "/",
        slot: 64,
        x: 448.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "RShift",
        slot: 82,
        x: 484.0,
        y: 182.0,
        w: 52.0,
        h: 26.0,
    },
    KeySpec {
        label: "Up",
        slot: 88,
        x: 558.0,
        y: 188.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "PgDn",
        slot: 94,
        x: 603.0,
        y: 182.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "LCtrl",
        slot: 5,
        x: 29.0,
        y: 218.0,
        w: 35.0,
        h: 26.0,
    },
    KeySpec {
        label: "LWin",
        slot: 11,
        x: 75.0,
        y: 218.0,
        w: 35.0,
        h: 26.0,
    },
    KeySpec {
        label: "LAlt",
        slot: 17,
        x: 122.0,
        y: 218.0,
        w: 35.0,
        h: 26.0,
    },
    KeySpec {
        label: "Space",
        slot: 35,
        x: 168.0,
        y: 219.0,
        w: 220.0,
        h: 26.0,
    },
    KeySpec {
        label: "RAlt",
        slot: 53,
        x: 401.0,
        y: 218.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "FN",
        slot: 59,
        x: 438.0,
        y: 218.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Left",
        slot: 83,
        x: 521.0,
        y: 225.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Down",
        slot: 89,
        x: 558.0,
        y: 225.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Right",
        slot: 95,
        x: 595.0,
        y: 226.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "RCtrl",
        slot: 65,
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
