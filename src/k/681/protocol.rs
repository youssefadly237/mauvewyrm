#![allow(dead_code)]
//! K681 USB protocol definitions.
//!
//! Every byte that appears on the wire is named here: the feature-report
//! framing, command bytes, body lengths, and decoded field offsets. Device
//! I/O lives in `transport.rs`; key geometry lives in `layout.rs`.
//!
//! ## Command map
//!
//! | Byte   | Read   | Name                      | Meaning                            |
//! | ----   | ----   | ----                      | -------                            |
//! | `0x03` | `0x83` | [`Command::Matrix`]       | key matrix, one layer per transfer |
//! | `0x04` | `0x84` | [`Command::Led`]          | LED/effect configuration block     |
//! | `0x05` | `0x85` | [`Command::Macro`]        | macro bank                         |
//! | `0x06` | `0x86` | [`Command::ColourGroup`]  | per-key colour table               |
//! | `0x08` | `0x88` | [`Command::ScreenParam`]  | small screen parameter write       |
//! | `0x0A` | `0x8A` | [`Command::RgbTable`]     | light-bar RGB table                |
//! | `0x0B` | -      | [`Command::ScreenGif`]    | screen/GIF parameter               |
//! | `0x0C` | -      | [`Command::ScreenUpload`] | paged screen/GIF upload            |
//! | `0x0D` | -      | [`Command::GifMeta`]      | GIF frame metadata                 |
//! | `0x0E` | -      | [`Command::ScreenParam2`] | second small screen parameter      |
//! | `0x82` | -      | [`PASSWORD_READ`]         | device password (read-only)        |
//!
//! **Do not confuse the command byte `0x06` with the HID report id
//! [`REPORT_ID`] (also 6).** Every command is carried inside report 6.

// ---------------------------------------------------------------------------
// Device identity
// ---------------------------------------------------------------------------

/// USB vendor id of the wired K681.
pub const VENDOR_ID: u16 = 0x258a;

/// USB product id of the wired K681.
pub const PRODUCT_ID: u16 = 0x010c;

/// HID interface that exposes the configuration feature reports.
pub const CONFIG_INTERFACE_NUMBER: i32 = 1;

// ---------------------------------------------------------------------------
// Feature-report framing
// ---------------------------------------------------------------------------

/// HID feature report id used by K681 firmware (KB.ini `Fw = 24`).
pub const REPORT_ID: u8 = 6;

/// Total feature-report size in bytes, including the report id.
pub const PACKET_LEN: usize = 520;

/// Number of command-prefix bytes before the payload body.
pub const HEADER_LEN: usize = 8;

/// Bit set in the command byte for device-to-host reads.
pub const READ_FLAG: u8 = 0x80;

/// Command parameter for commands that do not use one.
pub const PARAM_NONE: u8 = 0;

/// Byte offsets inside the 8-byte command prefix.
pub const HDR_REPORT_ID: usize = 0;
pub const HDR_COMMAND: usize = 1;
pub const HDR_PARAM: usize = 2;
pub const HDR_RESERVED: usize = 3;
pub const HDR_PAGE_COUNT: usize = 4;
pub const HDR_PAGE_INDEX: usize = 5;
pub const HDR_LENGTH_LO: usize = 6;
pub const HDR_LENGTH_HI: usize = 7;

/// Every command currently implemented uses one page.
pub const PAGE_COUNT_ONE: u8 = 1;

/// First (and only) page index for single-page transfers.
pub const PAGE_INDEX_FIRST: u8 = 0;

/// Password read command. It has no write counterpart.
pub const PASSWORD_READ: u8 = 0x82;

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Write command bytes. The read form is `write_byte() | READ_FLAG`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// `0x03`: key matrix, one 512-byte layer per transfer.
    Matrix,
    /// `0x04`: 128-byte LED/effect configuration block.
    Led,
    /// `0x05`: macro bank.
    Macro,
    /// `0x06`: per-key colour table (three colour planes).
    ColourGroup,
    /// `0x08`: 7-byte screen parameter write, or a music colour frame
    /// ([`MUSIC_FRAME_LEN`] bytes).
    ScreenParam,
    /// `0x0A`: light-bar RGB table.
    RgbTable,
    /// `0x0B`: screen/GIF parameter.
    ScreenGif,
    /// `0x0C`: paged screen/GIF upload.
    ScreenUpload,
    /// `0x0D`: GIF frame metadata.
    GifMeta,
    /// `0x0E`: second 7-byte screen parameter write.
    ScreenParam2,
}

impl Command {
    /// Command byte for a host-to-device write.
    pub const fn write_byte(self) -> u8 {
        match self {
            Self::Matrix => 0x03,
            Self::Led => 0x04,
            Self::Macro => 0x05,
            Self::ColourGroup => 0x06,
            Self::ScreenParam => 0x08,
            Self::RgbTable => 0x0a,
            Self::ScreenGif => 0x0b,
            Self::ScreenUpload => 0x0c,
            Self::GifMeta => 0x0d,
            Self::ScreenParam2 => 0x0e,
        }
    }

    /// Command byte for a device-to-host read.
    pub const fn read_byte(self) -> u8 {
        self.write_byte() | READ_FLAG
    }
}

// ---------------------------------------------------------------------------
// Key matrix (`0x03` / `0x83`)
// ---------------------------------------------------------------------------

/// Matrix payload length per layer.
pub const MATRIX_LEN: usize = 512;

/// Matrix slot size in bytes.
pub const MATRIX_SLOT_LEN: usize = 4;

/// Number of 4-byte slots in one layer.
pub const MATRIX_SLOTS: usize = MATRIX_LEN / MATRIX_SLOT_LEN;

/// Matrix layers stored by the firmware.
pub const MATRIX_LAYER_COUNT: u8 = 4;

/// Physical grid: 16 columns by 6 rows.
pub const MATRIX_COLUMNS: u8 = 16;
pub const MATRIX_ROWS: u8 = 6;

/// Number of physical matrix positions (`slot = column * 6 + row`).
pub const KEY_SLOT_COUNT: u8 = MATRIX_COLUMNS * MATRIX_ROWS;

// ---------------------------------------------------------------------------
// LED / effect block (`0x04` / `0x84`)
// ---------------------------------------------------------------------------

/// LED/effect configuration block length.
pub const LED_BLOCK_LEN: usize = 128;

/// Marker stored at the end of a valid LED block.
pub const LED_MARKER: [u8; 2] = [0x5a, 0xa5];

/// Offset of [`LED_MARKER`] inside the LED block.
pub const LED_MARKER_OFFSET: usize = LED_BLOCK_LEN - LED_MARKER.len();

/// Effect id (`body[0x0A]`).
pub const LED_EFFECT_ID_OFFSET: usize = 0x0a;

/// `StartGp` + per-effect offset (`body[0x0B]`).
pub const LED_START_GP_OFFSET: usize = 0x0b;

/// Sensitivity / tap value (`body[0x16]`).
pub const LED_SENSITIVITY_OFFSET: usize = 0x16;

/// First two-byte effect-parameter entry (`body[0x3A..0x7D]`).
pub const LED_EFFECT_PARAM_OFFSET: usize = 0x3a;

/// Size of one effect-parameter entry:
/// `[brightness, (speed << 4) | colour]`.
pub const LED_EFFECT_PARAM_LEN: usize = 2;

/// Number of two-byte entries in the `0x3A..0x7D` region (`34`).
///
/// Only the first [`LED_EFFECT_SLOT_COUNT`] entries are standard-effect
/// parameter slots; the rest hold other state.
pub const LED_EFFECT_PARAM_COUNT: usize = 34;

/// Number of standard effects with a per-effect slot (`0x01..0x12`).
pub const LED_EFFECT_SLOT_COUNT: usize = 18;

/// Low nibble of the second effect-parameter byte is the colour index.
///
/// Values `0..=6` select that triplet of the slot's RGB-table record;
/// `7` uses all seven triplets of the record.
pub const LED_COLOUR_INDEX_MASK: u8 = 0x0f;

/// High nibble of the second effect-parameter byte is speed.
pub const LED_SPEED_SHIFT: u8 = 4;

/// Self-define brightness is the low nibble of `body[0x75]`; Self-define has
/// no per-effect slot.
pub const LED_SELF_DEFINE_BRIGHTNESS_OFFSET: usize = 0x75;

/// Mask for the self-define brightness nibble.
pub const LED_SELF_DEFINE_BRIGHTNESS_MASK: u8 = 0x0f;

/// Effect ids used by the LED block.
pub const LED_EFFECT_OFF: u8 = 0x00;
pub const LED_EFFECT_FIXED_ON: u8 = 0x01;
pub const LED_EFFECT_SHADOW_DISAPPEAR: u8 = 0x09;
pub const LED_EFFECT_NEON_STREAM: u8 = 0x0b;
pub const LED_EFFECT_ROTATING_STORM: u8 = 0x12;
pub const LED_EFFECT_SELF_DEFINE: u8 = 0x15;

/// Offset of the two-byte slot for a standard effect id.
///
/// Standard effects `0x01..=0x12` map to slots `0..=17` at
/// `0x3A + 2 * (effect_id - 1)`. Self-define (`0x15`) and OFF (`0x00`) have
/// no effect slot; Self-define brightness lives at
/// [`LED_SELF_DEFINE_BRIGHTNESS_OFFSET`].
pub const fn led_effect_slot_offset(effect_id: u8) -> Option<usize> {
    if effect_id >= LED_EFFECT_FIXED_ON && effect_id <= LED_EFFECT_ROTATING_STORM {
        Some(LED_EFFECT_PARAM_OFFSET + LED_EFFECT_PARAM_LEN * (effect_id as usize - 1))
    } else {
        None
    }
}

/// Colour group used by the per-key editor.
pub const DEFAULT_COLOUR_GROUP: u8 = 0;

/// LED block for per-key colour editing: write it before the first `0x06`
/// write, then restore the previous block.
pub const SELF_DEFINE_LED: [u8; LED_BLOCK_LEN] = [
    0x00, 0x03, 0x03, 0x02, 0x00, 0x00, 0x04, 0x04, 0x07, 0x01, 0x15, 0x20, 0x02, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x04, 0x04, 0x0a, 0xff, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47,
    0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47,
    0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47,
    0x04, 0x47, 0x07, 0x47, 0x07, 0x47, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44,
    0x07, 0x44, 0x07, 0x44, 0x04, 0x04, 0x04, 0x04, 0x04, 0x34, 0x04, 0x04, 0x04, 0x04, 0x5a, 0xa5,
];

// ---------------------------------------------------------------------------
// Per-key colour table (`0x06` / `0x86`)
// ---------------------------------------------------------------------------

/// Body length: three colour planes of 128 bytes each, with a 126-byte stride.
pub const COLOUR_GROUP_BODY_LEN: usize = 384;

/// Byte stride between colour planes (`0x3f * 2`).
pub const COLOUR_GROUP_PLANE_STRIDE: usize = 126;

/// Logical plane length. Adjacent planes overlap by two bytes.
pub const COLOUR_GROUP_PLANE_LEN: usize = 128;

/// Number of colour planes (R, G, B).
pub const COLOUR_GROUP_PLANE_COUNT: usize = 3;

/// Plane offsets inside the body.
pub const COLOUR_RED_OFFSET: usize = 0;
pub const COLOUR_GREEN_OFFSET: usize = COLOUR_GROUP_PLANE_STRIDE;
pub const COLOUR_BLUE_OFFSET: usize = COLOUR_GROUP_PLANE_STRIDE * 2;

// ---------------------------------------------------------------------------
// Light-bar RGB table (`0x0A` / `0x8A`)
// ---------------------------------------------------------------------------

/// Fixed RGB-table payload length used by the K681.
pub const RGB_TABLE_LEN: usize = 512;

/// One RGB-table record: seven RGB triplets.
pub const RGB_RECORD_LEN: usize = 21;

/// Fixed table capacity in records: one zero header plus 23 record slots.
pub const RGB_RECORDS: usize = 24;

/// Records with non-zero colours in a K681 readback, after the zero header.
///
/// The table is fixed at [`RGB_RECORDS`] records; records past the populated
/// ones read back as zero. Writes preserve the readback table and modify
/// individual triplets in place.
pub const RGB_LED_COUNT: usize = 13;

/// RGB triplets per record.
pub const RGB_TRIPLETS_PER_RECORD: usize = 7;

/// One RGB triplet.
pub const RGB_TRIPLET_LEN: usize = 3;

// ---------------------------------------------------------------------------
// Macros (`0x05` / `0x85`)
// ---------------------------------------------------------------------------

/// Maximum macro blob size, split into 512-byte pages.
pub const MACRO_MAX_LEN: usize = 0x2800;

/// Maximum number of macro assignments in a macro blob.
pub const MACRO_ASSIGNMENT_LIMIT: usize = 0x90;

// ---------------------------------------------------------------------------
// Small screen commands (`0x08` / `0x0B` / `0x0E`)
// ---------------------------------------------------------------------------

/// `0x08` and `0x0E` payload length.
pub const SCREEN_PARAM_LEN: usize = 7;

/// `0x0D` GIF metadata payload length.
pub const GIF_METADATA_LEN: usize = 5;

/// Key slots in one music colour frame.
pub const MUSIC_SLOT_COUNT: usize = 126;

/// Music colour frame (`0x08`) payload length: one RGB triplet per slot.
pub const MUSIC_FRAME_LEN: usize = MUSIC_SLOT_COUNT * RGB_TRIPLET_LEN;

/// Named music modes streamed as colour frames.
pub const MUSIC_MODE_COUNT: usize = 10;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_effect_slots_are_contiguous_and_cover_0x01_to_0x12() {
        assert_eq!(LED_EFFECT_SLOT_COUNT, 18);
        for (slot, effect_id) in (LED_EFFECT_FIXED_ON..=LED_EFFECT_ROTATING_STORM).enumerate() {
            assert_eq!(
                led_effect_slot_offset(effect_id),
                Some(LED_EFFECT_PARAM_OFFSET + LED_EFFECT_PARAM_LEN * slot)
            );
        }
        assert_eq!(led_effect_slot_offset(LED_EFFECT_FIXED_ON), Some(0x3a));
        assert_eq!(
            led_effect_slot_offset(LED_EFFECT_ROTATING_STORM),
            Some(0x5c)
        );
    }

    #[test]
    fn special_modes_have_no_effect_slot() {
        assert_eq!(led_effect_slot_offset(LED_EFFECT_OFF), None);
        assert_eq!(led_effect_slot_offset(LED_EFFECT_SELF_DEFINE), None);
        assert_eq!(led_effect_slot_offset(0x13), None);
        assert_eq!(led_effect_slot_offset(0xff), None);
    }
}
