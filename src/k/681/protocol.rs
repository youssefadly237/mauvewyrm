#![allow(dead_code)]
//! Decoded K681 USB protocol constants.
//!
//! These values come from the reverse-engineering work in the `reversed`
//! repository. They describe the *encoding* only; device I/O lives elsewhere.

/// HID feature report id used by K681 firmware (KB.ini Fw = 24).
pub const REPORT_ID: u8 = 6;

/// Total feature-report size in bytes.
pub const PACKET_LEN: usize = 520;

/// Number of body bytes in the 8-byte command prefix.
pub const HEADER_LEN: usize = 8;

/// Key matrix payload length (per layer).
pub const MATRIX_LEN: usize = 512;

/// Matrix slot size in bytes.
pub const MATRIX_SLOT_LEN: usize = 4;

/// Number of matrix slots per layer (128 DWords).
pub const MATRIX_SLOTS: usize = MATRIX_LEN / MATRIX_SLOT_LEN;

/// LED/effect configuration block length.
pub const LED_BLOCK_LEN: usize = 128;

/// Colour-group payload body length (three 128-byte planes).
pub const COLOUR_GROUP_BODY_LEN: usize = 384;

/// Total colour-group packet body incl. header.
pub const COLOUR_GROUP_LEN: usize = COLOUR_GROUP_BODY_LEN + HEADER_LEN;

/// RGB-table record size in bytes.
pub const RGB_RECORD_LEN: usize = 21;

/// Maximum macro blob size, split into 512-byte pages.
pub const MACRO_MAX_LEN: usize = 0x2800;

/// Maximum number of macro assignments walked by the official client.
pub const MACRO_ASSIGNMENT_LIMIT: usize = 0x90;

/// LED block marker bytes at the end of the config block.
pub const LED_MARKER: [u8; 2] = [0x5a, 0xa5];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    MatrixWrite = 0x03,
    MatrixRead = 0x83,
    LedWrite = 0x04,
    LedRead = 0x84,
    MacroWrite = 0x05,
    MacroRead = 0x85,
    ColourGroupWrite = 0x06,
    ColourGroupRead = 0x86,
    RgbTableWrite = 0x0a,
    RgbTableRead = 0x8a,
}

impl Command {
    pub fn is_read(self) -> bool {
        self as u8 >= 0x80
    }
}

/// Layer index accepted by matrix commands (0..=3).
pub const LAYER_COUNT: usize = 4;
