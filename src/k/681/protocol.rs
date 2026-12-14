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
//! | `0x06` | `0x86` | [`Command::ColorGroup`]   | per-key color table                |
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
//!
//! On the 2.4 GHz dongle the same bodies travel in 20-byte packets
//! (report 19): Matrix write `0x01`/read `0x41` (arg = layer), Macro
//! `0x03`/`0x43` (arg = 512-byte page), Led `0x04`/`0x44`, ColorGroup
//! `0x02`/`0x42`, RgbTable `0x09`/`0x49`. Music frames go as cmd `0x88`
//! sparse per-key packets (arg 1 grouped keys, arg 2 single key), not
//! full frames.

// ---------------------------------------------------------------------------
// Device identity
// ---------------------------------------------------------------------------

/// USB vendor id of the wired K681.
pub const VENDOR_ID: u16 = 0x258a;

/// USB product id of the wired K681.
pub const PRODUCT_ID: u16 = 0x010c;

/// HID interface that exposes the configuration feature reports.
pub const CONFIG_INTERFACE_NUMBER: i32 = 1;

/// HID usage page of the config interface.
pub const VENDOR_USAGE_PAGE: u16 = 0xff00;

/// USB vendor id of the 2.4 GHz dongle.
pub const DONGLE_VENDOR_ID: u16 = 0x3554;

/// USB product id of the 2.4 GHz dongle.
pub const DONGLE_PRODUCT_ID: u16 = 0xfa09;

/// HID usage page of the dongle config interface.
pub const DONGLE_USAGE_PAGE: u16 = 0xff02;

/// Product id of the keyboard's Bluetooth 3.0 (classic HIDP) interface.
pub const BLUETOOTH_PRODUCT_ID: u16 = 0xfa08;

/// Product id of the keyboard's Bluetooth 5.0 (BLE) interface.
pub const BLUETOOTH5_PRODUCT_ID: u16 = 0xfa07;

/// Report id of the dongle config packets.
pub const DONGLE_REPORT_ID: u8 = 0x13;

/// Total dongle packet size in bytes, including the report id.
pub const DONGLE_PACKET_LEN: usize = 20;

/// Payload bytes carried by one dongle packet.
pub const DONGLE_CHUNK_LEN: usize = 14;

/// Music streaming command on the dongle (type 8 + streaming bit).
pub const DONGLE_MUSIC_CMD: u8 = 0x88;

/// Music packet arg for grouped per-key updates.
pub const DONGLE_MUSIC_ARG_GROUPED: u8 = 1;

/// Music packet arg for a single-key / solid-fill color (3-byte payload).
pub const DONGLE_MUSIC_ARG_SINGLE: u8 = 2;

/// Length nibble mask in a dongle packet's arg/len byte.
pub const DONGLE_LEN_MASK: u8 = 0x0f;

/// Packet-count mask (low 7 bits of the packets byte).
pub const DONGLE_PACKETS_MASK: u8 = 0x7f;

/// CRC-error flag (top bit of a response packet's count byte).
pub const DONGLE_CRC_FLAG: u8 = 0x80;

/// Streaming bit on write commands (no per-packet ACK).
pub const DONGLE_STREAM_FLAG: u8 = 0x80;

/// Response byte 0 value signalling a read error / plug-out.
pub const DONGLE_ERROR_BYTE: u8 = 0xff;

/// Dongle matrix body length (126 entries x 4 bytes).
pub const DONGLE_MATRIX_BODY_LEN: usize = 504;

/// Dongle color-group body length (3 planes x 126 bytes).
pub const DONGLE_COLOR_BODY_LEN: usize = 378;

/// Dongle RGB table body length (7-byte header + 23 records x 21 bytes).
pub const DONGLE_RGB_BODY_LEN: usize = 490;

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
    /// Dongle: write `0x01`, read `0x41`, arg = layer.
    Matrix,
    /// `0x04`: 128-byte LED/effect configuration block.
    /// Dongle: `0x04`/`0x44`.
    Led,
    /// `0x05`: macro bank. Dongle: `0x03`/`0x43`, arg = 512-byte page.
    Macro,
    /// `0x06`: per-key color table (three color planes).
    /// Dongle: `0x02`/`0x42`.
    ColorGroup,
    /// `0x08`: 7-byte screen parameter write, or a music color frame
    /// ([`MUSIC_FRAME_LEN`] bytes). Dongle music uses cmd `0x88` sparse
    /// packets instead of full frames.
    ScreenParam,
    /// `0x0A`: light-bar RGB table. Dongle: `0x09`/`0x49`.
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
            Self::ColorGroup => 0x06,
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

    /// Write command byte on the 2.4 GHz dongle, if the command has one.
    pub const fn dongle_write_byte(self) -> Option<u8> {
        match self {
            Self::Matrix => Some(0x01),
            Self::Led => Some(0x04),
            Self::Macro => Some(0x03),
            Self::ColorGroup => Some(0x02),
            Self::RgbTable => Some(0x09),
            _ => None,
        }
    }

    /// Read command byte on the 2.4 GHz dongle (write byte + `0x40`).
    pub const fn dongle_read_byte(self) -> Option<u8> {
        match self.dongle_write_byte() {
            Some(byte) => Some(byte | 0x40),
            None => None,
        }
    }

    /// Body length carried over the dongle for a wired body of
    /// `wired_len` bytes (shorter bodies omit their zero tail:
    /// matrix 512 -> 504, color table 384 -> 378, RGB table 512 -> 490).
    pub const fn dongle_body_len(self, wired_len: usize) -> usize {
        match self {
            Self::Matrix => DONGLE_MATRIX_BODY_LEN,
            Self::ColorGroup => DONGLE_COLOR_BODY_LEN,
            Self::RgbTable => DONGLE_RGB_BODY_LEN,
            _ => wired_len,
        }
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
// Virtual-key codes (`0x03` matrix entries)
// ---------------------------------------------------------------------------

/// Virtual-key to HID usage pairs (VK code, HID usage). Matrix
/// entries carry HID usages; assignments use VK codes.
pub const VK_TO_HID: [(u8, u8); 115] = [
    (8, 42),
    (9, 43),
    (13, 40),
    (19, 72),
    (20, 57),
    (27, 41),
    (32, 44),
    (33, 75),
    (34, 78),
    (35, 77),
    (36, 74),
    (37, 80),
    (38, 82),
    (39, 79),
    (40, 81),
    (44, 70),
    (45, 73),
    (46, 76),
    (48, 39),
    (49, 30),
    (50, 31),
    (51, 32),
    (52, 33),
    (53, 34),
    (54, 35),
    (55, 36),
    (56, 37),
    (57, 38),
    (65, 4),
    (66, 5),
    (67, 6),
    (68, 7),
    (69, 8),
    (70, 9),
    (71, 10),
    (72, 11),
    (73, 12),
    (74, 13),
    (75, 14),
    (76, 15),
    (77, 16),
    (78, 17),
    (79, 18),
    (80, 19),
    (81, 20),
    (82, 21),
    (83, 22),
    (84, 23),
    (85, 24),
    (86, 25),
    (87, 26),
    (88, 27),
    (89, 28),
    (90, 29),
    (91, 227),
    (92, 231),
    (93, 101),
    (96, 98),
    (97, 89),
    (98, 90),
    (99, 91),
    (100, 92),
    (101, 93),
    (102, 94),
    (103, 95),
    (104, 96),
    (105, 97),
    (106, 85),
    (107, 87),
    (109, 86),
    (110, 99),
    (111, 84),
    (112, 58),
    (113, 59),
    (114, 60),
    (115, 61),
    (116, 62),
    (117, 63),
    (118, 64),
    (119, 65),
    (120, 66),
    (121, 67),
    (122, 68),
    (123, 69),
    (124, 104),
    (144, 83),
    (145, 71),
    (160, 225),
    (161, 229),
    (162, 224),
    (163, 228),
    (164, 226),
    (165, 230),
    (186, 51),
    (187, 46),
    (188, 54),
    (189, 45),
    (190, 55),
    (191, 56),
    (192, 53),
    (193, 135),
    (194, 133),
    (195, 137),
    (196, 144),
    (197, 145),
    (215, 136),
    (216, 50),
    (218, 138),
    (219, 47),
    (220, 49),
    (221, 48),
    (222, 52),
    (226, 100),
    (235, 139),
    (253, 88),
];

/// HID usage for a virtual-key code, when one is known.
pub fn vk_to_hid_usage(vk: u8) -> Option<u8> {
    VK_TO_HID.iter().find(|(v, _)| *v == vk).map(|(_, h)| *h)
}

/// Virtual-key code for a HID usage, when one is known.
pub fn hid_usage_to_vk(hid: u8) -> Option<u8> {
    VK_TO_HID.iter().find(|(_, h)| *h == hid).map(|(v, _)| *v)
}

// ---------------------------------------------------------------------------
// LED / effect block (`0x04` / `0x84`)
// ---------------------------------------------------------------------------

/// LED/effect configuration block length.
pub const LED_BLOCK_LEN: usize = 128;

/// Marker stored at the end of a valid LED block.
pub const LED_MARKER: [u8; 2] = [0x5a, 0xa5];

/// Offset of [`LED_MARKER`] inside the LED block.
pub const LED_MARKER_OFFSET: usize = LED_BLOCK_LEN - LED_MARKER.len();

/// Custom-mode flag (`body[0x09]`): set while the custom per-key
/// colors should be displayed.
pub const LED_CUSTOM_FLAG_OFFSET: usize = 0x09;

/// Effect id (`body[0x0A]`).
pub const LED_EFFECT_ID_OFFSET: usize = 0x0a;

/// `StartGp` + per-effect offset (`body[0x0B]`).
pub const LED_START_GP_OFFSET: usize = 0x0b;

/// OS mode (`body[0x00]`): 0 = Windows, 1 = Mac.
pub const LED_OS_MODE_OFFSET: usize = 0x00;

/// Debounce setting (`body[0x03]`).
pub const LED_DEBOUNCE_OFFSET: usize = 0x03;

/// Sensitivity / tap value (`body[0x16]`): 0 = tap off, else 10..=127.
pub const LED_SENSITIVITY_OFFSET: usize = 0x16;

/// Tap value restored when tap mode is switched back on.
pub const LED_TAP_DEFAULT: u8 = 64;

/// Sleep/autodetect toggle (`body[0x17]`, inverted).
pub const LED_TOGGLE_OFFSET: usize = 0x17;

/// Sleep time code (`body[0x18]`): seconds / 30, 0 = sleep off.
pub const LED_SLEEP_OFFSET: usize = 0x18;

/// First two-byte effect-parameter entry (`body[0x3A..0x7D]`).
pub const LED_EFFECT_PARAM_OFFSET: usize = 0x3a;

/// Size of one effect-parameter entry:
/// `[brightness, (speed << 4) | color]`.
pub const LED_EFFECT_PARAM_LEN: usize = 2;

/// Number of two-byte entries in the `0x3A..0x7D` region (`34`).
///
/// Only the first [`LED_EFFECT_SLOT_COUNT`] entries are standard-effect
/// parameter slots; the rest hold other state.
pub const LED_EFFECT_PARAM_COUNT: usize = 34;

/// Number of standard effects with a per-effect slot (`0x01..0x12`).
pub const LED_EFFECT_SLOT_COUNT: usize = 18;

/// Low nibble of the second effect-parameter byte is the color index.
///
/// Values `0..=6` select that triplet of the slot's RGB-table record;
/// `7` uses all seven triplets of the record.
pub const LED_COLOR_INDEX_MASK: u8 = 0x0f;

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
pub const LED_EFFECT_RESPIRE: u8 = 0x02;
pub const LED_EFFECT_RAINBOW: u8 = 0x03;
pub const LED_EFFECT_FLASH_AWAY: u8 = 0x04;
pub const LED_EFFECT_RAINDROPS: u8 = 0x05;
pub const LED_EFFECT_RAINBOW_WHEEL: u8 = 0x06;
pub const LED_EFFECT_RIPPLES_SHINING: u8 = 0x07;
pub const LED_EFFECT_STARS_TWINKLE: u8 = 0x08;
pub const LED_EFFECT_SHADOW_DISAPPEAR: u8 = 0x09;
pub const LED_EFFECT_RETRO_SNAKE: u8 = 0x0a;
pub const LED_EFFECT_NEON_STREAM: u8 = 0x0b;
pub const LED_EFFECT_REACTION: u8 = 0x0c;
pub const LED_EFFECT_SINE_WAVE: u8 = 0x0d;
pub const LED_EFFECT_RETINUE_SCANNING: u8 = 0x0e;
pub const LED_EFFECT_ROTATING_WINDMILL: u8 = 0x0f;
pub const LED_EFFECT_COLORFUL_WATERFALL: u8 = 0x10;
pub const LED_EFFECT_BLOSSOMING: u8 = 0x11;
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

/// One selectable LED effect and its supported controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedEffectInfo {
    pub id: u8,
    pub name: &'static str,
    pub speed: bool,
    pub brightness: bool,
    pub color: bool,
}

/// All selectable effects in UI order (18 standard + custom + off).
pub const LED_EFFECTS: [LedEffectInfo; 20] = [
    LedEffectInfo {
        id: LED_EFFECT_FIXED_ON,
        name: "Fixed on",
        speed: false,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_RESPIRE,
        name: "Respire",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_RAINBOW,
        name: "Rainbow",
        speed: true,
        brightness: true,
        color: false,
    },
    LedEffectInfo {
        id: LED_EFFECT_FLASH_AWAY,
        name: "Flash away",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_RAINDROPS,
        name: "Raindrops",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_RAINBOW_WHEEL,
        name: "Rainbow wheel",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_RIPPLES_SHINING,
        name: "Ripples shining",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_STARS_TWINKLE,
        name: "Stars twinkle",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_SHADOW_DISAPPEAR,
        name: "Shadow disappear",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_RETRO_SNAKE,
        name: "Retro snake",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_NEON_STREAM,
        name: "Neon stream",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_REACTION,
        name: "Reaction",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_SINE_WAVE,
        name: "Sine wave",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_RETINUE_SCANNING,
        name: "Retinue scanning",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_ROTATING_WINDMILL,
        name: "Rotating windmill",
        speed: true,
        brightness: true,
        color: false,
    },
    LedEffectInfo {
        id: LED_EFFECT_COLORFUL_WATERFALL,
        name: "Colorful waterfall",
        speed: true,
        brightness: true,
        color: false,
    },
    LedEffectInfo {
        id: LED_EFFECT_BLOSSOMING,
        name: "Blossoming",
        speed: true,
        brightness: true,
        color: false,
    },
    LedEffectInfo {
        id: LED_EFFECT_ROTATING_STORM,
        name: "Rotating storm",
        speed: true,
        brightness: true,
        color: true,
    },
    LedEffectInfo {
        id: LED_EFFECT_SELF_DEFINE,
        name: "Custom",
        speed: false,
        brightness: false,
        color: false,
    },
    LedEffectInfo {
        id: LED_EFFECT_OFF,
        name: "Off",
        speed: false,
        brightness: false,
        color: false,
    },
];

/// Look up an effect by wire id.
pub fn led_effect_info(effect_id: u8) -> Option<&'static LedEffectInfo> {
    LED_EFFECTS.iter().find(|e| e.id == effect_id)
}

/// Per-effect parameter ranges.
pub const LED_BRIGHTNESS_MAX: u8 = 4;
/// Speed range (`0..=4`).
pub const LED_SPEED_MAX: u8 = 4;
/// Color index range (`0..=7`).
pub const LED_COLOR_MAX: u8 = 7;

/// Per-effect parameters: brightness `0..=4`, speed `0..=4`, color `0..=7`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedParams {
    pub brightness: u8,
    pub speed: u8,
    pub color: u8,
}

/// Current effect id in an LED block.
pub fn led_effect_id(block: &[u8]) -> Option<u8> {
    block.get(LED_EFFECT_ID_OFFSET).copied()
}

/// Parameters for an effect in an LED block.
///
/// Standard effects read their two-byte slot; Custom reads brightness
/// from the self-define nibble (speed/color are reported as `0`).
/// OFF has no parameters and yields `None`.
pub fn led_params(block: &[u8], effect_id: u8) -> Option<LedParams> {
    if let Some(offset) = led_effect_slot_offset(effect_id) {
        let brightness = *block.get(offset)?;
        let packed = *block.get(offset + 1)?;
        Some(LedParams {
            brightness,
            speed: packed >> LED_SPEED_SHIFT,
            color: packed & LED_COLOR_INDEX_MASK,
        })
    } else if effect_id == LED_EFFECT_SELF_DEFINE {
        let byte = *block.get(LED_SELF_DEFINE_BRIGHTNESS_OFFSET)?;
        Some(LedParams {
            brightness: byte & LED_SELF_DEFINE_BRIGHTNESS_MASK,
            speed: 0,
            color: 0,
        })
    } else {
        None
    }
}

/// Write parameters for an effect into an LED block. Only fields the
/// effect supports (per [`LedEffectInfo`]) are written. Returns false
/// when the effect has no parameters or the block is too short.
pub fn set_led_params(block: &mut [u8], effect_id: u8, params: LedParams) -> bool {
    let Some(info) = led_effect_info(effect_id) else {
        return false;
    };
    if effect_id == LED_EFFECT_SELF_DEFINE {
        let Some(byte) = block.get_mut(LED_SELF_DEFINE_BRIGHTNESS_OFFSET) else {
            return false;
        };
        *byte = (*byte & !LED_SELF_DEFINE_BRIGHTNESS_MASK)
            | (params.brightness.min(15) & LED_SELF_DEFINE_BRIGHTNESS_MASK);
        return true;
    }
    let Some(offset) = led_effect_slot_offset(effect_id) else {
        return false;
    };
    if block.len() < offset + LED_EFFECT_PARAM_LEN {
        return false;
    }
    if info.brightness {
        block[offset] = params.brightness.min(15);
    }
    if info.speed || info.color {
        let packed = block[offset + 1];
        let speed = if info.speed {
            params.speed.min(15)
        } else {
            packed >> LED_SPEED_SHIFT
        };
        let color = if info.color {
            params.color & LED_COLOR_INDEX_MASK
        } else {
            packed & LED_COLOR_INDEX_MASK
        };
        block[offset + 1] = (speed << LED_SPEED_SHIFT) | color;
    }
    true
}

/// Color group used by the per-key editor.
pub const DEFAULT_COLOR_GROUP: u8 = 0;

/// LED block for per-key color editing: write it before the first `0x06`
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
// Per-key color table (`0x06` / `0x86`)
// ---------------------------------------------------------------------------

/// Body length: three color planes of 128 bytes each, with a 126-byte stride.
pub const COLOR_GROUP_BODY_LEN: usize = 384;

/// Byte stride between color planes (`0x3f * 2`).
pub const COLOR_GROUP_PLANE_STRIDE: usize = 126;

/// Logical plane length. Adjacent planes overlap by two bytes.
pub const COLOR_GROUP_PLANE_LEN: usize = 128;

/// Number of color planes (R, G, B).
pub const COLOR_GROUP_PLANE_COUNT: usize = 3;

/// Plane offsets inside the body.
pub const COLOR_RED_OFFSET: usize = 0;
pub const COLOR_GREEN_OFFSET: usize = COLOR_GROUP_PLANE_STRIDE;
pub const COLOR_BLUE_OFFSET: usize = COLOR_GROUP_PLANE_STRIDE * 2;

// ---------------------------------------------------------------------------
// Light-bar RGB table (`0x0A` / `0x8A`)
// ---------------------------------------------------------------------------

/// Fixed RGB-table payload length used by the K681.
pub const RGB_TABLE_LEN: usize = 512;

/// One RGB-table record: seven RGB triplets.
pub const RGB_RECORD_LEN: usize = 21;

/// Fixed table capacity in records: one zero header plus 23 record slots.
pub const RGB_RECORDS: usize = 24;

/// Records with non-zero colors in a K681 readback, after the zero header.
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

/// Key slots in one music color frame.
pub const MUSIC_SLOT_COUNT: usize = 126;

/// Music color frame (`0x08`) payload length: one RGB triplet per slot.
pub const MUSIC_FRAME_LEN: usize = MUSIC_SLOT_COUNT * RGB_TRIPLET_LEN;

/// Named music modes streamed as color frames.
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
    fn effect_table_shape_and_flags() {
        assert_eq!(LED_EFFECTS.len(), 20);
        // Standard effects are contiguous 0x01..=0x12 in UI order.
        for (i, info) in LED_EFFECTS[..18].iter().enumerate() {
            assert_eq!(info.id, i as u8 + 1);
        }
        assert_eq!(LED_EFFECTS[18].id, LED_EFFECT_SELF_DEFINE);
        assert_eq!(LED_EFFECTS[19].id, LED_EFFECT_OFF);
        // Fixed on has no speed; Rainbow-family effects have no color.
        assert!(!led_effect_info(0x01).unwrap().speed);
        assert!(!led_effect_info(0x03).unwrap().color);
        assert!(!led_effect_info(0x0f).unwrap().color);
        assert!(led_effect_info(0x02).unwrap().color);
        assert!(led_effect_info(0x99).is_none());
    }

    #[test]
    fn led_params_round_trip_and_flag_filtering() {
        let mut block = [0u8; LED_BLOCK_LEN];
        block[LED_EFFECT_ID_OFFSET] = 0x02;
        assert!(set_led_params(
            &mut block,
            0x02,
            LedParams {
                brightness: 3,
                speed: 2,
                color: 5
            }
        ));
        assert_eq!(led_effect_id(&block), Some(0x02));
        assert_eq!(
            led_params(&block, 0x02),
            Some(LedParams {
                brightness: 3,
                speed: 2,
                color: 5
            })
        );
        // Rainbow (0x03) ignores color writes: existing nibble preserved.
        let slot = led_effect_slot_offset(0x03).unwrap();
        block[slot + 1] = 0x20;
        assert!(set_led_params(
            &mut block,
            0x03,
            LedParams {
                brightness: 1,
                speed: 1,
                color: 7
            }
        ));
        assert_eq!(led_params(&block, 0x03).unwrap().color, 0);
        assert_eq!(led_params(&block, 0x03).unwrap().speed, 1);
        // Custom brightness lives in the 0x75 low nibble, high bits kept.
        block[LED_SELF_DEFINE_BRIGHTNESS_OFFSET] = 0xa0;
        assert!(set_led_params(
            &mut block,
            LED_EFFECT_SELF_DEFINE,
            LedParams {
                brightness: 3,
                speed: 4,
                color: 6
            }
        ));
        assert_eq!(block[LED_SELF_DEFINE_BRIGHTNESS_OFFSET], 0xa3);
        assert_eq!(
            led_params(&block, LED_EFFECT_SELF_DEFINE)
                .unwrap()
                .brightness,
            3
        );
        // OFF has no parameters.
        assert!(led_params(&block, LED_EFFECT_OFF).is_none());
        assert!(!set_led_params(
            &mut block,
            LED_EFFECT_OFF,
            LedParams {
                brightness: 1,
                speed: 1,
                color: 1
            }
        ));
    }

    #[test]
    fn special_modes_have_no_effect_slot() {
        assert_eq!(led_effect_slot_offset(LED_EFFECT_OFF), None);
        assert_eq!(led_effect_slot_offset(LED_EFFECT_SELF_DEFINE), None);
        assert_eq!(led_effect_slot_offset(0x13), None);
        assert_eq!(led_effect_slot_offset(0xff), None);
    }
    #[test]
    fn vk_hid_table_matches_known_pairs() {
        // Plain-key encodings: B, Esc, and F1 usages.
        assert_eq!(vk_to_hid_usage(0x42), Some(0x05)); // VK_B -> HID B
        assert_eq!(vk_to_hid_usage(0x1b), Some(0x29)); // VK_ESCAPE -> HID Esc
        assert_eq!(vk_to_hid_usage(0x70), Some(0x3a)); // VK_F1 -> HID F1
        assert_eq!(hid_usage_to_vk(0x05), Some(0x42));
        assert_eq!(vk_to_hid_usage(0), None);
    }
}
