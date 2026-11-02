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
    exchange(0x03, layer, 1, 0, 128)
}

pub fn read_led() -> Result<Vec<u8>> {
    exchange(0x04, 0, 1, 0, 128)
}

pub fn read_all_matrix() -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(512);
    for layer in 0..4 {
        let data = read_matrix(layer)?;
        out.extend_from_slice(&data);
    }
    Ok(out)
}

pub fn write_matrix(layer: u8, data: &[u8]) -> Result<()> {
    if data.len() != 128 {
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
    request[6] = 0x80;
    request[7] = 0x00;
    request[8..].copy_from_slice(data);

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
    request[8..].copy_from_slice(data);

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
    if data.len() != 512 {
        return Err(TransportError::InvalidReport);
    }
    for layer in 0..4u8 {
        let start = usize::from(layer) * 128;
        write_matrix(layer, &data[start..start + 128])?;
    }
    Ok(())
}
