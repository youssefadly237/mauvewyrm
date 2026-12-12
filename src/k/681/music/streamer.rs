//! Streamer thread: audio capture -> band levels -> engine -> device.
//!
//! Frames are written through
//! [`crate::k::k681::transport::write_music_frame`] at roughly 16 fps
//! while running; stopping simply ends the stream and the device resumes
//! its stored effect.

use super::engine::{MusicEngine, gain_value};
use super::moving_average;
use super::{AudioCapture, AudioError, BAND_COUNT, GAIN_DEFAULT_INDEX, SMOOTHNESS_DEFAULT};
use crate::k::k681::protocol::MUSIC_FRAME_LEN;
use crate::k::k681::transport;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

/// Interval between streamed color frames (~16 fps).
pub const FRAME_INTERVAL: Duration = Duration::from_millis(62);

#[derive(Debug, thiserror::Error)]
pub enum StreamError {
    #[error("device: {0}")]
    Transport(#[from] transport::TransportError),
    #[error(transparent)]
    Audio(#[from] AudioError),
}

pub type StreamResult<T> = Result<T, StreamError>;

/// Settings for one streaming session.
#[derive(Clone, Debug)]
pub struct StreamConfig {
    /// Builder mode index.
    pub mode: u8,
    /// Base color (R, G, B); used when Colorful is off.
    pub base_color: [u8; 3],
    /// Colorful on: per-key palette colors.
    pub colorful: bool,
    /// Gain slider position (`0..=15`, default 5 = 1.0).
    pub gain_index: u8,
    /// Smoothness slider (`4..=12`).
    pub smoothness: u8,
    /// Output sink name to capture, or `None` for the default sink.
    pub sink: Option<String>,
}

impl Default for StreamConfig {
    fn default() -> Self {
        Self {
            mode: 0,
            base_color: [0, 255, 0],
            colorful: true,
            gain_index: GAIN_DEFAULT_INDEX,
            smoothness: SMOOTHNESS_DEFAULT,
            sink: None,
        }
    }
}

struct Shared {
    error: Mutex<Option<String>>,
    latest_frame: Mutex<[u8; MUSIC_FRAME_LEN]>,
    latest_bands: Mutex<[u16; BAND_COUNT]>,
    /// Live settings; the streamer thread re-reads this every frame so
    /// mode/gain/smoothness/color changes apply without restarting.
    config: Mutex<StreamConfig>,
}

/// One running music stream. Dropping (or calling [`Self::stop`]) ends it.
pub struct MusicStreamer {
    stop: Option<mpsc::Sender<()>>,
    handle: Option<JoinHandle<()>>,
    shared: Arc<Shared>,
}

impl MusicStreamer {
    /// Start capturing audio and streaming color frames.
    pub fn start(config: StreamConfig) -> StreamResult<Self> {
        let writer = transport::MusicWriter::open()?;
        let capture = AudioCapture::start_sink(config.sink.as_deref())?;
        let shared = Arc::new(Shared {
            error: Mutex::new(None),
            latest_frame: Mutex::new([0u8; MUSIC_FRAME_LEN]),
            latest_bands: Mutex::new([0u16; BAND_COUNT]),
            config: Mutex::new(config.clone()),
        });
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let thread_shared = Arc::clone(&shared);
        let handle = std::thread::spawn(move || {
            let initial = thread_shared.config.lock().unwrap().clone();
            let mut engine = MusicEngine::with_smoothness(
                initial.mode,
                initial.base_color,
                initial.colorful,
                initial.smoothness,
            );
            let mut frame_history: VecDeque<[u16; BAND_COUNT]> = VecDeque::new();
            loop {
                // Apply live settings (mode/gain/smoothness/color).
                let live = thread_shared.config.lock().unwrap().clone();
                engine.mode = live.mode;
                engine.base_color = live.base_color;
                engine.colorful = live.colorful;
                engine.smoothness = live.smoothness;
                let raw = capture.levels(gain_value(live.gain_index));
                // Smoothness: moving average over the last
                // `smoothness` band frames (zero-padded at startup).
                frame_history.push_front(raw);
                let window = live.smoothness.clamp(4, 12) as usize;
                while frame_history.len() > window {
                    frame_history.pop_back();
                }
                let history: Vec<[u16; BAND_COUNT]> = frame_history.iter().copied().collect();
                let bands = moving_average(&history, live.smoothness);
                *thread_shared.latest_bands.lock().unwrap() = bands;
                let frame = engine.frame(&bands);
                *thread_shared.latest_frame.lock().unwrap() = frame;
                if let Err(e) = writer.write_frame(&frame) {
                    *thread_shared.error.lock().unwrap() = Some(e.to_string());
                    break;
                }
                match stop_rx.recv_timeout(FRAME_INTERVAL) {
                    Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
        });

        Ok(Self {
            stop: Some(stop_tx),
            handle: Some(handle),
            shared,
        })
    }

    /// Replace the live settings; mode/gain/smoothness/color take effect
    /// on the next frame. The capture sink only changes on restart.
    pub fn update_config(&self, config: StreamConfig) {
        *self.shared.config.lock().unwrap() = config;
    }

    /// Most recent color frame computed by the streamer (for preview).
    pub fn latest_frame(&self) -> [u8; MUSIC_FRAME_LEN] {
        *self.shared.latest_frame.lock().unwrap()
    }

    /// Most recent band levels computed by the streamer (for metering).
    pub fn latest_bands(&self) -> [u16; BAND_COUNT] {
        *self.shared.latest_bands.lock().unwrap()
    }

    /// Transport error that stopped the stream, if any. Taken so the
    /// caller reports it once.
    pub fn take_error(&self) -> Option<String> {
        self.shared.error.lock().unwrap().take()
    }

    pub fn is_running(&self) -> bool {
        self.handle.as_ref().is_some_and(|h| !h.is_finished())
    }

    /// Stop streaming and wait for the streamer thread to finish.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for MusicStreamer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_matches_ui_defaults() {
        let config = StreamConfig::default();
        assert_eq!(config.gain_index, 5);
        assert_eq!(gain_value(config.gain_index), 1.0);
        assert_eq!(config.smoothness, 4);
        assert!(config.colorful);
    }

    #[test]
    fn unknown_output_sink_is_an_error() {
        let config = StreamConfig {
            sink: Some("k681-nonexistent-sink".to_string()),
            ..Default::default()
        };
        assert!(MusicStreamer::start(config).is_err());
    }
}
