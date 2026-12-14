#![allow(dead_code)]
//! Minimal HID transport for the K681 config interface.
//!
//! All traffic shares one connection to interface 1, serialized through a
//! mutex: the firmware answers one feature exchange at a time, so config
//! operations and streamed music frames must never interleave on separate
//! handles (responses would cross and look like a missing device). The
//! handle opens lazily on first use, is verified against the LED-block
//! signature, and is dropped after any failed operation so the next one
//! reopens it. The blocking I/O stays easy to move onto a background
//! executor from the GPUI layer.

use super::protocol::{
    COLOR_GROUP_BODY_LEN, CONFIG_INTERFACE_NUMBER, Command, DEFAULT_COLOR_GROUP, HDR_COMMAND,
    HDR_LENGTH_HI, HDR_LENGTH_LO, HDR_PAGE_COUNT, HDR_PAGE_INDEX, HDR_PARAM, HDR_REPORT_ID,
    HDR_RESERVED, HEADER_LEN, LED_BLOCK_LEN, LED_MARKER, LED_MARKER_OFFSET, MATRIX_LAYER_COUNT,
    MATRIX_LEN, MUSIC_FRAME_LEN, PACKET_LEN, PAGE_COUNT_ONE, PAGE_INDEX_FIRST, PARAM_NONE,
    PRODUCT_ID, REPORT_ID, RGB_TABLE_LEN, VENDOR_ID, VENDOR_USAGE_PAGE,
};
use hidapi::HidApi;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

#[derive(Debug)]
pub struct K681Device {
    vendor: &'static str,
    product: &'static str,
}

#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    /// No device matching the K681 VID/PID on the config interface.
    #[error("K681 config interface not found")]
    NoDevice,
    /// A device matched the VID/PID but its LED block lacks the K681
    /// signature, so traffic to it is refused.
    #[error("device did not answer as a K681 (LED block signature mismatch)")]
    WrongDevice,
    /// The config interface exists but cannot be opened (Linux
    /// hidraw permissions).
    #[error(
        "# cannot open the K681 config interface (permission denied). \
         On Linux run:\n\
         echo 'SUBSYSTEM==\"hidraw\", ATTRS{{idVendor}}==\"258a\", \
         ATTRS{{idProduct}}==\"010c\", TAG+=\"uaccess\"' \
         | sudo tee /etc/udev/rules.d/70-mauvewyrm.rules \
         && sudo udevadm control --reload-rules && sudo udevadm trigger\n\
         # then replug the keyboard"
    )]
    PermissionDenied,
    #[error("HID: {0}")]
    Hid(#[from] hidapi::HidError),
    #[error("invalid HID report")]
    InvalidReport,
    #[error("wrong report length: expected {expected} bytes, got {actual}")]
    WrongLength { expected: usize, actual: usize },
}

pub type Result<T> = std::result::Result<T, TransportError>;

/// Whether an enumerated entry sits on the K681 config interface.
fn is_config_interface(d: &hidapi::DeviceInfo) -> bool {
    d.vendor_id() == VENDOR_ID
        && d.product_id() == PRODUCT_ID
        && (d.interface_number() == CONFIG_INTERFACE_NUMBER || d.usage_page() == VENDOR_USAGE_PAGE)
}

/// Open the config interface and verify the K681 LED-block signature.
///
/// Windows exposes every top-level HID collection of an interface as
/// its own device path, and only one of them accepts the config
/// feature report (the others fail with "Incorrect function"), so
/// each candidate is tried in turn. Callers must hold the connection
/// lock (see [`with_device`]).
fn open_verified_device() -> Result<hidapi::HidDevice> {
    let api = HidApi::new()?;
    let mut failure = TransportError::NoDevice;
    for info in api.device_list().filter(|d| is_config_interface(d)) {
        match open_and_verify(&api, info) {
            Ok(dev) => return Ok(dev),
            // A signature mismatch says more than a later collection
            // refusing the report, so keep it; a permission error
            // is next most specific.
            Err(e) => {
                if !matches!(
                    failure,
                    TransportError::WrongDevice | TransportError::PermissionDenied
                ) {
                    failure = e;
                }
            }
        }
    }
    Err(failure)
}

fn is_permission_error(e: &hidapi::HidError) -> bool {
    match e {
        hidapi::HidError::IoError { error } => error.kind() == std::io::ErrorKind::PermissionDenied,
        hidapi::HidError::HidApiError { message } => {
            let m = message.to_lowercase();
            m.contains("permission denied") || m.contains("access is denied")
        }
        _ => false,
    }
}

fn open_and_verify(api: &HidApi, info: &hidapi::DeviceInfo) -> Result<hidapi::HidDevice> {
    let dev = info.open_device(api).map_err(|e| {
        if is_permission_error(&e) {
            TransportError::PermissionDenied
        } else {
            e.into()
        }
    })?;
    // The VID/PID is a generic OEM pairing shared by many keyboards.
    // Verify the K681 LED-block signature before any traffic so writes
    // aimed at a look-alike device are refused instead of corrupting it.
    let report = feature_exchange_on(
        &dev,
        Command::Led,
        PARAM_NONE,
        PAGE_COUNT_ONE,
        PAGE_INDEX_FIRST,
        LED_BLOCK_LEN as u16,
    )?;
    if !led_block_valid(extract_body(&report, LED_BLOCK_LEN)?) {
        return Err(TransportError::WrongDevice);
    }
    Ok(dev)
}

/// The one shared connection, opened lazily and verified on first use.
fn connection() -> &'static Mutex<Option<hidapi::HidDevice>> {
    static CONNECTION: OnceLock<Mutex<Option<hidapi::HidDevice>>> = OnceLock::new();
    CONNECTION.get_or_init(|| Mutex::new(None))
}

/// Run `f` against the shared device with the connection lock held for the
/// whole operation, so exchanges never interleave. A failed operation
/// drops the handle; the next one reopens and re-verifies it.
fn with_device<T>(f: impl FnOnce(&hidapi::HidDevice) -> Result<T>) -> Result<T> {
    let mut guard = connection()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.is_none() {
        *guard = Some(open_verified_device()?);
    }
    let dev = guard.as_ref().expect("connection just opened");
    match f(dev) {
        Ok(value) => Ok(value),
        Err(e) => {
            *guard = None;
            Err(e)
        }
    }
}

/// Cheap presence check (descriptor enumeration only, no HID exchange):
/// returns the product string when a matching device is attached.
pub fn detect_k681() -> Option<String> {
    let api = HidApi::new().ok()?;
    let info = api.device_list().find(|d| is_config_interface(d))?;
    Some(info.product_string().unwrap_or("K681").to_string())
}

/// LED block signature check (trailing `5A A5` marker).
fn led_block_valid(body: &[u8]) -> bool {
    body.len() >= LED_MARKER_OFFSET + LED_MARKER.len()
        && body[LED_MARKER_OFFSET..LED_MARKER_OFFSET + LED_MARKER.len()] == LED_MARKER
}

/// Issue a read command and return the full 520-byte response.
///
/// `cmd` names the write command; the read flag is applied here. The command
/// byte is *not* the report id, even when both happen to be `0x06`.
pub fn feature_exchange(
    cmd: Command,
    param: u8,
    pages: u8,
    page: u8,
    plen: u16,
) -> Result<Vec<u8>> {
    with_device(|dev| feature_exchange_on(dev, cmd, param, pages, page, plen))
}

fn feature_exchange_on(
    dev: &hidapi::HidDevice,
    cmd: Command,
    param: u8,
    pages: u8,
    page: u8,
    plen: u16,
) -> Result<Vec<u8>> {
    let mut request = vec![0u8; PACKET_LEN];
    request[HDR_REPORT_ID] = REPORT_ID;
    request[HDR_COMMAND] = cmd.read_byte();
    request[HDR_PARAM] = param;
    request[HDR_RESERVED] = 0;
    request[HDR_PAGE_COUNT] = pages;
    request[HDR_PAGE_INDEX] = page;
    let [length_lo, length_hi] = plen.to_le_bytes();
    request[HDR_LENGTH_LO] = length_lo;
    request[HDR_LENGTH_HI] = length_hi;

    dev.send_feature_report(&request)?;

    // Give the firmware time to answer.
    thread::sleep(Duration::from_millis(50));

    let mut response = vec![0u8; PACKET_LEN];
    response[HDR_REPORT_ID] = REPORT_ID;
    dev.get_feature_report(&mut response)?;

    Ok(response)
}

fn build_write_request(cmd: Command, param: u8, data: &[u8]) -> Vec<u8> {
    build_write_request_paged(cmd, param, PAGE_COUNT_ONE, PAGE_INDEX_FIRST, data)
}

fn build_write_request_paged(cmd: Command, param: u8, pages: u8, page: u8, data: &[u8]) -> Vec<u8> {
    let mut request = vec![0u8; PACKET_LEN];
    request[HDR_REPORT_ID] = REPORT_ID;
    request[HDR_COMMAND] = cmd.write_byte();
    request[HDR_PARAM] = param;
    request[HDR_RESERVED] = 0;
    request[HDR_PAGE_COUNT] = pages;
    request[HDR_PAGE_INDEX] = page;
    let plen = data.len() as u16;
    let [length_lo, length_hi] = plen.to_le_bytes();
    request[HDR_LENGTH_LO] = length_lo;
    request[HDR_LENGTH_HI] = length_hi;
    request[HEADER_LEN..HEADER_LEN + data.len()].copy_from_slice(data);
    request
}

fn write_command(cmd: Command, param: u8, data: &[u8]) -> Result<()> {
    let request = build_write_request(cmd, param, data);
    with_device(|dev| {
        dev.send_feature_report(&request)?;

        thread::sleep(Duration::from_millis(50));

        let mut response = vec![0u8; PACKET_LEN];
        response[HDR_REPORT_ID] = REPORT_ID;
        dev.get_feature_report(&mut response)?;

        Ok(())
    })
}

fn extract_body(report: &[u8], len: usize) -> Result<&[u8]> {
    report
        .get(HEADER_LEN..HEADER_LEN + len)
        .ok_or(TransportError::InvalidReport)
}

fn read_body(cmd: Command, param: u8, len: usize) -> Result<Vec<u8>> {
    let report = feature_exchange(cmd, param, PAGE_COUNT_ONE, PAGE_INDEX_FIRST, len as u16)?;
    Ok(extract_body(&report, len)?.to_vec())
}

fn write_body(cmd: Command, param: u8, data: &[u8], expected_len: usize) -> Result<()> {
    if data.len() != expected_len {
        return Err(TransportError::WrongLength {
            expected: expected_len,
            actual: data.len(),
        });
    }
    write_command(cmd, param, data)
}

pub fn read_matrix(layer: u8) -> Result<Vec<u8>> {
    read_body(Command::Matrix, layer, MATRIX_LEN)
}

pub fn read_led() -> Result<Vec<u8>> {
    read_body(Command::Led, PARAM_NONE, LED_BLOCK_LEN)
}

pub fn read_rgb() -> Result<Vec<u8>> {
    read_body(Command::RgbTable, PARAM_NONE, RGB_TABLE_LEN)
}

/// Read the per-key color table (`0x86`). The body is three 128-byte
/// color planes at offsets 0, 126 and 252.
pub fn read_color_groups() -> Result<Vec<u8>> {
    read_body(
        Command::ColorGroup,
        DEFAULT_COLOR_GROUP,
        COLOR_GROUP_BODY_LEN,
    )
}

pub fn is_connected() -> bool {
    with_device(|_| Ok(())).is_ok()
}

pub fn read_all_matrix() -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(MATRIX_LEN * usize::from(MATRIX_LAYER_COUNT));
    for layer in 0..MATRIX_LAYER_COUNT {
        out.extend_from_slice(&read_matrix(layer)?);
    }
    Ok(out)
}

pub fn write_matrix(layer: u8, data: &[u8]) -> Result<()> {
    write_body(Command::Matrix, layer, data, MATRIX_LEN)
}

pub fn write_led(data: &[u8]) -> Result<()> {
    write_body(Command::Led, PARAM_NONE, data, LED_BLOCK_LEN)
}

pub fn write_all_matrix(data: &[u8]) -> Result<()> {
    let expected = MATRIX_LEN * usize::from(MATRIX_LAYER_COUNT);
    if data.len() != expected {
        return Err(TransportError::WrongLength {
            expected,
            actual: data.len(),
        });
    }
    for layer in 0..MATRIX_LAYER_COUNT {
        let start = usize::from(layer) * MATRIX_LEN;
        write_matrix(layer, &data[start..start + MATRIX_LEN])?;
    }
    Ok(())
}

pub const FACTORY_LAYER0: [u8; 512] = [
    0, 0, 0, 41, 0, 0, 0, 53, 0, 0, 0, 43, 0, 0, 0, 57, 0, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 30, 0, 0, 0, 20, 0, 0, 0, 4, 0, 0, 0, 29, 0, 8, 0, 0, 0, 0, 0, 58, 0, 0, 0, 31, 0, 0, 0, 26,
    0, 0, 0, 22, 0, 0, 0, 27, 0, 4, 0, 0, 0, 0, 0, 59, 0, 0, 0, 32, 0, 0, 0, 8, 0, 0, 0, 7, 0, 0,
    0, 6, 0, 0, 0, 0, 0, 0, 0, 60, 0, 0, 0, 33, 0, 0, 0, 21, 0, 0, 0, 9, 0, 0, 0, 25, 0, 0, 0, 0,
    0, 0, 0, 61, 0, 0, 0, 34, 0, 0, 0, 23, 0, 0, 0, 10, 0, 0, 0, 5, 0, 0, 0, 44, 0, 0, 0, 62, 0, 0,
    0, 35, 0, 0, 0, 28, 0, 0, 0, 11, 0, 0, 0, 17, 0, 0, 0, 0, 0, 0, 0, 63, 0, 0, 0, 36, 0, 0, 0,
    24, 0, 0, 0, 13, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0, 64, 0, 0, 0, 37, 0, 0, 0, 12, 0, 0, 0, 14,
    0, 0, 0, 54, 0, 64, 0, 0, 0, 0, 0, 65, 0, 0, 0, 38, 0, 0, 0, 18, 0, 0, 0, 15, 0, 0, 0, 55, 13,
    0, 0, 0, 0, 0, 0, 66, 0, 0, 0, 39, 0, 0, 0, 19, 0, 0, 0, 51, 0, 0, 0, 56, 0, 16, 0, 0, 0, 0, 0,
    67, 0, 0, 0, 45, 0, 0, 0, 47, 0, 0, 0, 52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 68, 0, 0, 0, 46, 0,
    0, 0, 48, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 69, 0, 0, 0, 42, 0, 0, 0, 49, 0, 0, 0,
    40, 0, 32, 0, 0, 0, 0, 0, 80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 82, 0,
    0, 0, 81, 7, 0, 0, 20, 0, 0, 0, 73, 0, 0, 0, 76, 0, 0, 0, 75, 0, 0, 0, 78, 0, 0, 0, 79, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 90, 165,
];
pub const FACTORY_LAYER1: [u8; 512] = [
    7, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 18, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0,
    5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 1, 2, 0, 1, 148, 7, 0, 0, 6, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 2, 35, 7, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 2, 0, 1, 146, 7, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1,
    131, 0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 10, 0, 0, 0, 0, 7, 0, 0, 11, 2, 0, 0, 182, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 181, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 205, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0,
    17, 2, 0, 0, 183, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 226, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 71, 0, 0, 0, 72, 0, 0, 0, 0, 2, 0, 0, 234, 0, 0, 0, 0, 0, 0, 0,
    74, 0, 0, 0, 70, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 233, 0, 0, 0, 0, 0, 0, 0, 77, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 138, 8, 7, 0, 0, 0, 0, 0, 0, 8, 2, 0, 0, 0, 0, 0, 0, 8, 4, 2, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 3, 1, 0, 8, 3, 2, 0, 0, 0, 0, 0, 8, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 4, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 90, 165,
];
pub const FACTORY_LAYER2: [u8; 512] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 90,
    165,
];
pub const FACTORY_LAYER3: [u8; 512] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 90,
    165,
];
pub const FACTORY_LED: [u8; 128] = [
    0, 3, 3, 2, 0, 0, 4, 4, 7, 0, 11, 32, 2, 0, 0, 0, 0, 0, 1, 0, 4, 4, 0, 255, 2, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 4, 71,
    4, 71, 4, 71, 4, 71, 4, 71, 4, 71, 4, 71, 4, 71, 4, 71, 4, 71, 4, 71, 4, 71, 4, 71, 4, 71, 4,
    71, 4, 71, 4, 71, 4, 71, 4, 71, 4, 71, 7, 71, 7, 71, 7, 68, 7, 68, 7, 68, 7, 68, 7, 68, 7, 68,
    7, 68, 4, 0, 4, 4, 4, 52, 4, 4, 4, 4, 90, 165,
];

pub const FACTORY_RGB: [u8; 512] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255,
    255, 255, 0, 255, 0, 255, 0, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255, 0, 0, 0, 255, 255,
    255, 0, 255, 0, 255, 0, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0,
    255, 0, 255, 0, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0, 255, 0,
    255, 0, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0, 255, 0, 255, 0,
    255, 255, 255, 255, 255, 255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0, 255, 0, 255, 0, 255,
    255, 255, 255, 255, 255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0, 255, 0, 255, 0, 255, 255,
    255, 255, 255, 255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0, 255, 0, 255, 0, 255, 255, 255,
    255, 255, 255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0, 255, 0, 255, 0, 255, 255, 255, 255,
    255, 255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0, 255, 0, 255, 0, 255, 255, 255, 255, 255,
    255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0, 255, 0, 255, 0, 255, 255, 255, 255, 255, 255, 0,
    0, 0, 255, 0, 0, 0, 255, 255, 255, 0, 255, 0, 255, 0, 255, 255, 255, 255, 255, 255, 0, 0, 0,
    255, 0, 0, 0, 255, 255, 255, 0, 255, 0, 255, 0, 255, 255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 90, 165, 0, 0, 0, 0,
];

pub fn write_rgb(data: &[u8]) -> Result<()> {
    write_body(Command::RgbTable, PARAM_NONE, data, RGB_TABLE_LEN)
}

/// Write the per-key color table (`0x06`). The body is three 128-byte
/// color planes at offsets 0, 126 and 252; only slots 0..=95 are used.
pub fn write_color_groups(data: &[u8]) -> Result<()> {
    write_body(
        Command::ColorGroup,
        DEFAULT_COLOR_GROUP,
        data,
        COLOR_GROUP_BODY_LEN,
    )
}

/// Write one music color frame (`0x08`): one RGB triplet per key slot.
pub fn write_music_frame(data: &[u8]) -> Result<()> {
    write_body(Command::ScreenParam, PARAM_NONE, data, MUSIC_FRAME_LEN)
}

const MACRO_PAGE_LEN: usize = 512;

/// Read one 512-byte macro page over an already-open device.
fn read_macro_page(dev: &hidapi::HidDevice, page: u8, pages: u8) -> Result<Vec<u8>> {
    let report = feature_exchange_on(
        dev,
        Command::Macro,
        PARAM_NONE,
        pages,
        page,
        MACRO_PAGE_LEN as u16,
    )?;
    Ok(extract_body(&report, MACRO_PAGE_LEN)?.to_vec())
}

/// Read the full macro blob. The total length is derived from page 0's
/// header pairs (see `macros::blob_len`), then the remaining pages are
/// fetched with the correct page count.
pub fn read_macro_blob() -> Result<Vec<u8>> {
    with_device(read_macro_blob_on)
}

fn read_macro_blob_on(dev: &hidapi::HidDevice) -> Result<Vec<u8>> {
    // Probe page 0 first; its header pairs give the true blob length.
    // If the probe itself fails (firmware may reject a placeholder page
    // count), fall back to reading the 0x1000-byte default size.
    if let Ok(first) = read_macro_page(dev, 0, 1) {
        let total = super::macros::blob_len(&first).min(super::protocol::MACRO_MAX_LEN);
        if total <= MACRO_PAGE_LEN {
            return Ok(first[..total].to_vec());
        }
        let pages = total.div_ceil(MACRO_PAGE_LEN) as u8;
        let mut blob = first;
        for page in 1..pages {
            let chunk = read_macro_page(dev, page, pages)?;
            let take = (total - blob.len()).min(MACRO_PAGE_LEN);
            blob.extend_from_slice(&chunk[..take]);
        }
        blob.truncate(total);
        return Ok(blob);
    }
    let mut blob = Vec::with_capacity(0x1000);
    for page in 0..8u8 {
        blob.extend_from_slice(&read_macro_page(dev, page, 8)?);
    }
    let total = super::macros::blob_len(&blob).min(0x1000);
    blob.truncate(total);
    Ok(blob)
}

/// Write the full macro blob in 512-byte pages (`SetMacro` paging).
pub fn write_macro_blob(data: &[u8]) -> Result<()> {
    with_device(|dev| write_macro_blob_on(dev, data))
}

fn write_macro_blob_on(dev: &hidapi::HidDevice, data: &[u8]) -> Result<()> {
    let pages = if data.is_empty() {
        1
    } else {
        data.len().div_ceil(MACRO_PAGE_LEN)
    } as u8;
    for page in 0..pages {
        let start = page as usize * MACRO_PAGE_LEN;
        let end = (start + MACRO_PAGE_LEN).min(data.len());
        let chunk = if start < data.len() {
            &data[start..end]
        } else {
            &[][..]
        };
        let request = build_write_request_paged(Command::Macro, PARAM_NONE, pages, page, chunk);
        dev.send_feature_report(&request)?;
        thread::sleep(Duration::from_millis(50));
        let mut response = vec![0u8; PACKET_LEN];
        response[HDR_REPORT_ID] = REPORT_ID;
        dev.get_feature_report(&mut response)?;
    }
    Ok(())
}

/// Music frame writer for streaming.
///
/// Unlike [`write_music_frame`] (which sleeps 50ms and reads a response per
/// call, fine for one-off writes), frames here are fire-and-forget through
/// the shared connection, so a stream can run at full frame rate without
/// per-frame overhead. Each send still takes the connection lock briefly,
/// so frames never interleave with a config exchange on another thread.
pub struct MusicWriter;

impl MusicWriter {
    /// Open (or reuse) the shared connection, verifying the device.
    pub fn open() -> Result<Self> {
        with_device(|_| Ok(()))?;
        Ok(Self)
    }

    pub fn write_frame(&self, data: &[u8]) -> Result<()> {
        if data.len() != MUSIC_FRAME_LEN {
            return Err(TransportError::WrongLength {
                expected: MUSIC_FRAME_LEN,
                actual: data.len(),
            });
        }
        let request = build_write_request(Command::ScreenParam, PARAM_NONE, data);
        with_device(|dev| {
            dev.send_feature_report(&request)?;
            Ok(())
        })
    }
}

pub fn reset_to_factory() -> Result<()> {
    let layers = [
        &FACTORY_LAYER0,
        &FACTORY_LAYER1,
        &FACTORY_LAYER2,
        &FACTORY_LAYER3,
    ];
    for (layer, data) in layers.into_iter().enumerate() {
        write_matrix(layer as u8, &data[..])?;
    }
    write_led(&FACTORY_LED)?;
    write_rgb(&FACTORY_RGB)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::protocol::{
        LED_BLOCK_LEN, LED_EFFECT_ID_OFFSET, LED_EFFECT_SELF_DEFINE, LED_MARKER, LED_MARKER_OFFSET,
        MUSIC_FRAME_LEN, SELF_DEFINE_LED,
    };
    use super::{
        COLOR_GROUP_BODY_LEN, MATRIX_LEN, TransportError, is_permission_error, led_block_valid,
        write_all_matrix, write_color_groups, write_music_frame,
    };

    #[test]
    fn permission_errors_are_detected() {
        let io_perm = hidapi::HidError::IoError {
            error: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        };
        assert!(is_permission_error(&io_perm));
        let io_other = hidapi::HidError::IoError {
            error: std::io::Error::from(std::io::ErrorKind::NotFound),
        };
        assert!(!is_permission_error(&io_other));
        let msg = hidapi::HidError::HidApiError {
            message: "Failed to open a device with path '/dev/hidraw2': Permission denied".into(),
        };
        assert!(is_permission_error(&msg));
        let other = hidapi::HidError::HidApiError {
            message: "HidD_SetFeature: Incorrect function".into(),
        };
        assert!(!is_permission_error(&other));
    }

    #[test]
    fn write_all_matrix_rejects_a_single_layer() {
        assert!(matches!(
            write_all_matrix(&[0u8; MATRIX_LEN]),
            Err(TransportError::WrongLength { .. })
        ));
    }

    #[test]
    fn write_all_matrix_rejects_wrong_total_length() {
        assert!(matches!(
            write_all_matrix(&[0u8; 1000]),
            Err(TransportError::WrongLength { .. })
        ));
    }

    #[test]
    fn led_block_validity_checks_marker() {
        let mut block = vec![0u8; LED_BLOCK_LEN];
        assert!(!led_block_valid(&block));
        block[LED_MARKER_OFFSET] = LED_MARKER[0];
        block[LED_MARKER_OFFSET + 1] = LED_MARKER[1];
        assert!(led_block_valid(&block));
        assert!(!led_block_valid(&block[..LED_MARKER_OFFSET]));
    }

    #[test]
    fn color_group_writer_rejects_wrong_length() {
        assert!(matches!(
            write_color_groups(&[0u8; COLOR_GROUP_BODY_LEN - 1]),
            Err(TransportError::WrongLength { .. })
        ));
    }

    #[test]
    fn music_frame_writer_rejects_wrong_length() {
        assert!(matches!(
            write_music_frame(&[0u8; MUSIC_FRAME_LEN - 1]),
            Err(TransportError::WrongLength { .. })
        ));
        assert!(matches!(
            write_music_frame(&[0u8; MUSIC_FRAME_LEN + 1]),
            Err(TransportError::WrongLength { .. })
        ));
    }

    #[test]
    fn self_define_payload_has_the_expected_marker_and_effect() {
        assert_eq!(
            SELF_DEFINE_LED[LED_EFFECT_ID_OFFSET],
            LED_EFFECT_SELF_DEFINE
        );
        assert_eq!(&SELF_DEFINE_LED[LED_MARKER_OFFSET..], &LED_MARKER);
    }
}
