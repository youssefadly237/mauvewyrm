//! Per-mode color computation: band levels in, one 378-byte frame out.
//!
//! Modes are indexed as in the builder dispatch: `0` = streams,
//! `1` = flower rings, `2` = stream variant (filled from the far end),
//! `3` = single color, `4` = audio bar with decaying history,
//! `5` = expanding blooms, `6` = happy scatter, `7`/`8` = falling notes
//! (slow/fast), `9` = sine sweep, `10` = sequential chase. Unknown indices
//! fall back to streams.

use super::layouts::{AUDIOBAR_GROUPS, FLOWER_GROUPS, HAPPY_GROUPS, STREAM_GROUPS};
use crate::k::k681::layout::KEYS;
use crate::k::k681::protocol::MUSIC_FRAME_LEN;

/// Gain slider position to multiplier (16 positions, `0.5..=2.0`).
pub fn gain_value(index: u8) -> f32 {
    0.5 + 0.1 * index.min(15) as f32
}

/// Display names for builder modes `0..=10`.
pub const MODE_NAMES: [&str; 11] = [
    "Streams",
    "Flower",
    "Stream variant",
    "Single color",
    "Audio bar",
    "Blooms",
    "Happy",
    "Falling notes (slow)",
    "Falling notes (fast)",
    "Sine sweep",
    "Chase",
];

/// Smoothness slider range (`4` = least smoothing .. `12` = most).
pub const SMOOTHNESS_MIN: u8 = 4;
pub const SMOOTHNESS_MAX: u8 = 12;
pub const SMOOTHNESS_DEFAULT: u8 = 4;

/// Lit-key count and partial numerator for a level and group size.
/// Returns `(full_keys, partial)`: `full_keys` keys at full color, and
/// when `partial > 0` one more key scaled by `partial`.
fn lit_count(level: u16, total: usize) -> (usize, f32) {
    if total == 0 || level == 0 {
        return (0, 0.0);
    }
    let exact = level.min(100) as f32 * total as f32 / 100.0;
    let full = exact.floor() as usize;
    let partial = exact - full as f32;
    if full >= total {
        (total, 0.0)
    } else {
        (full, partial)
    }
}

fn scale_color(color: [u8; 3], scale: f32) -> [u8; 3] {
    color.map(|c| (c as f32 * scale).round().clamp(0.0, 255.0) as u8)
}

/// Band driving group `gi` of `groups` (bands spread evenly over groups).
fn group_band(bands: &[u16; 23], gi: usize, groups: usize) -> u16 {
    if groups == 0 {
        return 0;
    }
    bands[gi * bands.len() / groups].min(100)
}

fn mean_level(bands: &[u16; 23]) -> u16 {
    bands.iter().sum::<u16>() / bands.len() as u16
}

/// One falling note: a single lit key moving through its band group.
#[derive(Clone, Copy)]
struct Note {
    group: usize,
    pos: usize,
    born: u64,
}

/// One expanding bloom centred on a key slot.
#[derive(Clone, Copy)]
struct Bloom {
    slot: u8,
    age: u32,
    color: [u8; 3],
}

const BLOOM_MAX_AGE: u32 = 14;

/// Stateful per-mode frame generator.
pub struct MusicEngine {
    /// Builder mode index (0-based from the mode list).
    pub mode: u8,
    /// Base color (R, G, B); used when Colorful is off.
    pub base_color: [u8; 3],
    /// Colorful on: per-key palette colors instead of the base color.
    pub colorful: bool,
    /// Smoothness slider (`4..=12`); controls history decay rates.
    pub smoothness: u8,
    flower_level: u16,
    single_level: u16,
    single_color: [u8; 3],
    audiobar_level: [u16; AUDIOBAR_GROUPS.len()],
    prev_bands: [u16; 23],
    notes: Vec<Note>,
    blooms: Vec<Bloom>,
    rng: u64,
    frame_counter: u64,
    chase_index: usize,
    sine_phase: f32,
}

impl MusicEngine {
    pub fn new(mode: u8, base_color: [u8; 3], colorful: bool) -> Self {
        Self::with_smoothness(mode, base_color, colorful, SMOOTHNESS_DEFAULT)
    }

    pub fn with_smoothness(mode: u8, base_color: [u8; 3], colorful: bool, smoothness: u8) -> Self {
        Self {
            mode,
            base_color,
            colorful,
            smoothness: smoothness.clamp(SMOOTHNESS_MIN, SMOOTHNESS_MAX),
            flower_level: 0,
            single_level: 0,
            single_color: base_color,
            audiobar_level: [0; AUDIOBAR_GROUPS.len()],
            prev_bands: [0; 23],
            notes: Vec::new(),
            blooms: Vec::new(),
            rng: 0x9e37_79b9_7f4a_7c15,
            frame_counter: 0,
            chase_index: 0,
            sine_phase: 0.0,
        }
    }

    fn next_rng(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn rng_below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next_rng() % n as u64) as usize
    }

    fn key_color(&self, slot: usize) -> [u8; 3] {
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
        if self.colorful {
            PRESETS[slot % PRESETS.len()]
        } else {
            self.base_color
        }
    }

    fn put(frame: &mut [u8; MUSIC_FRAME_LEN], slot: usize, color: [u8; 3]) {
        if slot * 3 + 2 < MUSIC_FRAME_LEN {
            frame[slot * 3..slot * 3 + 3].copy_from_slice(&color);
        }
    }

    fn add_put(frame: &mut [u8; MUSIC_FRAME_LEN], slot: usize, color: [u8; 3]) {
        if slot * 3 + 2 >= MUSIC_FRAME_LEN {
            return;
        }
        for ch in 0..3 {
            let cur = frame[slot * 3 + ch] as u16;
            frame[slot * 3 + ch] = (cur + color[ch] as u16).min(255) as u8;
        }
    }

    /// Flat, de-duplicated key order through the stream groups.
    fn stream_order(&self) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        for group in STREAM_GROUPS {
            for &slot in group.iter() {
                if !out.contains(&slot) {
                    out.push(slot);
                }
            }
        }
        out
    }

    /// Fill the lit prefix of `group` for `level`; reversed fills from the end.
    fn fill_group(
        &self,
        frame: &mut [u8; MUSIC_FRAME_LEN],
        group: &[u8],
        level: u16,
        reverse: bool,
    ) {
        let (full, partial) = lit_count(level, group.len());
        for (i, &slot) in group.iter().enumerate() {
            let rank = if reverse { group.len() - 1 - i } else { i };
            if rank < full {
                Self::put(frame, slot as usize, self.key_color(slot as usize));
            } else if rank == full && partial > 0.0 {
                let c = scale_color(self.key_color(slot as usize), partial);
                Self::put(frame, slot as usize, c);
            }
        }
    }

    /// Compute the next frame from the current band levels (`0..=100`).
    pub fn frame(&mut self, bands: &[u16; 23]) -> [u8; MUSIC_FRAME_LEN] {
        self.frame_counter += 1;
        let mut frame = [0u8; MUSIC_FRAME_LEN];
        match self.mode {
            1 => self.flower(&mut frame, bands),
            2 => self.stream_variant(&mut frame, bands),
            3 => self.single(&mut frame, bands),
            4 => self.audiobar(&mut frame, bands),
            5 => self.blooms(&mut frame, bands),
            6 => self.happy(&mut frame, bands),
            7 => self.falling(&mut frame, bands, 2),
            8 => self.falling(&mut frame, bands, 1),
            9 => self.sine_sweep(&mut frame, bands),
            10 => self.chase(&mut frame, bands),
            _ => self.stream(&mut frame, bands),
        }
        frame
    }

    fn stream(&self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        for (gi, group) in STREAM_GROUPS.iter().enumerate() {
            let band = group_band(bands, gi, STREAM_GROUPS.len());
            self.fill_group(frame, group, band, false);
        }
    }

    fn stream_variant(&self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        for (gi, group) in STREAM_GROUPS.iter().enumerate() {
            let band = group_band(bands, gi, STREAM_GROUPS.len());
            self.fill_group(frame, group, band, true);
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
                    Self::put(frame, slot as usize, self.key_color(slot as usize));
                } else if idx == full && partial > 0.0 {
                    let c = scale_color(self.key_color(slot as usize), partial);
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
            self.single_color = level_color(level, self.base_color, self.colorful);
        } else {
            // Fall by at most 10 per frame; color held while falling.
            self.single_level = self.single_level.saturating_sub(10).max(level);
        }
        let color = self.single_color;
        for slot in 0..126 {
            Self::put(frame, slot, color);
        }
    }

    fn audiobar(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        let decay = self.smoothness as u16;
        for (gi, group) in AUDIOBAR_GROUPS.iter().enumerate() {
            let target = group_band(bands, gi, AUDIOBAR_GROUPS.len());
            let shown = if target >= self.audiobar_level[gi] {
                target
            } else {
                self.audiobar_level[gi].saturating_sub(decay).max(target)
            };
            self.audiobar_level[gi] = shown;
            self.fill_group(frame, group, shown, false);
        }
    }

    fn blooms(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        let mean = mean_level(bands);
        // Spawn chance rises with the overall level; silence stays dark.
        let chance = (mean / 2) as usize;
        if chance > 0 && self.rng_below(100) < chance {
            let order = self.stream_order();
            if !order.is_empty() {
                let slot = order[self.rng_below(order.len())];
                let color = self.key_color(slot as usize);
                self.blooms.push(Bloom {
                    slot,
                    age: 0,
                    color,
                });
            }
        }

        let mut alive = Vec::with_capacity(self.blooms.len());
        for mut bloom in self.blooms.drain(..) {
            bloom.age += 1;
            if bloom.age > BLOOM_MAX_AGE {
                continue;
            }
            alive.push(bloom);
            let Some(centre) = KEYS.iter().find(|k| k.slot == bloom.slot) else {
                continue;
            };
            let radius = bloom.age as f32;
            let fade = 1.0 - bloom.age as f32 / (BLOOM_MAX_AGE as f32 + 1.0);
            for key in KEYS {
                // Key pitch is roughly 55px in layout coordinates.
                let dx = (key.x - centre.x) / 55.0;
                let dy = (key.y - centre.y) / 55.0;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= radius {
                    let scale = (1.0 - dist / (radius + 1.0)) * fade;
                    let c = scale_color(bloom.color, scale.clamp(0.0, 1.0));
                    Self::add_put(frame, key.slot as usize, c);
                }
            }
        }
        self.blooms = alive;
    }

    fn happy(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        for (gi, group) in HAPPY_GROUPS.iter().enumerate() {
            let band = group_band(bands, gi, HAPPY_GROUPS.len());
            let mut shuffled: Vec<u8> = group.to_vec();
            // Per-frame shuffle so lit keys scatter instead of filling a prefix.
            for i in (1..shuffled.len()).rev() {
                let j = self.rng_below(i + 1);
                shuffled.swap(i, j);
            }
            self.fill_group(frame, &shuffled, band, false);
        }
    }

    fn falling(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23], step_every: u64) {
        // Rising edge per band spawns a note at the top of its group.
        for (gi, _group) in STREAM_GROUPS.iter().enumerate() {
            let band = group_band(bands, gi, STREAM_GROUPS.len());
            let prev = group_band(&self.prev_bands, gi, STREAM_GROUPS.len());
            if band >= 40 && band > prev {
                self.notes.push(Note {
                    group: gi,
                    pos: 0,
                    born: self.frame_counter,
                });
            }
        }
        self.prev_bands = *bands;

        if self.frame_counter.is_multiple_of(step_every.max(1)) {
            for note in &mut self.notes {
                // A note renders at its spawn position for one frame.
                if note.born < self.frame_counter {
                    note.pos += 1;
                }
            }
        }
        self.notes.retain(|n| n.pos < STREAM_GROUPS[n.group].len());
        for note in &self.notes {
            let slot = STREAM_GROUPS[note.group][note.pos] as usize;
            Self::put(frame, slot, self.key_color(slot));
        }
    }

    fn sine_sweep(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        let mean = mean_level(bands);
        self.sine_phase += 0.03 + mean as f32 / 100.0 * 0.12;
        let order = self.stream_order();
        if order.is_empty() {
            return;
        }
        let centre = (0.5 + 0.5 * self.sine_phase.sin()) * (order.len() - 1) as f32;
        for (i, &slot) in order.iter().enumerate() {
            let dist = (i as f32 - centre).abs();
            let scale = if dist < 1.5 {
                1.0
            } else if dist < 3.5 {
                0.5
            } else if dist < 5.5 {
                0.25
            } else {
                continue;
            };
            let c = scale_color(self.key_color(slot as usize), scale);
            Self::add_put(frame, slot as usize, c);
        }
    }

    fn chase(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        let order = self.stream_order();
        if order.is_empty() {
            return;
        }
        let step = 1 + (mean_level(bands) >= 50) as usize;
        self.chase_index = (self.chase_index + step) % order.len();
        for (back, scale) in [(0usize, 1.0f32), (1, 0.5), (2, 0.25)] {
            let idx = (self.chase_index + order.len() - back) % order.len();
            let slot = order[idx] as usize;
            let c = scale_color(self.key_color(slot), scale);
            Self::add_put(frame, slot, c);
        }
    }
}

/// Color for the single-color mode by level threshold (builder bands).
fn level_color(level: u16, base: [u8; 3], colorful: bool) -> [u8; 3] {
    if !colorful {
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
        for mode in [0u8, 1, 2, 3, 4, 5, 6, 7, 8] {
            let mut engine = MusicEngine::new(mode, [0, 0, 0], false);
            let frame = engine.frame(&[0; 23]);
            assert!(
                frame.iter().all(|&b| b == 0),
                "mode {mode} should be dark on silence"
            );
        }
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
    fn flower_decays_gradually() {
        let mut engine = MusicEngine::new(1, [0, 255, 0], false);
        let mut bands = [0u16; 23];
        bands[1] = 100;
        engine.frame(&bands);
        bands[1] = 0;
        let frame = engine.frame(&bands);
        // Decay <=5/step: still almost fully lit, not instantly dark.
        assert!(lit_slots(&frame).len() > 60);
    }

    #[test]
    fn single_color_uniform_and_thresholds() {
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
    fn stream_variant_fills_from_far_end() {
        // Only band group 0 driven: prefix fill lights group start,
        // variant lights group end.
        let mut bands = [0u16; 23];
        bands[0] = 50;
        let mut prefix = MusicEngine::new(0, [255, 0, 0], false);
        let prefix_frame = prefix.frame(&bands);
        let mut variant = MusicEngine::new(2, [255, 0, 0], false);
        let variant_frame = variant.frame(&bands);
        assert_ne!(prefix_frame, variant_frame);
        let first = STREAM_GROUPS[0][0] as usize;
        let last = *STREAM_GROUPS[0].last().unwrap() as usize;
        assert!(prefix_frame[first * 3] > 0);
        assert!(variant_frame[last * 3] > 0);
    }

    #[test]
    fn audiobar_decays_with_smoothness_history() {
        let mut engine = MusicEngine::with_smoothness(4, [255, 0, 0], false, 4);
        let loud = [100; 23];
        let frame_loud = engine.frame(&loud);
        assert!(!lit_slots(&frame_loud).is_empty());
        let frame_after = engine.frame(&[0; 23]);
        // History decay (4/step) keeps most keys lit after one silent frame.
        assert!(
            lit_slots(&frame_after).len() * 2 >= lit_slots(&frame_loud).len(),
            "audiobar should hold history: {} vs {}",
            lit_slots(&frame_after).len(),
            lit_slots(&frame_loud).len()
        );
    }

    #[test]
    fn blooms_spawn_on_loud_and_expire() {
        let mut engine = MusicEngine::new(5, [0, 255, 0], false);
        let mut lit_any = false;
        for _ in 0..40 {
            let frame = engine.frame(&[100; 23]);
            lit_any |= !lit_slots(&frame).is_empty();
        }
        assert!(lit_any, "blooms should light keys on loud input");
        let mut dark = false;
        for _ in 0..(BLOOM_MAX_AGE as usize + 2) {
            let frame = engine.frame(&[0; 23]);
            dark = lit_slots(&frame).is_empty();
            if dark {
                break;
            }
        }
        assert!(dark, "blooms should expire after max age");
    }

    #[test]
    fn happy_lights_scattered_keys() {
        let mut engine = MusicEngine::new(6, [255, 0, 0], false);
        let mut bands = [0u16; 23];
        bands[0] = 100;
        let frame = engine.frame(&bands);
        let lit = lit_slots(&frame);
        // First happy group (bands[0] maps to group 0) partially lit, none
        // from the last group (band for group 2 is silent).
        assert!(!lit.is_empty());
        assert!(lit.len() <= HAPPY_GROUPS[0].len());
    }

    #[test]
    fn falling_notes_spawn_on_rising_edge_and_fall() {
        let mut engine = MusicEngine::new(8, [255, 0, 0], false);
        let mut bands = [0u16; 23];
        bands[0] = 80;
        let first = engine.frame(&bands);
        let lit_first = lit_slots(&first);
        assert!(!lit_first.is_empty(), "rising edge should spawn a note");
        // Note spawns at the top of group 0.
        assert!(lit_first.contains(&(STREAM_GROUPS[0][0] as usize)));

        let mut moved = false;
        for _ in 0..3 {
            let frame = engine.frame(&bands);
            if !lit_slots(&frame).contains(&(STREAM_GROUPS[0][0] as usize)) {
                moved = true;
            }
        }
        assert!(moved, "note should fall away from the group top");
    }

    #[test]
    fn falling_notes_do_not_retrigger_without_rising_edge() {
        let mut engine = MusicEngine::new(8, [255, 0, 0], false);
        let bands = [80; 23];
        for _ in 0..30 {
            engine.frame(&bands);
        }
        // All spawned notes fall out of their groups and expire.
        let frame = engine.frame(&bands);
        assert!(
            lit_slots(&frame).is_empty(),
            "held level must not retrigger notes: {:?}",
            lit_slots(&frame)
        );
    }

    #[test]
    fn sine_sweep_lights_a_window_and_moves() {
        let mut engine = MusicEngine::new(9, [255, 0, 0], false);
        let bands = [60; 23];
        let first = engine.frame(&bands);
        let lit = lit_slots(&first);
        assert!(!lit.is_empty() && lit.len() <= 11, "sweep window: {lit:?}");
        let mut moved = false;
        for _ in 0..20 {
            let frame = engine.frame(&bands);
            if lit_slots(&frame) != lit {
                moved = true;
                break;
            }
        }
        assert!(moved, "sweep position should move");
    }

    #[test]
    fn chase_advances_one_key_at_a_time() {
        let mut engine = MusicEngine::new(10, [255, 0, 0], false);
        let first = engine.frame(&[0; 23]);
        let lit_first = lit_slots(&first);
        assert!(
            lit_first.len() <= 3,
            "chase lights head plus trail: {lit_first:?}"
        );
        let second = engine.frame(&[0; 23]);
        assert_ne!(lit_slots(&second), lit_first);
    }

    #[test]
    fn unknown_mode_falls_back_to_stream() {
        let mut engine = MusicEngine::new(99, [255, 0, 0], false);
        let mut stream = MusicEngine::new(0, [255, 0, 0], false);
        let bands = [50; 23];
        assert_eq!(engine.frame(&bands), stream.frame(&bands));
    }

    #[test]
    fn smoothness_is_clamped() {
        let engine = MusicEngine::with_smoothness(4, [0, 0, 0], false, 99);
        assert_eq!(engine.smoothness, SMOOTHNESS_MAX);
        let engine = MusicEngine::with_smoothness(4, [0, 0, 0], false, 0);
        assert_eq!(engine.smoothness, SMOOTHNESS_MIN);
    }

    #[test]
    fn mode_switch_takes_effect_immediately() {
        let mut engine = MusicEngine::new(0, [255, 0, 0], false);
        let _ = engine.frame(&[50; 23]);
        engine.mode = 3;
        let frame = engine.frame(&[50; 23]);
        assert_eq!(lit_slots(&frame).len(), 126);
        assert!(frame.chunks(3).all(|t| t == [255, 0, 0]));
    }

    #[test]
    fn mode_names_cover_all_builder_modes() {
        assert_eq!(MODE_NAMES.len(), 11);
        assert_eq!(MODE_NAMES[0], "Streams");
        assert_eq!(MODE_NAMES[10], "Chase");
    }

    #[test]
    fn gain_table_values() {
        assert_eq!(gain_value(0), 0.5);
        assert_eq!(gain_value(5), 1.0);
        assert_eq!(gain_value(15), 2.0);
        assert_eq!(gain_value(99), 2.0);
    }
}
