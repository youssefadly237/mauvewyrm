#![allow(dead_code)]
//! Exact K681 key geometry parsed from KB.ini.

#[derive(Debug, Clone, Copy)]
pub struct KeySpec {
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const SCALE: f32 = 1.0;

pub const KEYS: &[KeySpec] = &[
    KeySpec {
        label: "Esc",
        x: 29.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F1",
        x: 104.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F2",
        x: 141.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F3",
        x: 178.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F4",
        x: 215.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F5",
        x: 271.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F6",
        x: 308.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F7",
        x: 346.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F8",
        x: 383.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F9",
        x: 439.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F10",
        x: 476.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F11",
        x: 513.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F12",
        x: 550.0,
        y: 27.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "`",
        x: 29.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "1",
        x: 66.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "2",
        x: 104.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "3",
        x: 141.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "4",
        x: 178.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "5",
        x: 215.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "6",
        x: 253.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "7",
        x: 289.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "8",
        x: 326.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "9",
        x: 364.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "0",
        x: 401.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "-",
        x: 438.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "=",
        x: 476.0,
        y: 70.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Backspace",
        x: 513.0,
        y: 70.0,
        w: 62.0,
        h: 26.0,
    },
    KeySpec {
        label: "Insert",
        x: 603.0,
        y: 70.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "Tab",
        x: 28.0,
        y: 108.0,
        w: 46.0,
        h: 26.0,
    },
    KeySpec {
        label: "Q",
        x: 85.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "W",
        x: 121.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "E",
        x: 159.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "R",
        x: 197.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "T",
        x: 234.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Y",
        x: 271.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "U",
        x: 308.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "I",
        x: 346.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "O",
        x: 383.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "P",
        x: 420.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "[",
        x: 457.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "]",
        x: 495.0,
        y: 108.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "\\",
        x: 531.0,
        y: 107.0,
        w: 45.0,
        h: 26.0,
    },
    KeySpec {
        label: "Delete",
        x: 603.0,
        y: 108.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "CapsLock",
        x: 28.0,
        y: 145.0,
        w: 53.0,
        h: 26.0,
    },
    KeySpec {
        label: "A",
        x: 94.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "S",
        x: 132.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "D",
        x: 169.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "F",
        x: 206.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "G",
        x: 243.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "H",
        x: 280.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "J",
        x: 317.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "K",
        x: 354.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "L",
        x: 391.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: ";",
        x: 429.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "'",
        x: 466.0,
        y: 145.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Enter",
        x: 504.0,
        y: 145.0,
        w: 71.0,
        h: 26.0,
    },
    KeySpec {
        label: "PgUp",
        x: 603.0,
        y: 145.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "LShift",
        x: 28.0,
        y: 182.0,
        w: 72.0,
        h: 26.0,
    },
    KeySpec {
        label: "Z",
        x: 113.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "X",
        x: 150.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "C",
        x: 187.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "V",
        x: 224.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "B",
        x: 261.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "N",
        x: 299.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "M",
        x: 336.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: ",",
        x: 374.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: ".",
        x: 410.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "/",
        x: 448.0,
        y: 182.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "RShift",
        x: 484.0,
        y: 182.0,
        w: 52.0,
        h: 26.0,
    },
    KeySpec {
        label: "Up",
        x: 558.0,
        y: 188.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "PgDn",
        x: 603.0,
        y: 182.0,
        w: 25.0,
        h: 26.0,
    },
    KeySpec {
        label: "LCtrl",
        x: 29.0,
        y: 218.0,
        w: 35.0,
        h: 26.0,
    },
    KeySpec {
        label: "LWin",
        x: 75.0,
        y: 218.0,
        w: 35.0,
        h: 26.0,
    },
    KeySpec {
        label: "LAlt",
        x: 122.0,
        y: 218.0,
        w: 35.0,
        h: 26.0,
    },
    KeySpec {
        label: "Space",
        x: 168.0,
        y: 219.0,
        w: 220.0,
        h: 26.0,
    },
    KeySpec {
        label: "RAlt",
        x: 401.0,
        y: 218.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "FN",
        x: 438.0,
        y: 218.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Left",
        x: 521.0,
        y: 225.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Down",
        x: 558.0,
        y: 225.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "Right",
        x: 595.0,
        y: 226.0,
        w: 24.0,
        h: 26.0,
    },
    KeySpec {
        label: "RCtrl",
        x: 476.0,
        y: 219.0,
        w: 24.0,
        h: 26.0,
    },
];

pub const CANVAS_W: f32 = 648.0;
pub const CANVAS_H: f32 = 272.0;

#[cfg(test)]
mod tests {
    use super::KEYS;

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
}
