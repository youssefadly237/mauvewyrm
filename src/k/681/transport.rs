#![allow(dead_code)]
//! Minimal HID transport for the K681 config interface.
//!
//! The transport is deliberately stateless: each operation opens interface 1 by
//! VID/PID, sends the 520-byte feature report, and closes the handle again.
//! The blocking I/O stays easy to move onto a background executor from the
//! GPUI layer.

use super::protocol::{
    COLOR_GROUP_BODY_LEN, CONFIG_INTERFACE_NUMBER, Command, DEFAULT_COLOR_GROUP, HDR_COMMAND,
    HDR_LENGTH_HI, HDR_LENGTH_LO, HDR_PAGE_COUNT, HDR_PAGE_INDEX, HDR_PARAM, HDR_REPORT_ID,
    HDR_RESERVED, HEADER_LEN, LED_BLOCK_LEN, LED_MARKER, LED_MARKER_OFFSET, MATRIX_LAYER_COUNT,
    MATRIX_LEN, MUSIC_FRAME_LEN, PACKET_LEN, PAGE_COUNT_ONE, PAGE_INDEX_FIRST, PARAM_NONE,
    PRODUCT_ID, REPORT_ID, RGB_TABLE_LEN, VENDOR_ID,
};
use hidapi::HidApi;
use std::thread;
use std::time::Duration;

#[derive(Debug)]
pub struct K681Device {
    vendor: &'static str,
    product: &'static str,
}

#[derive(Debug, Clone)]
pub enum TransportError {
    NoDevice,
    Hid(String),
    InvalidReport,
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoDevice => write!(f, "K681 config interface not found"),
            Self::Hid(s) => write!(f, "HID: {s}"),
            Self::InvalidReport => write!(f, "invalid HID report"),
        }
    }
}

impl std::error::Error for TransportError {}

pub type Result<T> = std::result::Result<T, TransportError>;

fn open() -> Result<hidapi::HidDevice> {
    let api = HidApi::new().map_err(|e| TransportError::Hid(e.to_string()))?;
    let info = api
        .device_list()
        .find(|d| {
            d.vendor_id() == VENDOR_ID
                && d.product_id() == PRODUCT_ID
                && d.interface_number() == CONFIG_INTERFACE_NUMBER
        })
        .ok_or(TransportError::NoDevice)?;
    let dev = info
        .open_device(&api)
        .map_err(|e| TransportError::Hid(e.to_string()))?;
    // The VID/PID is a generic OEM pairing shared by many keyboards.
    // Verify the K681 LED-block signature before any traffic so writes
    // aimed at a look-alike device are refused instead of corrupting it.
    let report = exchange_on(
        &dev,
        Command::Led,
        PARAM_NONE,
        PAGE_COUNT_ONE,
        PAGE_INDEX_FIRST,
        LED_BLOCK_LEN as u16,
    )?;
    if !led_block_valid(body(&report, LED_BLOCK_LEN)?) {
        return Err(TransportError::NoDevice);
    }
    Ok(dev)
}

/// Cheap presence check (descriptor enumeration only, no HID exchange):
/// returns the product string when a matching device is attached.
pub fn detect_k681() -> Option<String> {
    let api = HidApi::new().ok()?;
    let info = api.device_list().find(|d| {
        d.vendor_id() == VENDOR_ID
            && d.product_id() == PRODUCT_ID
            && d.interface_number() == CONFIG_INTERFACE_NUMBER
    })?;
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
pub fn exchange(cmd: Command, param: u8, pages: u8, page: u8, plen: u16) -> Result<Vec<u8>> {
    let dev = open()?;
    exchange_on(&dev, cmd, param, pages, page, plen)
}

fn exchange_on(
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

    dev.send_feature_report(&request)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    // Give the firmware time to answer.
    thread::sleep(Duration::from_millis(50));

    let mut response = vec![0u8; PACKET_LEN];
    response[HDR_REPORT_ID] = REPORT_ID;
    dev.get_feature_report(&mut response)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    Ok(response)
}

fn build_write_request(cmd: Command, param: u8, data: &[u8]) -> Vec<u8> {
    let mut request = vec![0u8; PACKET_LEN];
    request[HDR_REPORT_ID] = REPORT_ID;
    request[HDR_COMMAND] = cmd.write_byte();
    request[HDR_PARAM] = param;
    request[HDR_RESERVED] = 0;
    request[HDR_PAGE_COUNT] = PAGE_COUNT_ONE;
    request[HDR_PAGE_INDEX] = PAGE_INDEX_FIRST;
    let plen = data.len() as u16;
    let [length_lo, length_hi] = plen.to_le_bytes();
    request[HDR_LENGTH_LO] = length_lo;
    request[HDR_LENGTH_HI] = length_hi;
    request[HEADER_LEN..HEADER_LEN + data.len()].copy_from_slice(data);
    request
}

fn write_command(cmd: Command, param: u8, data: &[u8]) -> Result<()> {
    let dev = open()?;
    let request = build_write_request(cmd, param, data);

    dev.send_feature_report(&request)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    thread::sleep(Duration::from_millis(50));

    let mut response = vec![0u8; PACKET_LEN];
    response[HDR_REPORT_ID] = REPORT_ID;
    dev.get_feature_report(&mut response)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    Ok(())
}

fn body(report: &[u8], len: usize) -> Result<&[u8]> {
    report
        .get(HEADER_LEN..HEADER_LEN + len)
        .ok_or(TransportError::InvalidReport)
}

pub fn read_matrix(layer: u8) -> Result<Vec<u8>> {
    let report = exchange(
        Command::Matrix,
        layer,
        PAGE_COUNT_ONE,
        PAGE_INDEX_FIRST,
        MATRIX_LEN as u16,
    )?;
    Ok(body(&report, MATRIX_LEN)?.to_vec())
}

pub fn read_led() -> Result<Vec<u8>> {
    let report = exchange(
        Command::Led,
        PARAM_NONE,
        PAGE_COUNT_ONE,
        PAGE_INDEX_FIRST,
        LED_BLOCK_LEN as u16,
    )?;
    Ok(body(&report, LED_BLOCK_LEN)?.to_vec())
}

pub fn read_rgb() -> Result<Vec<u8>> {
    let report = exchange(
        Command::RgbTable,
        PARAM_NONE,
        PAGE_COUNT_ONE,
        PAGE_INDEX_FIRST,
        RGB_TABLE_LEN as u16,
    )?;
    Ok(body(&report, RGB_TABLE_LEN)?.to_vec())
}

/// Read the per-key color table (`0x86`). The body is three 128-byte
/// color planes at offsets 0, 126 and 252.
pub fn read_color_groups() -> Result<Vec<u8>> {
    let report = exchange(
        Command::ColorGroup,
        DEFAULT_COLOR_GROUP,
        PAGE_COUNT_ONE,
        PAGE_INDEX_FIRST,
        COLOR_GROUP_BODY_LEN as u16,
    )?;
    Ok(body(&report, COLOR_GROUP_BODY_LEN)?.to_vec())
}

pub fn is_connected() -> bool {
    open().is_ok()
}

pub fn read_all_matrix() -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(MATRIX_LEN * usize::from(MATRIX_LAYER_COUNT));
    for layer in 0..MATRIX_LAYER_COUNT {
        out.extend_from_slice(&read_matrix(layer)?);
    }
    Ok(out)
}

pub fn write_matrix(layer: u8, data: &[u8]) -> Result<()> {
    if data.len() != MATRIX_LEN {
        return Err(TransportError::InvalidReport);
    }
    write_command(Command::Matrix, layer, data)
}

pub fn write_led(data: &[u8]) -> Result<()> {
    if data.len() != LED_BLOCK_LEN {
        return Err(TransportError::InvalidReport);
    }
    write_command(Command::Led, PARAM_NONE, data)
}

pub fn write_all_matrix(data: &[u8]) -> Result<()> {
    let expected = MATRIX_LEN * usize::from(MATRIX_LAYER_COUNT);
    if data.len() != expected {
        return Err(TransportError::InvalidReport);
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
    if data.len() != RGB_TABLE_LEN {
        return Err(TransportError::InvalidReport);
    }
    write_command(Command::RgbTable, PARAM_NONE, data)
}

/// Write the per-key color table (`0x06`). The body is three 128-byte
/// color planes at offsets 0, 126 and 252; only slots 0..=95 are used.
pub fn write_color_groups(data: &[u8]) -> Result<()> {
    if data.len() != COLOR_GROUP_BODY_LEN {
        return Err(TransportError::InvalidReport);
    }
    write_command(Command::ColorGroup, DEFAULT_COLOR_GROUP, data)
}

/// Write one music color frame (`0x08`): one RGB triplet per key slot.
pub fn write_music_frame(data: &[u8]) -> Result<()> {
    if data.len() != MUSIC_FRAME_LEN {
        return Err(TransportError::InvalidReport);
    }
    write_command(Command::ScreenParam, PARAM_NONE, data)
}

/// Persistent-connection music frame writer for streaming.
///
/// Unlike [`write_music_frame`] (which opens the device, sleeps 50ms, and
/// reads a response per call, fine for one-off writes), this keeps the
/// device open and sends frames fire-and-forget, so a stream can run at
/// full frame rate without the per-frame open/sleep overhead.
pub struct MusicWriter {
    dev: hidapi::HidDevice,
}

impl MusicWriter {
    pub fn open() -> Result<Self> {
        Ok(Self { dev: open()? })
    }

    pub fn write_frame(&self, data: &[u8]) -> Result<()> {
        if data.len() != MUSIC_FRAME_LEN {
            return Err(TransportError::InvalidReport);
        }
        let request = build_write_request(Command::ScreenParam, PARAM_NONE, data);
        self.dev
            .send_feature_report(&request)
            .map_err(|e| TransportError::Hid(e.to_string()))?;
        Ok(())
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
        COLOR_GROUP_BODY_LEN, MATRIX_LEN, TransportError, led_block_valid, write_all_matrix,
        write_color_groups, write_music_frame,
    };

    #[test]
    fn write_all_matrix_rejects_a_single_layer() {
        assert!(matches!(
            write_all_matrix(&[0u8; MATRIX_LEN]),
            Err(TransportError::InvalidReport)
        ));
    }

    #[test]
    fn write_all_matrix_rejects_wrong_total_length() {
        assert!(matches!(
            write_all_matrix(&[0u8; 1000]),
            Err(TransportError::InvalidReport)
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
            Err(TransportError::InvalidReport)
        ));
    }

    #[test]
    fn music_frame_writer_rejects_wrong_length() {
        assert!(matches!(
            write_music_frame(&[0u8; MUSIC_FRAME_LEN - 1]),
            Err(TransportError::InvalidReport)
        ));
        assert!(matches!(
            write_music_frame(&[0u8; MUSIC_FRAME_LEN + 1]),
            Err(TransportError::InvalidReport)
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
