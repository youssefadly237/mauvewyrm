#![allow(dead_code)]
//! Minimal HID transport for the K681 config interface.
//!
//! The transport is deliberately stateless: each operation opens interface 1 by
//! VID/PID, sends the 520-byte feature report, and closes the handle again.
//! This mirrors the reverse-engineered Python probe and keeps the blocking I/O
//! easy to move onto a background executor from the GPUI layer.

use hidapi::HidApi;
use std::thread;
use std::time::Duration;

pub const VID: u16 = 0x258a;
pub const PID: u16 = 0x010c;
pub const CONFIG_INTERFACE: i32 = 1;
pub const REPORT_ID: u8 = 6;
pub const PACKET_LEN: usize = 520;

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
            d.vendor_id() == VID
                && d.product_id() == PID
                && d.interface_number() == CONFIG_INTERFACE
        })
        .ok_or(TransportError::NoDevice)?;
    info.open_device(&api)
        .map_err(|e| TransportError::Hid(e.to_string()))
}

pub fn exchange(cmd: u8, param: u8, pages: u8, page: u8, plen: u16) -> Result<Vec<u8>> {
    let dev = open()?;
    let mut request = vec![0u8; PACKET_LEN];
    request[0] = REPORT_ID;
    request[1] = cmd | 0x80;
    request[2] = param;
    request[3] = 0;
    request[4] = pages;
    request[5] = page;
    request[6] = (plen & 0xff) as u8;
    request[7] = ((plen >> 8) & 0xff) as u8;

    dev.send_feature_report(&request)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    // Give the firmware time to answer, like the Python probe.
    thread::sleep(Duration::from_millis(50));

    let mut response = vec![0u8; PACKET_LEN];
    response[0] = REPORT_ID;
    dev.get_feature_report(&mut response)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    Ok(response)
}

pub fn read_matrix(layer: u8) -> Result<Vec<u8>> {
    let report = exchange(0x03, layer, 1, 0, 512)?;
    if report.len() < 8 + 512 {
        return Err(TransportError::InvalidReport);
    }
    Ok(report[8..8 + 512].to_vec())
}

pub fn read_led() -> Result<Vec<u8>> {
    let report = exchange(0x04, 0, 1, 0, 128)?;
    if report.len() < 8 + 128 {
        return Err(TransportError::InvalidReport);
    }
    Ok(report[8..8 + 128].to_vec())
}

pub fn read_rgb() -> Result<Vec<u8>> {
    let report = exchange(0x0a, 0, 1, 0, 512)?;
    if report.len() < 8 + 512 {
        return Err(TransportError::InvalidReport);
    }
    Ok(report[8..8 + 512].to_vec())
}

pub fn read_all_matrix() -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(2048);
    for layer in 0..4 {
        let data = read_matrix(layer)?;
        out.extend_from_slice(&data);
    }
    Ok(out)
}

pub fn write_matrix(layer: u8, data: &[u8]) -> Result<()> {
    if data.len() != 512 {
        return Err(TransportError::InvalidReport);
    }
    let dev = open()?;
    let mut request = vec![0u8; PACKET_LEN];
    request[0] = REPORT_ID;
    request[1] = 0x03;
    request[2] = layer;
    request[3] = 0;
    request[4] = 1;
    request[5] = 0;
    request[6] = 0x00;
    request[7] = 0x02; // plen 512 little-endian
    request[8..8 + data.len()].copy_from_slice(data);

    dev.send_feature_report(&request)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    thread::sleep(Duration::from_millis(50));

    let mut response = vec![0u8; PACKET_LEN];
    response[0] = REPORT_ID;
    dev.get_feature_report(&mut response)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    Ok(())
}

pub fn write_led(data: &[u8]) -> Result<()> {
    if data.len() != 128 {
        return Err(TransportError::InvalidReport);
    }
    let dev = open()?;
    let mut request = vec![0u8; PACKET_LEN];
    request[0] = REPORT_ID;
    request[1] = 0x04;
    request[2] = 0;
    request[3] = 0;
    request[4] = 1;
    request[5] = 0;
    request[6] = 0x80;
    request[7] = 0x00;
    request[8..8 + data.len()].copy_from_slice(data);

    dev.send_feature_report(&request)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    thread::sleep(Duration::from_millis(50));

    let mut response = vec![0u8; PACKET_LEN];
    response[0] = REPORT_ID;
    dev.get_feature_report(&mut response)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    Ok(())
}

pub fn write_all_matrix(data: &[u8]) -> Result<()> {
    if data.len() != 2048 {
        return Err(TransportError::InvalidReport);
    }
    for layer in 0..4u8 {
        let start = usize::from(layer) * 512;
        write_matrix(layer, &data[start..start + 512])?;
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
    7, 68, 4, 4, 4, 4, 4, 52, 4, 4, 4, 4, 90, 165,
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
    if data.len() != 512 {
        return Err(TransportError::InvalidReport);
    }
    let dev = open()?;
    let mut request = vec![0u8; PACKET_LEN];
    request[0] = REPORT_ID;
    request[1] = 0x0a;
    request[2] = 0;
    request[3] = 0;
    request[4] = 1;
    request[5] = 0;
    request[6] = 0x00;
    request[7] = 0x02; // plen 512 little-endian
    request[8..8 + data.len()].copy_from_slice(data);

    dev.send_feature_report(&request)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    std::thread::sleep(std::time::Duration::from_millis(50));

    let mut response = vec![0u8; PACKET_LEN];
    response[0] = REPORT_ID;
    dev.get_feature_report(&mut response)
        .map_err(|e| TransportError::Hid(e.to_string()))?;

    Ok(())
}

pub fn reset_to_factory() -> Result<()> {
    write_matrix(0, &FACTORY_LAYER0)?;
    write_matrix(1, &FACTORY_LAYER1)?;
    write_matrix(2, &FACTORY_LAYER2)?;
    write_matrix(3, &FACTORY_LAYER3)?;
    write_led(&FACTORY_LED)?;
    write_rgb(&FACTORY_RGB)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{TransportError, write_all_matrix};

    #[test]
    fn write_all_matrix_rejects_a_single_layer() {
        assert!(matches!(
            write_all_matrix(&[0u8; 512]),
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
}
