//! Per-mode colour computation: band levels in, one 378-byte frame out.
//!
//! Modes are indexed as in the builder dispatch (`0` = streams,
//! `1` = flower rings, `3` = single colour; remaining modes are added
//! incrementally and currently fall back to streams).

use super::layouts::{FLOWER_GROUPS, STREAM_GROUPS};
use crate::k::k681::protocol::MUSIC_FRAME_LEN;

/// Gain slider position to multiplier (16 positions, `0.5..=2.0`).
pub fn gain_value(index: u8) -> f32 {
    0.5 + 0.1 * index.min(15) as f32
}

/// Lit-key count and partial numerator for a level and group size.
/// Returns `(full_keys, partial)`: `full_keys` keys at full colour, and
/// when `partial > 0` one more key scaled by `partial / denominator`.
fn lit_count(level: u16, total: usize) -> (usize, f32) {
    if total == 0 || level == 0 {
        return (0, 0.0);
    }
    let exact = level as f32 * total as f32 / 100.0;
    let full = exact.floor() as usize;
    let partial = exact - full as f32;
    if full >= total {
        (total, 0.0)
    } else {
        (full, partial)
    }
}

fn scale_colour(colour: [u8; 3], scale: f32) -> [u8; 3] {
    colour.map(|c| (c as f32 * scale).round().clamp(0.0, 255.0) as u8)
}

/// Stateful per-mode frame generator.
pub struct MusicEngine {
    /// Builder mode index (0-based from the mode list).
    pub mode: u8,
    /// Base colour (R, G, B); used when Colourful is off.
    pub base_colour: [u8; 3],
    /// Colourful on: per-key palette colours instead of the base colour.
    pub colourful: bool,
    flower_level: u16,
    single_level: u16,
    single_colour: [u8; 3],
}

impl MusicEngine {
    pub fn new(mode: u8, base_colour: [u8; 3], colourful: bool) -> Self {
        Self {
            mode,
            base_colour,
            colourful,
            flower_level: 0,
            single_level: 0,
            single_colour: base_colour,
        }
    }

    fn key_colour(&self, slot: usize) -> [u8; 3] {
        const PRESETS: [[u8; 3]; 8] = [
            [255, 0, 0],
            [255, 0, 255],
            [255, 255, 0],
            [0, 255, 255],
            [0, 0, 255],
            [0, 255, 0],
            [255, 128, 0],
            [0, 128, 0],
        ];
        if self.colourful {
            PRESETS[slot % PRESETS.len()]
        } else {
            self.base_colour
        }
    }

    fn put(frame: &mut [u8; MUSIC_FRAME_LEN], slot: usize, colour: [u8; 3]) {
        if slot * 3 + 2 < MUSIC_FRAME_LEN {
            frame[slot * 3..slot * 3 + 3].copy_from_slice(&colour);
        }
    }

    /// Compute the next frame from the current band levels (`0..=100`).
    pub fn frame(&mut self, bands: &[u16; 23]) -> [u8; MUSIC_FRAME_LEN] {
        let mut frame = [0u8; MUSIC_FRAME_LEN];
        match self.mode {
            1 => self.flower(&mut frame, bands),
            3 => self.single(&mut frame, bands),
            _ => self.stream(&mut frame, bands),
        }
        frame
    }

    fn stream(&self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        for (gi, group) in STREAM_GROUPS.iter().enumerate() {
            let band = bands[gi * bands.len() / STREAM_GROUPS.len()];
            let (full, partial) = lit_count(band, group.len());
            for (i, &slot) in group.iter().enumerate() {
                if i < full {
                    Self::put(frame, slot as usize, self.key_colour(slot as usize));
                } else if i == full && partial > 0.0 {
                    let c = scale_colour(self.key_colour(slot as usize), partial);
                    Self::put(frame, slot as usize, c);
                }
            }
        }
    }

    fn flower(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        let target = bands[1].min(100);
        // Rise instantly, fall by at most 5 per frame.
        self.flower_level = if target >= self.flower_level {
            target
        } else {
            self.flower_level.saturating_sub(5).max(target)
        };
        let total: usize = FLOWER_GROUPS.iter().map(|g| g.len()).sum();
        let (full, partial) = lit_count(self.flower_level, total);
        let mut idx = 0usize;
        for group in FLOWER_GROUPS {
            for &slot in group.iter() {
                if idx < full {
                    Self::put(frame, slot as usize, self.key_colour(slot as usize));
                } else if idx == full && partial > 0.0 {
                    let c = scale_colour(self.key_colour(slot as usize), partial);
                    Self::put(frame, slot as usize, c);
                }
                idx += 1;
            }
        }
    }

    fn single(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        let level = if bands[2] > 0 { bands[2] } else { bands[12] }.min(100);
        if level >= self.single_level {
            self.single_level = level;
            self.single_colour = level_colour(level, self.base_colour, self.colourful);
        } else {
            // Fall by at most 10 per frame; colour held while falling.
            self.single_level = self.single_level.saturating_sub(10).max(level);
        }
        let colour = self.single_colour;
        for slot in 0..126 {
            Self::put(frame, slot, colour);
        }
    }
}

/// Colour for the single-colour mode by level threshold (builder bands).
fn level_colour(level: u16, base: [u8; 3], colourful: bool) -> [u8; 3] {
    if !colourful {
        return base;
    }
    match level {
        0..=40 => [0, 0, 255],
        41..=50 => [0, 255, 255],
        51..=60 => [0, 255, 0],
        61..=70 => [255, 255, 0],
        71..=80 => [255, 128, 0],
        81..=90 => [255, 0, 255],
        _ => [255, 0, 0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit_slots(frame: &[u8; MUSIC_FRAME_LEN]) -> Vec<usize> {
        (0..126)
            .filter(|&s| frame[s * 3..s * 3 + 3].iter().any(|&b| b > 0))
            .collect()
    }

    #[test]
    fn silence_is_dark() {
        let mut engine = MusicEngine::new(1, [0, 255, 0], false);
        let frame = engine.frame(&[0; 23]);
        assert!(frame.iter().all(|&b| b == 0));
    }

    #[test]
    fn flower_lights_prefix_in_ring_order() {
        let mut engine = MusicEngine::new(1, [0, 255, 0], false);
        let mut bands = [0u16; 23];
        bands[1] = 100;
        let frame = engine.frame(&bands);
        let lit = lit_slots(&frame);
        let total: usize = FLOWER_GROUPS.iter().map(|g| g.len()).sum();
        assert_eq!(lit.len(), total);
        assert!(lit.contains(&44), "flower centre lit: {lit:?}");
    }

    #[test]
    fn flower_half_level_lights_half() {
        let mut engine = MusicEngine::new(1, [0, 255, 0], false);
        let mut bands = [0u16; 23];
        bands[1] = 50;
        let frame = engine.frame(&bands);
        let lit = lit_slots(&frame);
        let total: usize = FLOWER_GROUPS.iter().map(|g| g.len()).sum();
        assert!(lit.len() >= total / 2 && lit.len() <= total / 2 + 1);
    }

    #[test]
    fn single_colour_uniform_and_thresholds() {
        let mut engine = MusicEngine::new(3, [0, 255, 0], false);
        let mut bands = [0u16; 23];
        bands[2] = 80;
        let frame = engine.frame(&bands);
        assert_eq!(lit_slots(&frame).len(), 126);
        assert!(frame.chunks(3).all(|t| t == [0, 255, 0]));

        let mut engine = MusicEngine::new(3, [0, 255, 0], true);
        let frame = engine.frame(&bands);
        assert!(frame.chunks(3).all(|t| t == [255, 128, 0]));
    }

    #[test]
    fn stream_full_bands_light_all_group_keys() {
        let mut engine = MusicEngine::new(0, [255, 0, 0], false);
        let frame = engine.frame(&[100; 23]);
        let lit = lit_slots(&frame);
        let unique: std::collections::HashSet<u8> = STREAM_GROUPS
            .iter()
            .flat_map(|g| g.iter().copied())
            .collect();
        assert_eq!(lit.len(), unique.len());
    }

    #[test]
    fn gain_table_values() {
        assert_eq!(gain_value(0), 0.5);
        assert_eq!(gain_value(5), 1.0);
        assert_eq!(gain_value(15), 2.0);
        assert_eq!(gain_value(99), 2.0);
    }
}
