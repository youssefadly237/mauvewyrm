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
    BLUETOOTH_PRODUCT_ID, BLUETOOTH5_PRODUCT_ID, COLOR_GROUP_BODY_LEN, CONFIG_INTERFACE_NUMBER,
    Command, DEFAULT_COLOR_GROUP, DONGLE_CHUNK_LEN, DONGLE_CRC_FLAG, DONGLE_ERROR_BYTE,
    DONGLE_LEN_MASK, DONGLE_MUSIC_ARG_GROUPED, DONGLE_MUSIC_ARG_SINGLE, DONGLE_MUSIC_CMD,
    DONGLE_PACKET_LEN, DONGLE_PACKETS_MASK, DONGLE_PRODUCT_ID, DONGLE_REPORT_ID,
    DONGLE_STREAM_FLAG, DONGLE_USAGE_PAGE, DONGLE_VENDOR_ID, HDR_COMMAND, HDR_LENGTH_HI,
    HDR_LENGTH_LO, HDR_PAGE_COUNT, HDR_PAGE_INDEX, HDR_PARAM, HDR_REPORT_ID, HDR_RESERVED,
    HEADER_LEN, LED_BLOCK_LEN, LED_MARKER, LED_MARKER_OFFSET, MATRIX_LAYER_COUNT, MATRIX_LEN,
    MUSIC_FRAME_LEN, PACKET_LEN, PAGE_COUNT_ONE, PAGE_INDEX_FIRST, PARAM_NONE, PRODUCT_ID,
    REPORT_ID, RGB_TABLE_LEN, VENDOR_ID, VENDOR_USAGE_PAGE,
};
use hidapi::HidApi;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock};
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
         && echo 'SUBSYSTEM==\"hidraw\", ATTRS{{idVendor}}==\"3554\", \
         ATTRS{{idProduct}}==\"fa09\", TAG+=\"uaccess\"' \
         | sudo tee -a /etc/udev/rules.d/70-mauvewyrm.rules \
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
    /// The operation has no counterpart on the 2.4 GHz dongle transport.
    #[error("operation not supported over the 2.4 GHz dongle")]
    UnsupportedOnDongle,
    /// The keyboard is present over Bluetooth, which cannot be used
    /// to change settings (firmware limitation).
    #[error(
        "Settings can't be changed over Bluetooth due to a firmware \
         limitation. Switch the keyboard to wired USB or the 2.4 GHz \
         dongle instead"
    )]
    BluetoothUnsupported,
}

pub type Result<T> = std::result::Result<T, TransportError>;

/// The shared connection: the wired config interface, or the 2.4 GHz
/// dongle (20-byte packet protocol on its second interface).
enum Connection {
    Wired(hidapi::HidDevice),
    Dongle(hidapi::HidDevice),
}

/// Whether an enumerated entry sits on the K681 config interface.
fn is_config_interface(d: &hidapi::DeviceInfo) -> bool {
    d.vendor_id() == VENDOR_ID
        && d.product_id() == PRODUCT_ID
        && (d.interface_number() == CONFIG_INTERFACE_NUMBER || d.usage_page() == VENDOR_USAGE_PAGE)
}

/// Whether an enumerated entry sits on the dongle config interface.
fn is_dongle_interface(d: &hidapi::DeviceInfo) -> bool {
    d.vendor_id() == DONGLE_VENDOR_ID
        && d.product_id() == DONGLE_PRODUCT_ID
        && (d.interface_number() == CONFIG_INTERFACE_NUMBER || d.usage_page() == DONGLE_USAGE_PAGE)
}

/// Whether an enumerated entry sits on the Bluetooth vendor collection
/// (either the BT3.0 classic or BT5.0 BLE personality).
fn is_bluetooth_interface(d: &hidapi::DeviceInfo) -> bool {
    d.vendor_id() == DONGLE_VENDOR_ID
        && (d.product_id() == BLUETOOTH_PRODUCT_ID || d.product_id() == BLUETOOTH5_PRODUCT_ID)
        && d.usage_page() == DONGLE_USAGE_PAGE
}

fn failure_rank(e: &TransportError) -> u8 {
    match e {
        TransportError::WrongDevice => 3,
        TransportError::PermissionDenied => 2,
        TransportError::NoDevice => 0,
        _ => 1,
    }
}

/// Open the config interface and verify the K681 LED-block signature.
///
/// Windows exposes every top-level HID collection of an interface as
/// its own device path, and only one of them accepts the config
/// feature report (the others fail with "Incorrect function"), so
/// each candidate is tried in turn. Callers must hold the connection
/// lock (see [`with_device`]).
fn open_verified_device() -> Result<Connection> {
    let api = HidApi::new()?;
    let mut failure = TransportError::NoDevice;
    let note_failure = |e: TransportError, failure: &mut TransportError| {
        if failure_rank(&e) > failure_rank(failure) {
            *failure = e;
        }
    };
    // One open attempt per device path: enumeration repeats a path once
    // per top-level collection, and re-trying a dead dongle candidate
    // would burn seconds of read retries each time.
    let mut tried: std::collections::HashSet<String> = std::collections::HashSet::new();
    for info in api.device_list().filter(|d| is_config_interface(d)) {
        if !tried.insert(info.path().to_string_lossy().into_owned()) {
            continue;
        }
        match open_and_verify_wired(&api, info) {
            Ok(dev) => return Ok(Connection::Wired(dev)),
            Err(e) => note_failure(e, &mut failure),
        }
    }
    for info in api.device_list().filter(|d| is_dongle_interface(d)) {
        if !tried.insert(info.path().to_string_lossy().into_owned()) {
            continue;
        }
        match open_and_verify_dongle(&api, info) {
            Ok(dev) => return Ok(Connection::Dongle(dev)),
            Err(e) => note_failure(e, &mut failure),
        }
    }
    if failure_rank(&failure) <= 1 && api.device_list().any(is_bluetooth_interface) {
        return Err(TransportError::BluetoothUnsupported);
    }
    Err(failure)
}

fn open_candidate(api: &HidApi, info: &hidapi::DeviceInfo) -> Result<hidapi::HidDevice> {
    info.open_device(api).map_err(|e| {
        if is_permission_error(&e) {
            TransportError::PermissionDenied
        } else {
            e.into()
        }
    })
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

fn open_and_verify_wired(api: &HidApi, info: &hidapi::DeviceInfo) -> Result<hidapi::HidDevice> {
    let dev = open_candidate(api, info)?;
    // The VID/PID is a generic OEM pairing shared by many keyboards.
    // Verify the K681 LED-block signature before any traffic so writes
    // aimed at a look-alike device are refused instead of corrupting it.
    let report = wired_feature_exchange(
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

/// Quick liveness probe for a dongle candidate: one GetLED request,
/// succeed if its first response packet arrives promptly. A dongle
/// whose keyboard is asleep or on another transport never answers.
fn dongle_probe_present(dev: &hidapi::HidDevice) -> bool {
    let cmd = Command::Led.dongle_read_byte().unwrap();
    let request = dongle_packet(cmd, 1, 0, 0, &[]);
    if dongle_write_packet(dev, &request).is_err() {
        return false;
    }
    let deadline = std::time::Instant::now() + Duration::from_millis(DONGLE_PROBE_BUDGET_MS);
    while std::time::Instant::now() < deadline {
        let mut buf = [0u8; DONGLE_PACKET_LEN];
        match dev.read_timeout(&mut buf, DONGLE_PROBE_SLICE_MS) {
            Ok(n) if n >= 5 => {
                if buf[0] == DONGLE_REPORT_ID && buf[1] == cmd {
                    return true;
                }
            }
            Ok(_) => continue,
            Err(_) => return false,
        }
    }
    false
}

fn open_and_verify_dongle(api: &HidApi, info: &hidapi::DeviceInfo) -> Result<hidapi::HidDevice> {
    let dev = open_candidate(api, info)?;
    if !dongle_probe_present(&dev) {
        return Err(TransportError::InvalidReport);
    }
    let body = dongle_read_body(
        &dev,
        Command::Led.dongle_read_byte().unwrap(),
        0,
        LED_BLOCK_LEN,
    )?;
    if !led_block_valid(&body) {
        return Err(TransportError::WrongDevice);
    }
    Ok(dev)
}

/// The one shared connection, opened lazily and verified on first use.
fn connection() -> &'static Mutex<Option<Connection>> {
    static CONNECTION: OnceLock<Mutex<Option<Connection>>> = OnceLock::new();
    CONNECTION.get_or_init(|| Mutex::new(None))
}

/// Run `f` against the shared device with the connection lock held for the
/// whole operation, so exchanges never interleave. A failed operation
/// drops the handle; the next one reopens and re-verifies it.
fn with_device<T>(f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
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

/// Which transport a detected keyboard is reachable over.
pub enum DetectedDevice {
    Wired(String),
    Dongle(String),
    Bluetooth(String),
}

impl DetectedDevice {
    pub fn name(&self) -> &str {
        match self {
            Self::Wired(name) | Self::Dongle(name) | Self::Bluetooth(name) => name,
        }
    }
}

/// Whether the cached shared connection is the dongle transport.
pub fn connection_is_dongle() -> Option<bool> {
    connection()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()
        .map(|conn| matches!(conn, Connection::Dongle(_)))
}

/// Drop the cached shared connection (reopened on next use).
pub fn drop_connection() {
    *connection()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
}

/// Cheap presence check (descriptor enumeration only, no HID exchange).
pub fn detect_k681() -> Option<DetectedDevice> {
    let api = HidApi::new().ok()?;
    if let Some(info) = api.device_list().find(|d| is_config_interface(d)) {
        return Some(DetectedDevice::Wired(
            info.product_string().unwrap_or("K681").to_string(),
        ));
    }
    if let Some(info) = api.device_list().find(|d| is_dongle_interface(d)) {
        return Some(DetectedDevice::Dongle(
            info.product_string().unwrap_or("K681 dongle").to_string(),
        ));
    }
    let info = api.device_list().find(|d| is_bluetooth_interface(d))?;
    Some(DetectedDevice::Bluetooth(
        info.product_string()
            .unwrap_or("K681 Bluetooth")
            .to_string(),
    ))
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
    conn: &Connection,
    cmd: Command,
    param: u8,
    pages: u8,
    page: u8,
    plen: u16,
) -> Result<Vec<u8>> {
    match conn {
        Connection::Wired(dev) => wired_feature_exchange(dev, cmd, param, pages, page, plen),
        Connection::Dongle(dev) => {
            let Some(dcmd) = cmd.dongle_read_byte() else {
                return Err(TransportError::UnsupportedOnDongle);
            };
            let arg = if cmd == Command::Macro { page } else { param };
            let internal = cmd.dongle_body_len(plen as usize);
            let body = dongle_read_body(dev, dcmd, arg, internal)?;
            let mut response = vec![0u8; PACKET_LEN];
            response[HDR_REPORT_ID] = REPORT_ID;
            let take = body.len().min(plen as usize);
            response[HEADER_LEN..HEADER_LEN + take].copy_from_slice(&body[..take]);
            Ok(response)
        }
    }
}

fn wired_feature_exchange(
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

const DONGLE_PACKET_TIMEOUT_MS: i32 = 1000;
const DONGLE_PROBE_BUDGET_MS: u64 = 1200;
const DONGLE_PROBE_SLICE_MS: i32 = 300;
const DONGLE_DRAIN_LIMIT: usize = 64;
const DONGLE_READ_BUDGET: Duration = Duration::from_secs(5);
const DONGLE_READ_ATTEMPTS: usize = 3;
const DONGLE_WRITE_ATTEMPTS: usize = 6;
const DONGLE_RESPONSE_REREADS: usize = 19;
const DONGLE_WRITE_SETTLE_MS: u64 = 15;
const DONGLE_STREAM_SETTLE_MS: u64 = 2;
const DONGLE_MACRO_PAGE_MS: u64 = 100;

fn dongle_write_packet(dev: &hidapi::HidDevice, packet: &[u8; DONGLE_PACKET_LEN]) -> Result<()> {
    if dev.write(packet)? != DONGLE_PACKET_LEN {
        return Err(TransportError::InvalidReport);
    }
    Ok(())
}

fn dongle_checksum(packet: &[u8; DONGLE_PACKET_LEN]) -> u8 {
    packet[..DONGLE_PACKET_LEN - 1]
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte))
}

/// One 20-byte dongle packet: report id, cmd, packet count, index,
/// arg<<4|len, payload, byte-sum checksum in the last byte.
fn dongle_packet(
    cmd: u8,
    packets: u8,
    index: u8,
    arg: u8,
    chunk: &[u8],
) -> [u8; DONGLE_PACKET_LEN] {
    let mut packet = [0u8; DONGLE_PACKET_LEN];
    packet[0] = DONGLE_REPORT_ID;
    packet[1] = cmd;
    packet[2] = packets;
    packet[3] = index;
    packet[4] = ((arg & DONGLE_LEN_MASK) << 4) | chunk.len() as u8;
    packet[5..5 + chunk.len()].copy_from_slice(chunk);
    packet[DONGLE_PACKET_LEN - 1] = dongle_checksum(&packet);
    packet
}

enum DongleAck {
    Ok,
    Timeout,
    Crc,
    ReadErr,
}

/// Wait for one response packet matching `cmd` (other packets are
/// reread, as the dongle may deliver stale or unrelated reports).
fn dongle_wait_ack(dev: &hidapi::HidDevice, cmd: u8) -> DongleAck {
    for _ in 0..DONGLE_RESPONSE_REREADS {
        let mut buf = [0u8; DONGLE_PACKET_LEN];
        match dev.read_timeout(&mut buf, DONGLE_PACKET_TIMEOUT_MS) {
            Ok(0) => return DongleAck::Timeout,
            Ok(n) if n >= 5 => {
                if buf[0] == DONGLE_ERROR_BYTE {
                    return DongleAck::ReadErr;
                }
                if buf[0] != DONGLE_REPORT_ID {
                    continue;
                }
                if buf[2] & DONGLE_CRC_FLAG != 0 {
                    return DongleAck::Crc;
                }
                if buf[1] == cmd {
                    return DongleAck::Ok;
                }
            }
            _ => continue,
        }
    }
    DongleAck::ReadErr
}

/// Write a body in 14-byte chunks, waiting for a per-packet ACK unless
/// the command has the `0x80` streaming bit (then fire-and-forget).
fn dongle_write_body(dev: &hidapi::HidDevice, cmd: u8, arg: u8, body: &[u8]) -> Result<()> {
    // An empty body still sends one header-only packet (e.g. clearing
    // the macro bank), matching the wired path.
    let packets = body.len().div_ceil(DONGLE_CHUNK_LEN).max(1);
    if packets > u8::MAX as usize {
        return Err(TransportError::InvalidReport);
    }
    for index in 0..packets {
        let start = index * DONGLE_CHUNK_LEN;
        let chunk = &body[start..(start + DONGLE_CHUNK_LEN).min(body.len())];
        let packet = dongle_packet(cmd, packets as u8, index as u8, arg, chunk);
        if cmd & DONGLE_STREAM_FLAG != 0 {
            thread::sleep(Duration::from_millis(DONGLE_STREAM_SETTLE_MS));
            dongle_write_packet(dev, &packet)?;
            continue;
        }
        let mut sent = false;
        for _retry in 0..DONGLE_WRITE_ATTEMPTS {
            thread::sleep(Duration::from_millis(DONGLE_WRITE_SETTLE_MS));
            dongle_write_packet(dev, &packet)?;
            match dongle_wait_ack(dev, cmd) {
                DongleAck::Ok => {
                    sent = true;
                    break;
                }
                DongleAck::Timeout | DongleAck::Crc => continue,
                DongleAck::ReadErr => return Err(TransportError::InvalidReport),
            }
        }
        if !sent {
            return Err(TransportError::InvalidReport);
        }
    }
    Ok(())
}

/// Discard any already-queued input packets.
fn dongle_drain(dev: &hidapi::HidDevice) {
    for _ in 0..DONGLE_DRAIN_LIMIT {
        let mut buf = [0u8; DONGLE_PACKET_LEN];
        match dev.read_timeout(&mut buf, 0) {
            Ok(n) if n > 0 => continue,
            _ => break,
        }
    }
}

/// Read a body: send one header-only request, then collect response
/// packets by index until every index has arrived. Retries the request
/// on timeout, as the dongle link drops packets occasionally.
fn dongle_read_body(
    dev: &hidapi::HidDevice,
    cmd: u8,
    arg: u8,
    expected_len: usize,
) -> Result<Vec<u8>> {
    for _attempt in 0..DONGLE_READ_ATTEMPTS {
        dongle_drain(dev);
        let request = dongle_packet(cmd, 1, 0, arg, &[]);
        dongle_write_packet(dev, &request)?;
        let mut body: Vec<u8> = Vec::new();
        let mut seen = [false; 256];
        let deadline = std::time::Instant::now() + DONGLE_READ_BUDGET;
        let mut done = false;
        while std::time::Instant::now() < deadline {
            let mut buf = [0u8; DONGLE_PACKET_LEN];
            let n = dev.read_timeout(&mut buf, DONGLE_PACKET_TIMEOUT_MS)?;
            if n < 5 {
                continue;
            }
            if buf[0] == DONGLE_ERROR_BYTE {
                return Err(TransportError::InvalidReport);
            }
            if buf[0] != DONGLE_REPORT_ID || buf[1] != cmd {
                continue;
            }
            if buf[2] & DONGLE_CRC_FLAG != 0 {
                continue;
            }
            let index = buf[3] as usize;
            let packets = (buf[2] & DONGLE_PACKETS_MASK) as usize;
            if packets == 0 || index >= packets {
                continue;
            }
            let chunk_len = ((buf[4] & DONGLE_LEN_MASK) as usize).min(DONGLE_CHUNK_LEN);
            let offset = index * DONGLE_CHUNK_LEN;
            let end = offset + chunk_len;
            if end > body.len() {
                body.resize(end, 0);
            }
            body[offset..end].copy_from_slice(&buf[5..5 + chunk_len]);
            seen[index] = true;
            if seen[..packets].iter().all(|&s| s) {
                done = true;
                break;
            }
        }
        if done {
            if expected_len > 0 {
                body.truncate(expected_len);
            }
            return Ok(body);
        }
    }
    Err(TransportError::InvalidReport)
}

/// Whether an enumerated entry is a boot-keyboard input node of this
/// keyboard (wired/dongle interface 0, or any Bluetooth collection).
fn is_boot_keyboard_interface(d: &hidapi::DeviceInfo) -> bool {
    (d.vendor_id() == VENDOR_ID && d.product_id() == PRODUCT_ID && d.interface_number() == 0)
        || (d.vendor_id() == DONGLE_VENDOR_ID
            && d.product_id() == DONGLE_PRODUCT_ID
            && d.interface_number() == 0)
        || (d.vendor_id() == DONGLE_VENDOR_ID
            && (d.product_id() == BLUETOOTH_PRODUCT_ID || d.product_id() == BLUETOOTH5_PRODUCT_ID))
}

fn boot_usages(report: &[u8]) -> Option<[u8; 6]> {
    let mut usages = [0u8; 6];
    if report.len() == 8 {
        usages.copy_from_slice(&report[2..8]);
        Some(usages)
    } else if report.len() == 9 && report[0] == 1 {
        usages.copy_from_slice(&report[3..9]);
        Some(usages)
    } else {
        None
    }
}

/// Background reader for physical key presses on this keyboard's own
/// input nodes. Yields newly pressed HID usages. Reading hidraw does
/// not consume the reports the system typing path receives.
pub struct InputListener {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
    rx: mpsc::Receiver<u8>,
}

impl InputListener {
    pub fn start() -> Option<Self> {
        let api = HidApi::new().ok()?;
        let mut devices: Vec<hidapi::HidDevice> = Vec::new();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for info in api.device_list().filter(|d| is_boot_keyboard_interface(d)) {
            if !seen.insert(info.path().to_string_lossy().into_owned()) {
                continue;
            }
            if let Ok(dev) = info.open_device(&api) {
                devices.push(dev);
            }
        }
        if devices.is_empty() {
            return None;
        }
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            let mut prev: Vec<[u8; 6]> = vec![[0u8; 6]; devices.len()];
            let mut buf = [0u8; 16];
            while !thread_stop.load(Ordering::Relaxed) {
                for (idx, dev) in devices.iter().enumerate() {
                    let Ok(n) = dev.read_timeout(&mut buf, 10) else {
                        continue;
                    };
                    let Some(mut usages) = boot_usages(&buf[..n]) else {
                        continue;
                    };
                    usages.sort_unstable();
                    for &usage in &usages {
                        if usage != 0 && !prev[idx].contains(&usage) {
                            let _ = tx.send(usage);
                        }
                    }
                    prev[idx] = usages;
                }
            }
        });
        Some(Self {
            stop,
            handle: Some(handle),
            rx,
        })
    }

    pub fn try_recv(&self) -> Option<u8> {
        self.rx.try_recv().ok()
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for InputListener {
    fn drop(&mut self) {
        self.shutdown();
    }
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
    with_device(|conn| write_command_on(conn, cmd, param, data))
}

fn write_command_on(conn: &Connection, cmd: Command, param: u8, data: &[u8]) -> Result<()> {
    match conn {
        Connection::Wired(dev) => {
            let request = build_write_request(cmd, param, data);
            dev.send_feature_report(&request)?;

            thread::sleep(Duration::from_millis(50));

            let mut response = vec![0u8; PACKET_LEN];
            response[HDR_REPORT_ID] = REPORT_ID;
            dev.get_feature_report(&mut response)?;

            Ok(())
        }
        Connection::Dongle(dev) => {
            let Some(dcmd) = cmd.dongle_write_byte() else {
                return Err(TransportError::UnsupportedOnDongle);
            };
            let internal = cmd.dongle_body_len(data.len());
            let take = internal.min(data.len());
            dongle_write_body(dev, dcmd, param, &data[..take])
        }
    }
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

/// Max bytes in one grouped dongle music frame.
const DONGLE_MUSIC_FRAME_MAX: usize = 200;

/// Group a 378-byte music frame into one dongle sparse payload:
/// concatenated `[R, G, B, count, slot indices...]` records, one per
/// distinct non-black color in first-appearance order, capped at
/// [`DONGLE_MUSIC_FRAME_MAX`] bytes (later groups are dropped).
/// Black slots are omitted; unstated slots render black.
fn dongle_music_payload(frame: &[u8]) -> Vec<u8> {
    let mut groups: Vec<Vec<u8>> = Vec::new();
    for slot in 0..MUSIC_FRAME_LEN / 3 {
        let color = &frame[slot * 3..slot * 3 + 3];
        if *color == [0, 0, 0] {
            continue;
        }
        match groups.iter_mut().find(|p| p[..3] == *color) {
            Some(payload) => {
                payload[3] += 1;
                payload.push(slot as u8);
            }
            None => {
                let mut payload = Vec::with_capacity(4 + MUSIC_FRAME_LEN / 3);
                payload.extend_from_slice(color);
                payload.push(1);
                payload.push(slot as u8);
                groups.push(payload);
            }
        }
    }
    let mut payload = Vec::new();
    for group in groups {
        if payload.len() + group.len() > DONGLE_MUSIC_FRAME_MAX {
            break;
        }
        payload.extend_from_slice(&group);
    }
    payload
}

fn write_music_frame_on(conn: &Connection, data: &[u8]) -> Result<()> {
    match conn {
        Connection::Dongle(dev) => {
            let payload = dongle_music_payload(data);
            if payload.is_empty() {
                // All-black frame: one ARG2 zero fill turns everything off.
                dongle_write_body(dev, DONGLE_MUSIC_CMD, DONGLE_MUSIC_ARG_SINGLE, &[0, 0, 0])
            } else {
                dongle_write_body(dev, DONGLE_MUSIC_CMD, DONGLE_MUSIC_ARG_GROUPED, &payload)
            }
        }
        Connection::Wired(_) => write_command_on(conn, Command::ScreenParam, PARAM_NONE, data),
    }
}

/// Write one music color frame (`0x08`): one RGB triplet per key slot.
pub fn write_music_frame(data: &[u8]) -> Result<()> {
    if data.len() != MUSIC_FRAME_LEN {
        return Err(TransportError::WrongLength {
            expected: MUSIC_FRAME_LEN,
            actual: data.len(),
        });
    }
    with_device(|conn| write_music_frame_on(conn, data))
}

const MACRO_PAGE_LEN: usize = 512;

/// Read one 512-byte macro page over an already-open device.
fn read_macro_page(conn: &Connection, page: u8, pages: u8) -> Result<Vec<u8>> {
    let report = feature_exchange_on(
        conn,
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

fn read_macro_blob_on(conn: &Connection) -> Result<Vec<u8>> {
    // Probe page 0 first; its header pairs give the true blob length.
    // (On the dongle, `feature_exchange_on` pages by arg = page index.)
    // If the probe itself fails (firmware may reject a placeholder page
    // count), fall back to reading the 0x1000-byte default size.
    if let Ok(first) = read_macro_page(conn, 0, 1) {
        let total = super::macros::blob_len(&first).min(super::protocol::MACRO_MAX_LEN);
        if total <= MACRO_PAGE_LEN {
            return Ok(first[..total].to_vec());
        }
        let pages = total.div_ceil(MACRO_PAGE_LEN) as u8;
        let mut blob = first;
        for page in 1..pages {
            let chunk = read_macro_page(conn, page, pages)?;
            let take = (total - blob.len()).min(MACRO_PAGE_LEN);
            blob.extend_from_slice(&chunk[..take]);
        }
        blob.truncate(total);
        return Ok(blob);
    }
    let mut blob = Vec::with_capacity(0x1000);
    for page in 0..8u8 {
        blob.extend_from_slice(&read_macro_page(conn, page, 8)?);
    }
    let total = super::macros::blob_len(&blob).min(0x1000);
    blob.truncate(total);
    Ok(blob)
}

/// Write the full macro blob in 512-byte pages (`SetMacro` paging).
pub fn write_macro_blob(data: &[u8]) -> Result<()> {
    with_device(|dev| write_macro_blob_on(dev, data))
}

fn write_macro_blob_on(conn: &Connection, data: &[u8]) -> Result<()> {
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
        match conn {
            Connection::Wired(dev) => {
                let request =
                    build_write_request_paged(Command::Macro, PARAM_NONE, pages, page, chunk);
                dev.send_feature_report(&request)?;
                thread::sleep(Duration::from_millis(50));
                let mut response = vec![0u8; PACKET_LEN];
                response[HDR_REPORT_ID] = REPORT_ID;
                dev.get_feature_report(&mut response)?;
            }
            Connection::Dongle(dev) => {
                dongle_write_body(
                    dev,
                    Command::Macro.dongle_write_byte().unwrap(),
                    page,
                    chunk,
                )?;
                thread::sleep(Duration::from_millis(DONGLE_MACRO_PAGE_MS));
            }
        }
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
        with_device(|conn| match conn {
            Connection::Wired(dev) => {
                dev.send_feature_report(&request)?;
                Ok(())
            }
            Connection::Dongle(_) => write_music_frame_on(conn, data),
        })
    }
}

/// Streams frames to the keyboard on its own thread (latest
/// frame wins), so slow dongle writes never block the caller.
pub(crate) struct FrameWriter {
    tx: std::sync::mpsc::Sender<[u8; MUSIC_FRAME_LEN]>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl FrameWriter {
    pub fn start() -> Option<Self> {
        let writer = MusicWriter::open().ok()?;
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let thread_stop = std::sync::Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            let mut latest: Option<[u8; MUSIC_FRAME_LEN]> = None;
            while !thread_stop.load(std::sync::atomic::Ordering::Relaxed) {
                match rx.recv_timeout(std::time::Duration::from_millis(5)) {
                    Ok(frame) => latest = Some(frame),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
                while let Ok(frame) = rx.try_recv() {
                    latest = Some(frame);
                }
                if let Some(frame) = latest.take() {
                    let _ = writer.write_frame(&frame);
                }
            }
        });
        Some(Self {
            tx,
            stop,
            handle: Some(handle),
        })
    }

    pub fn send(&self, frame: [u8; MUSIC_FRAME_LEN]) {
        let _ = self.tx.send(frame);
    }

    fn shutdown(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for FrameWriter {
    fn drop(&mut self) {
        self.shutdown();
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
    use super::super::protocol::Command;
    use super::super::protocol::{
        LED_BLOCK_LEN, LED_EFFECT_ID_OFFSET, LED_EFFECT_SELF_DEFINE, LED_MARKER, LED_MARKER_OFFSET,
        MUSIC_FRAME_LEN, SELF_DEFINE_LED,
    };
    use super::{
        COLOR_GROUP_BODY_LEN, MATRIX_LEN, TransportError, dongle_music_payload, dongle_packet,
        is_permission_error, led_block_valid, write_all_matrix, write_color_groups,
        write_music_frame,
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
    fn dongle_read_request_packet_layout() {
        // GetLED request: header-only packet, byte-sum checksum.
        let pkt = dongle_packet(0x44, 1, 0, 0, &[]);
        let mut expected = [0u8; 20];
        expected[0] = 0x13;
        expected[1] = 0x44;
        expected[2] = 1;
        expected[19] = 0x58;
        assert_eq!(pkt, expected);
    }

    #[test]
    fn dongle_music_fill_packet_layout() {
        // ARG 2 solid-fill packet: cmd 0x88, arg 2, 3 data bytes.
        let pkt = dongle_packet(0x88, 1, 0, 2, &[255, 0, 0]);
        assert_eq!(&pkt[..6], &[0x13, 0x88, 0x01, 0x00, 0x23, 0xff]);
        assert_eq!(pkt[19], 0xbe);
    }

    #[test]
    fn dongle_body_lengths_trim_wired_tails() {
        assert_eq!(Command::Matrix.dongle_body_len(512), 504);
        assert_eq!(Command::ColorGroup.dongle_body_len(384), 378);
        assert_eq!(Command::RgbTable.dongle_body_len(512), 490);
        assert_eq!(Command::Led.dongle_body_len(128), 128);
        assert_eq!(Command::Macro.dongle_body_len(512), 512);
        assert_eq!(Command::Matrix.dongle_write_byte(), Some(0x01));
        assert_eq!(Command::Matrix.dongle_read_byte(), Some(0x41));
        assert_eq!(Command::ColorGroup.dongle_read_byte(), Some(0x42));
        assert_eq!(Command::RgbTable.dongle_read_byte(), Some(0x49));
        assert_eq!(Command::ScreenParam.dongle_write_byte(), None);
    }

    #[test]
    fn dongle_music_groups_by_color() {
        let mut frame = [0u8; MUSIC_FRAME_LEN];
        for slot in 0..63 {
            frame[slot * 3] = 255;
        }
        for slot in 63..126 {
            frame[slot * 3 + 1] = 255;
        }
        let payload = dongle_music_payload(&frame);
        assert_eq!(payload.len(), 2 * (4 + 63));
        assert_eq!(&payload[..4], &[255, 0, 0, 63]);
        assert_eq!(payload[4], 0);
        assert_eq!(payload[66], 62);
        assert_eq!(&payload[67..71], &[0, 255, 0, 63]);
        assert_eq!(payload[71], 63);
        assert_eq!(payload[133], 125);
    }

    #[test]
    fn dongle_music_skips_black_slots() {
        let mut frame = [0u8; MUSIC_FRAME_LEN];
        frame[0] = 200;
        let payload = dongle_music_payload(&frame);
        assert_eq!(&payload[..4], &[200, 0, 0, 1]);
        assert_eq!(payload[4], 0);
        assert!(dongle_music_payload(&[0u8; MUSIC_FRAME_LEN]).is_empty());
    }

    #[test]
    fn dongle_music_solid_frame_is_one_group() {
        let frame = [7u8; MUSIC_FRAME_LEN];
        let payload = dongle_music_payload(&frame);
        assert_eq!(payload.len(), 4 + 126);
        assert_eq!(&payload[..4], &[7, 7, 7, 126]);
        assert_eq!(payload[4], 0);
        assert_eq!(payload[129], 125);
    }

    #[test]
    fn dongle_music_payload_caps_at_200_bytes() {
        // 126 distinct singleton colors: records are 5 bytes each, so
        // only 40 fit under the 200-byte cap.
        let mut frame = [0u8; MUSIC_FRAME_LEN];
        for slot in 0..126u8 {
            frame[slot as usize * 3] = slot;
            frame[slot as usize * 3 + 1] = slot;
            frame[slot as usize * 3 + 2] = slot;
        }
        let payload = dongle_music_payload(&frame);
        assert_eq!(payload.len(), 200);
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
