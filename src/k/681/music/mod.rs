//! Music colour frames: host audio capture and band analysis.
//!
//! The keyboard renders whatever colour frames it receives; all audio
//! analysis happens here. A frame is one RGB triplet per key slot
//! ([`super::protocol::MUSIC_FRAME_LEN`] bytes), streamed while active.

#![allow(dead_code)]

pub mod engine;
pub mod layouts;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;

/// Lower band edges in Hz (23 bands).
pub const BAND_EDGES_HZ: [u16; 23] = [
    30, 60, 100, 160, 240, 300, 350, 400, 440, 500, 600, 800, 1000, 1500, 2000, 2600, 3000, 4000,
    6000, 8000, 10000, 14000, 16000,
];

/// FFT size used for band analysis.
pub const FFT_SIZE: usize = 2048;

/// Band levels from one window of mono samples, normalised to `0..=100`
/// per band (full-scale sine at gain 1.0 reads 100 in its band).
pub fn band_levels(samples: &[f32], sample_rate: u32, gain: f32) -> [u16; 23] {
    let mut levels = [0u16; 23];
    if samples.is_empty() || sample_rate == 0 {
        return levels;
    }
    let mut n = FFT_SIZE;
    while n > samples.len() && n > 2 {
        n /= 2;
    }
    let offset = samples.len() - n;
    let mags = fft_magnitudes(&samples[offset..]);
    for (i, edge) in BAND_EDGES_HZ.iter().enumerate() {
        let bin = n * (*edge as usize) / sample_rate as usize;
        if bin >= n / 2 || bin >= mags.len() {
            continue;
        }
        let level = (mags[bin] * gain * 200.0 / n as f32).round();
        levels[i] = level.clamp(0.0, 100.0) as u16;
    }
    levels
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

impl AudioCapture {
    /// Start capturing from `device_name` (system default when `None`).
    pub fn start(device_name: Option<&str>) -> Result<Self, String> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

        let host = cpal::default_host();
        let device = match device_name {
            Some(name) => host
                .input_devices()
                .map_err(|e| e.to_string())?
                .find(|d| d.to_string() == name)
                .ok_or_else(|| format!("input device not found: {name}"))?,
            None => host
                .default_input_device()
                .ok_or_else(|| "no default input device".to_string())?,
        };
        let config = device.default_input_config().map_err(|e| e.to_string())?;
        let sample_rate = config.sample_rate();
        let channels = config.channels() as usize;

        let shared = Arc::new(Shared {
            ring: Mutex::new(VecDeque::with_capacity(RING_CAP)),
        });
        let callback_shared = Arc::clone(&shared);
        let push_mono = move |samples: &[f32]| {
            let mut ring = callback_shared.ring.lock().unwrap();
            for frame in samples.chunks(channels.max(1)) {
                let mono: f32 = frame.iter().sum::<f32>() / frame.len() as f32;
                if ring.len() >= RING_CAP {
                    ring.pop_front();
                }
                ring.push_back(mono);
            }
        };

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                config.config(),
                move |data: &[f32], _| push_mono(data),
                |e| eprintln!("audio capture error: {e}"),
                None,
            ),
            cpal::SampleFormat::I16 => {
                let shared2 = Arc::clone(&shared);
                device.build_input_stream(
                    config.config(),
                    move |data: &[i16], _| {
                        let floats: Vec<f32> = data.iter().map(|s| *s as f32 / 32768.0).collect();
                        let mut ring = shared2.ring.lock().unwrap();
                        for frame in floats.chunks(channels.max(1)) {
                            let mono: f32 = frame.iter().sum::<f32>() / frame.len() as f32;
                            if ring.len() >= RING_CAP {
                                ring.pop_front();
                            }
                            ring.push_back(mono);
                        }
                    },
                    |e| eprintln!("audio capture error: {e}"),
                    None,
                )
            }
            cpal::SampleFormat::U16 => {
                let shared2 = Arc::clone(&shared);
                device.build_input_stream(
                    config.config(),
                    move |data: &[u16], _| {
                        let floats: Vec<f32> = data
                            .iter()
                            .map(|s| (*s as f32 - 32768.0) / 32768.0)
                            .collect();
                        let mut ring = shared2.ring.lock().unwrap();
                        for frame in floats.chunks(channels.max(1)) {
                            let mono: f32 = frame.iter().sum::<f32>() / frame.len() as f32;
                            if ring.len() >= RING_CAP {
                                ring.pop_front();
                            }
                            ring.push_back(mono);
                        }
                    },
                    |e| eprintln!("audio capture error: {e}"),
                    None,
                )
            }
            fmt => return Err(format!("unsupported sample format: {fmt:?}")),
        }
        .map_err(|e| e.to_string())?;

        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let handle = std::thread::spawn(move || {
            if let Err(e) = stream.play() {
                eprintln!("audio capture start failed: {e}");
                return;
            }
            let _ = stop_rx.recv();
        });

        Ok(Self {
            stop: Some(stop_tx),
            handle: Some(handle),
            shared,
            sample_rate,
        })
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
    pub fn levels(&self, gain: f32) -> [u16; 23] {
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
        // 440 Hz at 48 kHz: band starting at 440 Hz is index 8.
        let samples = sine(440.0, 48000, FFT_SIZE, 0.5);
        let levels = band_levels(&samples, 48000, 1.0);
        let peak = levels
            .iter()
            .enumerate()
            .max_by_key(|&(_, &l)| l)
            .map(|(i, _)| i)
            .unwrap();
        assert_eq!(peak, 8, "levels: {levels:?}");
        // 440 Hz falls between bins 18/19, so the edge bin reads a
        // leakage-reduced magnitude rather than the peak bin.
        assert!(levels[8] >= 10, "440 Hz band should be strong: {levels:?}");
    }

    #[test]
    fn gain_scales_levels() {
        let samples = sine(440.0, 48000, FFT_SIZE, 0.1);
        let lo = band_levels(&samples, 48000, 0.5)[8] as i32;
        let hi = band_levels(&samples, 48000, 2.0)[8] as i32;
        assert!(
            hi > lo * 3,
            "gain 2.0 on 0.5 should roughly quadruple: lo={lo} hi={hi}"
        );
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
