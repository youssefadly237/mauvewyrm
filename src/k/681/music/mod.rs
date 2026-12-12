//! Music color frames: host audio capture and band analysis.
//!
//! The keyboard renders whatever color frames it receives; all audio
//! analysis happens here. A frame is one RGB triplet per key slot
//! ([`super::protocol::MUSIC_FRAME_LEN`] bytes), streamed while active.

#![allow(dead_code)]

pub mod engine;
pub mod layouts;
pub mod streamer;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;

/// Lower band edges in Hz (23 bands).
pub const BAND_COUNT: usize = 23;

pub const BAND_EDGES_HZ: [u16; BAND_COUNT] = [
    30, 60, 100, 160, 240, 300, 350, 400, 440, 500, 600, 800, 1000, 1500, 2000, 2600, 3000, 4000,
    6000, 8000, 10000, 14000, 16000,
];

/// FFT size used for band analysis.
pub const FFT_SIZE: usize = 2048;

/// Highest gain slider position (16 positions, `0.5..=2.0`).
pub const GAIN_MAX_INDEX: u8 = 15;
/// Default gain slider position (`5` = 1.0x).
pub const GAIN_DEFAULT_INDEX: u8 = 5;

/// Smoothness slider range (`4` = least smoothing .. `12` = most).
pub const SMOOTHNESS_MIN: u8 = 4;
/// Smoothness slider maximum.
pub const SMOOTHNESS_MAX: u8 = 12;
/// Default smoothness slider position.
pub const SMOOTHNESS_DEFAULT: u8 = 4;

/// Band levels from one window of mono samples, `0..=100` per band,
/// using the same approach as the built-in music analysis: rectangular FFT over
/// int16-scale samples, per-band `int(20 * sqrt(power[bin] / 32767^2))`
/// at the band-edge bin, then `* gain` (truncated) clamped to `100`.
/// Bands above Nyquist read 0.
pub fn band_levels(samples: &[f32], sample_rate: u32, gain: f32) -> [u16; BAND_COUNT] {
    let mut levels = [0u16; BAND_COUNT];
    if samples.is_empty() || sample_rate == 0 {
        return levels;
    }
    let mut n = FFT_SIZE;
    while n > samples.len() && n > 2 {
        n /= 2;
    }
    let offset = samples.len() - n;
    let scaled: Vec<f32> = samples[offset..].iter().map(|s| s * 32767.0).collect();
    let mags = fft_magnitudes(&scaled);
    for (i, edge) in BAND_EDGES_HZ.iter().enumerate() {
        if (*edge as u32) > sample_rate / 2 {
            continue;
        }
        let bin = n * (*edge as usize) / sample_rate as usize;
        if bin >= mags.len() {
            continue;
        }
        let power = mags[bin] as f64 * mags[bin] as f64;
        let raw = (20.0 * (power / (32767.0 * 32767.0)).sqrt()) as i32;
        let scaled_level = (raw as f32 * gain) as i32;
        levels[i] = scaled_level.clamp(0, 100) as u16;
    }
    levels
}

/// Smoothness moving average over the most recent band frames: each band
/// is the sum of the stored frames divided by `smoothness` (zero-padded
/// at startup, so levels ramp up over the first `smoothness` frames).
pub fn moving_average(frames: &[[u16; BAND_COUNT]], smoothness: u8) -> [u16; BAND_COUNT] {
    let window = smoothness.max(1) as u32;
    let mut out = [0u16; BAND_COUNT];
    for band in 0..BAND_COUNT {
        let sum: u32 = frames.iter().map(|f| f[band] as u32).sum();
        out[band] = (sum / window).min(100) as u16;
    }
    out
}

/// Iterative radix-2 FFT magnitudes (first half spectrum).
fn fft_magnitudes(samples: &[f32]) -> Vec<f32> {
    let n = samples.len();
    let mut re: Vec<f32> = samples.to_vec();
    let mut im: Vec<f32> = vec![0.0; n];

    // Bit-reversal permutation.
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = (i as u32).reverse_bits() >> (32 - bits);
        if (j as usize) > i {
            re.swap(i, j as usize);
            im.swap(i, j as usize);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wpr, wpi) = (ang.cos(), ang.sin());
        let mut i = 0;
        while i < n {
            let (mut wr, mut wi) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let u = i + k;
                let v = i + k + len / 2;
                let vr = re[v] * wr - im[v] * wi;
                let vi = re[v] * wi + im[v] * wr;
                re[v] = re[u] - vr;
                im[v] = im[u] - vi;
                re[u] += vr;
                im[u] += vi;
                let nwr = wr * wpr - wi * wpi;
                wi = wr * wpi + wi * wpr;
                wr = nwr;
            }
            i += len;
        }
        len *= 2;
    }

    re.iter()
        .zip(&im)
        .map(|(r, i)| (r * r + i * i).sqrt())
        .collect()
}

/// Capture thread state shared with the audio callback.
struct Shared {
    ring: Mutex<VecDeque<f32>>,
}

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("audio: {0}")]
    Cpal(#[from] cpal::Error),
    #[error("input device not found: {0}")]
    InputDeviceNotFound(String),
    #[error("output device not found: {0}")]
    OutputDeviceNotFound(String),
    #[error("no default input device")]
    NoDefaultInput,
    #[error("no default output device")]
    NoDefaultOutput,
    #[error("unsupported sample format: {0:?}")]
    UnsupportedSampleFormat(cpal::SampleFormat),
    #[error("output sink capture is only supported on Linux and Windows")]
    UnsupportedPlatform,
    #[error("output sink capture needs the PipeWire backend")]
    WrongHost,
}

pub type AudioResult<T> = Result<T, AudioError>;

const RING_CAP: usize = 1 << 16;

/// Host audio capture feeding mono samples into a ring buffer.
pub struct AudioCapture {
    stop: Option<mpsc::Sender<()>>,
    handle: Option<JoinHandle<()>>,
    shared: Arc<Shared>,
    sample_rate: u32,
}

/// Names of available input devices (microphones and monitor sources).
pub fn list_input_devices() -> Vec<String> {
    use cpal::traits::HostTrait;
    let host = cpal::default_host();
    match host.input_devices() {
        Ok(devices) => devices.map(|d| d.to_string()).collect(),
        Err(_) => Vec::new(),
    }
}

/// One output sink whose monitor source can be captured.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SinkInfo {
    /// PulseAudio/PipeWire sink name (its monitor is `<name>.monitor`).
    pub name: String,
    /// Human-readable description.
    pub description: String,
    /// Whether this is the current default sink.
    pub is_default: bool,
}

/// Available output sinks (cpal output devices on Linux/Windows;
/// empty elsewhere or when unavailable).
pub fn list_output_sinks() -> Vec<SinkInfo> {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        cpal_output_sinks()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Vec::new()
    }
}

/// Name of the current default output sink, if any.
pub fn default_output_sink() -> Option<String> {
    list_output_sinks()
        .into_iter()
        .find(|s| s.is_default)
        .map(|s| s.name)
}

/// Output devices as seen by cpal (used on Windows, where opening an
/// input stream on an output device enables WASAPI loopback).
fn cpal_output_sinks() -> Vec<SinkInfo> {
    use cpal::traits::HostTrait;
    let host = cpal::default_host();
    let default_name = host.default_output_device().map(|d| d.to_string());
    match host.output_devices() {
        Ok(devices) => devices
            .map(|d| {
                let name = d.to_string();
                SinkInfo {
                    is_default: default_name.as_deref() == Some(name.as_str()),
                    description: String::new(),
                    name,
                }
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Open a cpal input stream on `device` (a microphone normally; on
/// Windows passing an output device gives WASAPI loopback capture of
/// the rendered mix) feeding mono samples into `shared`.
fn open_cpal_stream(
    device: cpal::Device,
    supported: cpal::SupportedStreamConfig,
    shared: Arc<Shared>,
) -> AudioResult<(mpsc::Sender<()>, JoinHandle<()>, u32)> {
    use cpal::traits::{DeviceTrait, StreamTrait};
    let sample_rate = supported.sample_rate();
    let channels = supported.channels() as usize;
    let push_to_ring = move |shared: &Shared, samples: &[f32]| {
        let mut ring = shared.ring.lock().unwrap();
        for frame in samples.chunks(channels.max(1)) {
            if frame.is_empty() {
                continue;
            }
            let mono: f32 = frame.iter().sum::<f32>() / frame.len() as f32;
            if ring.len() >= RING_CAP {
                ring.pop_front();
            }
            ring.push_back(mono);
        }
    };
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => {
            let s = Arc::clone(&shared);
            device.build_input_stream(
                supported.config(),
                move |data: &[f32], _| push_to_ring(&s, data),
                |e| eprintln!("audio capture error: {e}"),
                None,
            )
        }
        cpal::SampleFormat::I16 => {
            let s = Arc::clone(&shared);
            device.build_input_stream(
                supported.config(),
                move |data: &[i16], _| {
                    let floats: Vec<f32> = data.iter().map(|s| *s as f32 / 32768.0).collect();
                    push_to_ring(&s, &floats);
                },
                |e| eprintln!("audio capture error: {e}"),
                None,
            )
        }
        cpal::SampleFormat::U16 => {
            let s = Arc::clone(&shared);
            device.build_input_stream(
                supported.config(),
                move |data: &[u16], _| {
                    let floats: Vec<f32> = data
                        .iter()
                        .map(|s| (*s as f32 - 32768.0) / 32768.0)
                        .collect();
                    push_to_ring(&s, &floats);
                },
                |e| eprintln!("audio capture error: {e}"),
                None,
            )
        }
        fmt => return Err(AudioError::UnsupportedSampleFormat(fmt)),
    }?;
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let handle = std::thread::spawn(move || {
        if let Err(e) = stream.play() {
            eprintln!("audio capture start failed: {e}");
            return;
        }
        let _ = stop_rx.recv();
    });
    Ok((stop_tx, handle, sample_rate))
}

impl AudioCapture {
    /// Start capturing from `device_name` (system default when `None`).
    pub fn start(device_name: Option<&str>) -> AudioResult<Self> {
        use cpal::traits::{DeviceTrait, HostTrait};

        let host = cpal::default_host();
        let device = match device_name {
            Some(name) => host
                .input_devices()?
                .find(|d| d.to_string() == name)
                .ok_or_else(|| AudioError::InputDeviceNotFound(name.to_string()))?,
            None => host
                .default_input_device()
                .ok_or(AudioError::NoDefaultInput)?,
        };
        let supported = device.default_input_config()?;
        let shared = Arc::new(Shared {
            ring: Mutex::new(VecDeque::with_capacity(RING_CAP)),
        });
        let (stop_tx, handle, sample_rate) =
            open_cpal_stream(device, supported, Arc::clone(&shared))?;
        Ok(Self {
            stop: Some(stop_tx),
            handle: Some(handle),
            shared,
            sample_rate,
        })
    }

    /// Start capturing an output sink (what the user hears, e.g.
    /// Spotify): WASAPI loopback on Windows, monitor capture on Linux
    /// via cpal's PipeWire backend (an input stream on the output
    /// device). `None` captures the default sink.
    pub fn start_sink(sink: Option<&str>) -> AudioResult<Self> {
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            let _ = sink;
            Err(AudioError::UnsupportedPlatform)
        }
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        {
            use cpal::traits::{DeviceTrait, HostTrait};

            let host = cpal::default_host();
            #[cfg(target_os = "linux")]
            if host.id() != cpal::HostId::PipeWire {
                return Err(AudioError::WrongHost);
            }
            let device = match sink {
                Some(name) => host
                    .output_devices()?
                    .find(|d| d.to_string() == name)
                    .ok_or_else(|| AudioError::OutputDeviceNotFound(name.to_string()))?,
                None => host
                    .default_output_device()
                    .ok_or(AudioError::NoDefaultOutput)?,
            };
            let supported = device.default_output_config()?;
            let shared = Arc::new(Shared {
                ring: Mutex::new(VecDeque::with_capacity(RING_CAP)),
            });
            let (stop_tx, handle, sample_rate) =
                open_cpal_stream(device, supported, Arc::clone(&shared))?;
            Ok(Self {
                stop: Some(stop_tx),
                handle: Some(handle),
                shared,
                sample_rate,
            })
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Most recent `n` mono samples (front zero-padded when short).
    pub fn snapshot(&self, n: usize) -> Vec<f32> {
        let ring = self.shared.ring.lock().unwrap();
        let take = n.min(ring.len());
        let mut out = vec![0.0f32; n - take];
        out.extend(ring.iter().skip(ring.len() - take));
        out
    }

    /// Current 23 band levels at the given gain.
    pub fn levels(&self, gain: f32) -> [u16; BAND_COUNT] {
        band_levels(&self.snapshot(FFT_SIZE), self.sample_rate, gain)
    }
}

impl Drop for AudioCapture {
    fn drop(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, rate: u32, n: usize, amp: f32) -> Vec<f32> {
        (0..n)
            .map(|i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin())
            .collect()
    }

    #[test]
    fn silence_gives_zero_levels() {
        let levels = band_levels(&vec![0.0; FFT_SIZE], 48000, 1.0);
        assert!(levels.iter().all(|&l| l == 0));
    }

    #[test]
    fn sine_peaks_in_expected_band() {
        // Tone exactly at FFT bin 18 (the 440 Hz band's edge bin):
        // rectangular-window leakage is zero at other bins, so band 8
        // alone saturates.
        let freq = 48000.0 * 18.0 / FFT_SIZE as f32;
        let samples = sine(freq, 48000, FFT_SIZE, 0.5);
        let levels = band_levels(&samples, 48000, 1.0);
        assert_eq!(levels[8], 100, "levels: {levels:?}");
        assert!(
            levels.iter().enumerate().all(|(i, &l)| i == 8 || l < 50),
            "other bands should stay low: {levels:?}"
        );
    }

    #[test]
    fn quiet_sine_still_reads_nonzero() {
        // At int16 scale even a quiet tone's band magnitude is large;
        // the analysis saturates such bands to 100.
        let samples = sine(440.0, 48000, FFT_SIZE, 0.02);
        let levels = band_levels(&samples, 48000, 1.0);
        assert!(levels[8] > 0, "quiet tone should read: {levels:?}");
    }

    #[test]
    fn gain_scales_levels() {
        // Very quiet tone so neither gain saturates the 100 clamp.
        let samples = sine(440.0, 48000, FFT_SIZE, 0.002);
        let lo = band_levels(&samples, 48000, 0.5)[8] as i32;
        let hi = band_levels(&samples, 48000, 2.0)[8] as i32;
        assert!(
            hi > lo,
            "gain 2.0 vs 0.5 should raise the level: lo={lo} hi={hi}"
        );
    }

    #[test]
    fn moving_average_zero_pads_at_startup() {
        let one = [[100u16; BAND_COUNT]];
        assert_eq!(moving_average(&one, 4)[0], 25);
        let two = [[100u16; BAND_COUNT], [0u16; BAND_COUNT]];
        assert_eq!(moving_average(&two, 4)[0], 25);
        let four = [[100u16; BAND_COUNT]; 4];
        assert_eq!(moving_average(&four, 4)[0], 100);
    }

    #[test]
    #[ignore]
    fn debug_capture_default_sink() {
        match AudioCapture::start_sink(None) {
            Ok(cap) => {
                std::thread::sleep(std::time::Duration::from_millis(700));
                let captured = cap.shared.ring.lock().unwrap().len();
                eprintln!(
                    "default sink capture: {captured} samples buffered, rate {}",
                    cap.sample_rate()
                );
                eprintln!("levels: {:?}", cap.levels(1.0));
            }
            Err(e) => eprintln!("start_sink error: {e}"),
        }
    }

    #[test]
    #[ignore]
    fn debug_list_input_devices() {
        for name in list_input_devices() {
            eprintln!("input device: {name}");
        }
    }

    #[test]
    fn fft_magnitudes_peak_at_bin() {
        let samples = sine(48000.0 * 8.0 / FFT_SIZE as f32, 48000, FFT_SIZE, 1.0);
        let mags = fft_magnitudes(&samples);
        let peak = mags
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .map(|(i, _)| i)
            .unwrap();
        assert_eq!(peak, 8);
    }
}
