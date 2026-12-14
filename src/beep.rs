//! Small sine-tone playback for UI/game sounds (best-effort, silent
//! on any audio failure).

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Play a sequence of `(frequency Hz, duration ms)` sine notes.
pub fn sequence(notes: &[(u32, u64)]) {
    if notes.is_empty() {
        return;
    }
    let notes: Vec<(u32, u64)> = notes.to_vec();
    std::thread::spawn(move || {
        let _ = play(&notes);
    });
}

pub fn tone(freq: u32, ms: u64) {
    sequence(&[(freq, ms)]);
}

fn render(notes: &[(u32, u64)], sample_rate: u32) -> Vec<f32> {
    let mut samples = Vec::new();
    for &(freq, ms) in notes {
        let count = (sample_rate as u64 * ms / 1000) as usize;
        let fade = (sample_rate as usize / 200).min(count / 2).max(1);
        for i in 0..count {
            let t = i as f32 / sample_rate as f32;
            let envelope = if i < fade {
                i as f32 / fade as f32
            } else if i >= count - fade {
                (count - i) as f32 / fade as f32
            } else {
                1.0
            };
            samples.push((t * freq as f32 * std::f32::consts::TAU).sin() * envelope * 0.3);
        }
    }
    samples
}

fn play(notes: &[(u32, u64)]) -> Result<(), Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("no output device")?;
    let config = device.default_output_config()?;
    let channels = config.channels() as usize;
    let total: Duration = notes.iter().map(|n| Duration::from_millis(n.1)).sum();
    let mono = Arc::new(Mutex::new(render(notes, config.sample_rate())));
    let stream_config: cpal::StreamConfig = config.into();
    match config.sample_format() {
        cpal::SampleFormat::F32 => play_typed::<f32>(&device, stream_config, mono, channels, total),
        cpal::SampleFormat::I16 => play_typed::<i16>(&device, stream_config, mono, channels, total),
        cpal::SampleFormat::U16 => play_typed::<u16>(&device, stream_config, mono, channels, total),
        _ => Err("unsupported sample format".into()),
    }
}

fn play_typed<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    samples: Arc<Mutex<Vec<f32>>>,
    channels: usize,
    total: Duration,
) -> Result<(), Box<dyn std::error::Error>>
where
    T: cpal::SizedSample + cpal::Sample + Send + 'static,
    T: cpal::FromSample<f32>,
{
    let mut next = 0usize;
    let stream = device.build_output_stream(
        config,
        move |out: &mut [T], _| {
            let Ok(guard) = samples.lock() else {
                out.fill(T::from_sample(0.0));
                return;
            };
            for frame in out.chunks_mut(channels) {
                let sample = if next < guard.len() {
                    let s = guard[next];
                    next += 1;
                    s
                } else {
                    0.0
                };
                for slot in frame.iter_mut() {
                    *slot = T::from_sample(sample);
                }
            }
        },
        |_| {},
        None,
    )?;
    stream.play()?;
    std::thread::sleep(total + Duration::from_millis(50));
    Ok(())
}
