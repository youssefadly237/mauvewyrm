#![allow(dead_code)]
//! K681 USB protocol definitions.
//!
//! Every byte that appears on the wire is named here: the feature-report
//! framing, command bytes, body lengths, and decoded field offsets. Device
//! I/O lives in `transport.rs`; key geometry lives in `layout.rs`.
//!
//! ## Command map
//!
//! | Byte   | Read   | Name                      | Meaning                                             |
//! | ----   | ----   | ----                      | -------                                             |
//! | `0x03` | `0x83` | [`Command::Matrix`]       | key matrix, one layer per transfer                  |
//! | `0x04` | `0x84` | [`Command::Led`]          | LED/effect configuration block                      |
//! | `0x05` | `0x85` | [`Command::Macro`]        | macro bank                                          |
//! | `0x06` | `0x86` | [`Command::ColourGroup`]  | per-key colour table (official `SetGame`/`GetGame`) |
//! | `0x08` | `0x88` | [`Command::ScreenParam`]  | small screen parameter write                        |
//! | `0x0A` | `0x8A` | [`Command::RgbTable`]     | light-bar RGB table                                 |
//! | `0x0B` | -      | [`Command::ScreenGif`]    | screen/GIF parameter                                |
//! | `0x0C` | -      | [`Command::ScreenUpload`] | paged screen/GIF upload                             |
//! | `0x0D` | -      | [`Command::GifMeta`]      | GIF frame metadata                                  |
//! | `0x0E` | -      | [`Command::ScreenParam2`] | second small screen parameter                       |
//! | `0x82` | -      | [`PASSWORD_READ`]         | device password (read-only)                         |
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
    /// `0x08`: 7-byte screen parameter write.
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

/// First two-byte per-LED entry (`body[0x3A..0x7D]`).
pub const LED_PER_KEY_ENTRY_OFFSET: usize = 0x3a;

/// Size of one per-LED entry: `[speed, (colour & 0xF) | (brightness << 4)]`.
pub const LED_PER_KEY_ENTRY_LEN: usize = 2;

/// Number of per-LED entries (`34`).
pub const LED_PER_KEY_ENTRY_COUNT: usize = 34;

/// Low nibble of the second per-LED byte is the colour index.
pub const LED_COLOUR_INDEX_MASK: u8 = 0x0f;

/// High nibble of the second per-LED byte is brightness.
pub const LED_BRIGHTNESS_SHIFT: u8 = 4;

/// Effect ids observed in official-app captures.
pub const LED_EFFECT_FIXED_ON: u8 = 0x01;
pub const LED_EFFECT_UNKNOWN_09: u8 = 0x09;
pub const LED_EFFECT_AUDIO_DANCE_SOFT: u8 = 0x0b;
pub const LED_EFFECT_SELF_DEFINE: u8 = 0x15;

/// Colour group used by the per-key editor.
pub const DEFAULT_COLOUR_GROUP: u8 = 0;

// ---------------------------------------------------------------------------
// Per-key colour table (`0x06` / `0x86`)
// ---------------------------------------------------------------------------

/// Body length: three colour planes of 128 bytes each, with a 126-byte stride.
pub const COLOUR_GROUP_BODY_LEN: usize = 384;

/// Byte stride between colour planes (`0x3f * 2` in the decompiled app).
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

/// Records in the table: one zero header plus one per light-bar LED.
pub const RGB_RECORDS: usize = 24;

/// Light-bar LEDs (records minus the header).
pub const RGB_LED_COUNT: usize = RGB_RECORDS - 1;

/// RGB triplets per record.
pub const RGB_TRIPLETS_PER_RECORD: usize = 7;

/// One RGB triplet.
pub const RGB_TRIPLET_LEN: usize = 3;

// ---------------------------------------------------------------------------
// Macros (`0x05` / `0x85`)
// ---------------------------------------------------------------------------

/// Maximum macro blob size, split into 512-byte pages.
pub const MACRO_MAX_LEN: usize = 0x2800;

/// Maximum number of macro assignments walked by the official client.
pub const MACRO_ASSIGNMENT_LIMIT: usize = 0x90;

// ---------------------------------------------------------------------------
// Small screen commands (`0x08` / `0x0B` / `0x0E`)
// ---------------------------------------------------------------------------

/// `0x08` and `0x0E` payload length.
pub const SCREEN_PARAM_LEN: usize = 7;

/// `0x0D` GIF metadata payload length.
pub const GIF_METADATA_LEN: usize = 5;
