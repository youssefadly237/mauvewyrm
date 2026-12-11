//! Per-mode color computation: band levels in, one 378-byte frame out.
//!
//! Each mode is parallel to an original music effect (named per mode
//! in `MODE_NAMES` below): `0` streams, `1` flower rings, `2` offset
//! streams, `3` single color, `4` cascade, `5` blooms, `6` happy,
//! `7` falling notes, `8` closing fronts, `9` sine wave, `10` chase.
//! Unknown indices fall back to streams.

use super::layouts::{AUDIOBAR_LINES, FLOWER_GROUPS, HAPPY_LINES, ROW_GROUPS};
use super::{GAIN_MAX_INDEX, SMOOTHNESS_DEFAULT, SMOOTHNESS_MAX, SMOOTHNESS_MIN};
use crate::k::k681::layout::KEYS;
use crate::k::k681::protocol::MUSIC_FRAME_LEN;
use std::collections::VecDeque;

/// Gain slider position to multiplier (16 positions, `0.5..=2.0`).
pub fn gain_value(index: u8) -> f32 {
    0.5 + 0.1 * index.min(GAIN_MAX_INDEX) as f32
}

/// Display names for modes `0..=10` (original names in trailing comments).
pub const MODE_NAMES: [&str; 11] = [
    "Streams",        // "Audio dance - soft"
    "Flower",         // "Dazzling - rock"
    "Offset streams", // "Clouds rise and snow fly - routine"
    "Single color",   // "Light Field Change - voice"
    "Cascade",        // "The gurgling stream - regular"
    "Blooms",         // "Blooming - passion"
    "Happy",          // "Pearl falling jade plate - rock"
    "Falling notes",  // "Clouds follow the moon - passion"
    "Closing fronts", // "Mountains and Flowing Waters - regular"
    "Sine wave",      // "Raining like silk - regular"
    "Chase",          // no named counterpart
];

/// Lit-key count and partial fraction for a level and group size.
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

fn scale_color_by_factor(color: [u8; 3], scale: f32) -> [u8; 3] {
    // Truncating per-channel scale.
    color.map(|c| (c as f32 * scale).clamp(0.0, 255.0) as u8)
}

/// One falling note (mode 7): a segment travelling through its group.
#[derive(Clone, Copy)]
struct FallNote {
    group: usize,
    start: usize,
    len: usize,
    pos: usize,
    kind: u8,
}

/// One expanding bloom (mode 5).
#[derive(Clone, Copy)]
struct Bloom {
    cx: f32,
    cy: f32,
    progress: f32,
    duration: f32,
    step: f32,
    color: [u8; 3],
}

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
    /// Mode 4 delay line of band 1 (front = most recent).
    history: VecDeque<u16>,
    prev_band1: u16,
    prev_band1_flag: bool,
    prev_band2: u16,
    prev_band2_flag: bool,
    bloom: Option<Bloom>,
    idle_counter: u8,
    flash: u8,
    fall_gate: bool,
    notes: Vec<FallNote>,
    sparkle_active: [bool; 6],
    sparkle_offset: [usize; 6],
    sine_phase: i32,
    rng: u64,
    frame_counter: u64,
    chase_index: usize,
}

impl MusicEngine {
    pub fn new(mode: u8, base_color: [u8; 3], colorful: bool) -> Self {
        Self::with_smoothness(mode, base_color, colorful, SMOOTHNESS_DEFAULT)
    }

    pub fn with_smoothness(mode: u8, base_color: [u8; 3], colorful: bool, smoothness: u8) -> Self {
        // Seed from wall-clock time so random elements vary per run.
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| (d.as_nanos() as u64) ^ ((d.as_nanos() >> 64) as u64))
            .unwrap_or(0);
        Self {
            mode,
            base_color,
            colorful,
            smoothness: smoothness.clamp(SMOOTHNESS_MIN, SMOOTHNESS_MAX),
            flower_level: 0,
            single_level: 0,
            single_color: base_color,
            history: VecDeque::new(),
            prev_band1: 0,
            prev_band1_flag: false,
            prev_band2: 0,
            prev_band2_flag: false,
            bloom: None,
            idle_counter: 0,
            flash: 0,
            fall_gate: false,
            notes: Vec::new(),
            sparkle_active: [false; 6],
            sparkle_offset: [0; 6],
            sine_phase: 360,
            rng: (0x9e37_79b9_7f4a_7c15 ^ seed) | 1,
            frame_counter: 0,
            chase_index: 0,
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

    fn rng_unit(&mut self) -> f32 {
        (self.next_rng() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn key_color(&self, slot: usize) -> [u8; 3] {
        if self.colorful {
            self.colorful_color(slot)
        } else {
            self.base_color
        }
    }

    /// Colorful palette, parallel to the built-in Colorful effect: a
    /// smooth gradient cycling through endpoint colors, interpolated
    /// per channel along the key order and drifting over time.
    fn colorful_color(&self, slot: usize) -> [u8; 3] {
        const ENDPOINTS: [[u8; 3]; 8] = [
            [255, 0, 0],
            [255, 0, 255],
            [255, 255, 0],
            [0, 255, 255],
            [0, 0, 255],
            [0, 255, 0],
            [255, 128, 0],
            [0, 128, 0],
        ];
        // Gradient position: two steps per slot along the key order,
        // advancing slowly with time so the gradient flows.
        let pos = slot as f32 * 2.0 + self.frame_counter as f32 * 0.5;
        let segment = (pos / 30.0).floor();
        let index = (segment as usize) % ENDPOINTS.len();
        let next = (index + 1) % ENDPOINTS.len();
        let t = (pos / 30.0).fract();
        let (a, b) = (ENDPOINTS[index], ENDPOINTS[next]);
        std::array::from_fn(|ch| {
            (t * (a[ch] as f32 - b[ch] as f32) + b[ch] as f32)
                .round()
                .clamp(0.0, 255.0) as u8
        })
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

    /// Fill the lit prefix of `group` for `level`.
    fn fill_group(&self, frame: &mut [u8; MUSIC_FRAME_LEN], group: &[u8], level: u16) {
        let (full, partial) = lit_count(level, group.len());
        for (i, &slot) in group.iter().enumerate() {
            if i < full {
                Self::put(frame, slot as usize, self.key_color(slot as usize));
            } else if i == full && partial > 0.0 {
                let c = scale_color_by_factor(self.key_color(slot as usize), partial);
                Self::put(frame, slot as usize, c);
            }
        }
    }

    /// Fill whole subgroups of a line by level fraction; the subgroup
    /// after the lit prefix is scaled by the partial fraction.
    fn fill_line(&self, frame: &mut [u8; MUSIC_FRAME_LEN], subgroups: &[&[u8]], level: u16) {
        let (full, partial) = lit_count(level, subgroups.len());
        for (gi, sub) in subgroups.iter().enumerate() {
            if gi < full {
                for &slot in *sub {
                    Self::put(frame, slot as usize, self.key_color(slot as usize));
                }
            } else if gi == full && partial > 0.0 {
                for &slot in *sub {
                    let c = scale_color_by_factor(self.key_color(slot as usize), partial);
                    Self::put(frame, slot as usize, c);
                }
            }
        }
    }

    /// Rising-edge flag transition helper (built-in trigger pattern):
    /// returns true when the comparison flag flips low->high while high.
    fn rising_trigger(limit: u16, cur: u16, prev: &mut u16, prev_flag: &mut bool) -> bool {
        let flag = *prev < cur;
        let fired = flag != *prev_flag && *prev_flag && cur > limit;
        if flag != *prev_flag {
            *prev_flag = flag;
        }
        *prev = cur;
        fired
    }

    /// Compute the next frame from the current band levels (`0..=100`).
    pub fn frame(&mut self, bands: &[u16; 23]) -> [u8; MUSIC_FRAME_LEN] {
        self.frame_counter += 1;
        let mut frame = [0u8; MUSIC_FRAME_LEN];
        match self.mode {
            1 => self.flower(&mut frame, bands),
            2 => self.stream_variant(&mut frame, bands),
            3 => self.single(&mut frame, bands),
            4 => self.delay_cascade(&mut frame, bands),
            5 => self.blooms(&mut frame, bands),
            6 => self.happy(&mut frame, bands),
            7 => self.falling_notes(&mut frame, bands),
            8 => self.sparkle_fall(&mut frame, bands),
            9 => self.sine_wave(&mut frame, bands),
            10 => self.chase(&mut frame),
            _ => self.stream(&mut frame, bands),
        }
        frame
    }

    fn stream(&self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        for (li, line) in AUDIOBAR_LINES.iter().enumerate() {
            self.fill_line(frame, line, bands[li + 1]);
        }
    }

    fn stream_variant(&self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        // Row groups, driven by bands offset by one; the lit fraction
        // uses the first row's key count as the total for every row.
        let total = ROW_GROUPS[0].len();
        for (gi, group) in ROW_GROUPS.iter().enumerate() {
            let (full, partial) = lit_count(bands[gi + 1], total);
            for (i, &slot) in group.iter().enumerate() {
                if i < full {
                    Self::put(frame, slot as usize, self.key_color(slot as usize));
                } else if i == full && partial > 0.0 {
                    let c = scale_color_by_factor(self.key_color(slot as usize), partial);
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
                    Self::put(frame, slot as usize, self.key_color(slot as usize));
                } else if idx == full && partial > 0.0 {
                    let c = scale_color_by_factor(self.key_color(slot as usize), partial);
                    Self::put(frame, slot as usize, c);
                }
                idx += 1;
            }
        }
    }

    fn single(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        let level = if bands[2] > 0 { bands[2] } else { bands[12] }.min(100);
        // Brightness scales truncatingly by level/100. With Colorful on,
        // the threshold color and level are held with hysteresis (decay
        // at most 10/frame); otherwise the base color scales directly
        // by the current input level.
        let color = if self.colorful {
            if level < self.single_level {
                let drop = (self.single_level - level).min(10);
                self.single_level = self.single_level.saturating_sub(drop);
            } else {
                self.single_level = level;
                self.single_color = level_color(level, self.base_color, true);
            }
            scale_color_by_level(self.single_color, self.single_level)
        } else {
            scale_color_by_level(self.base_color, level)
        };
        for slot in 0..126 {
            Self::put(frame, slot, color);
        }
    }

    fn delay_cascade(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        self.history.push_front(bands[1].min(100));
        while self.history.len() > AUDIOBAR_LINES.len() {
            self.history.pop_back();
        }
        for (li, line) in AUDIOBAR_LINES.iter().enumerate() {
            let level = self.history.get(li).copied().unwrap_or(0);
            self.fill_line(frame, line, level);
        }
    }

    fn canvas_bounds(&self) -> (f32, f32, f32, f32) {
        let (mut min_x, mut min_y) = (f32::MAX, f32::MAX);
        let (mut max_x, mut max_y) = (0.0f32, 0.0f32);
        for key in KEYS {
            min_x = min_x.min(key.x);
            min_y = min_y.min(key.y);
            max_x = max_x.max(key.x + key.w);
            max_y = max_y.max(key.y + key.h);
        }
        (min_x, min_y, max_x, max_y)
    }

    fn pick_color(&mut self) -> [u8; 3] {
        if self.colorful {
            let index = self.rng_below(8);
            self.key_color(index)
        } else {
            self.base_color
        }
    }

    fn blooms(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        let (min_x, min_y, max_x, max_y) = self.canvas_bounds();
        let cur = bands[1].min(100);
        let fired = Self::rising_trigger(49, cur, &mut self.prev_band1, &mut self.prev_band1_flag);
        if fired && self.bloom.is_none() {
            let unit = (max_x - min_x) / 720.0;
            let duration = cur as f32 * (1.0 + self.rng_below(3) as f32);
            self.bloom = Some(Bloom {
                cx: min_x + self.rng_below(720) as f32 * unit,
                cy: (min_y + max_y) / 2.0 + (self.rng_below(81) as f32 - 40.0) * unit,
                progress: 0.0,
                duration,
                step: (duration / 5.0).max(1.0),
                color: self.pick_color(),
            });
        }

        if let Some(bloom) = self.bloom.as_mut() {
            bloom.progress += bloom.step;
            let unit = (max_x - min_x) / 720.0;
            let half = (bloom.progress / 2.0).max(1.0);
            for key in KEYS {
                let cx = key.x + key.w / 2.0;
                let cy = key.y + key.h / 2.0;
                let dx = (cx - bloom.cx) / unit;
                let dy = (cy - bloom.cy) / unit;
                let frac = (dx * dx + dy * dy).sqrt() / half;
                if frac <= 1.0 {
                    // Brightness rings from the center outward.
                    let ring = if frac < 0.2 {
                        1.0
                    } else if frac < 0.4 {
                        0.7
                    } else if frac < 0.7 {
                        0.4
                    } else {
                        0.2
                    };
                    let c = scale_color_by_factor(bloom.color, ring);
                    Self::add_put(frame, key.slot as usize, c);
                }
            }
            if bloom.progress >= bloom.duration {
                self.bloom = None;
            }
            return;
        }

        // Idle rects: every third frame, two rectangles sized by
        // bands 1 and 2 at random positions.
        self.idle_counter += 1;
        if self.idle_counter < 3 {
            return;
        }
        self.idle_counter = 0;
        let unit = (max_x - min_x) / 720.0;
        for band_idx in [1usize, 2] {
            let level = bands[band_idx].min(100) as f32;
            let size = level * (0.5 + self.rng_unit()) * unit;
            if size <= 0.0 {
                continue;
            }
            let left = min_x + self.rng_unit() * (max_x - min_x - size).max(0.0);
            let top = min_y + self.rng_unit() * (max_y - min_y - size).max(0.0);
            let color = self.pick_color();
            for key in KEYS {
                let cx = key.x + key.w / 2.0;
                let cy = key.y + key.h / 2.0;
                if cx >= left && cx <= left + size && cy >= top && cy <= top + size {
                    Self::put(frame, key.slot as usize, color);
                }
            }
        }
    }

    fn happy(&self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        for (li, line) in HAPPY_LINES.iter().enumerate() {
            self.fill_line(frame, line, bands[li + 1]);
        }
    }

    fn falling_notes(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        let cur = bands[2].min(100);
        if Self::rising_trigger(59, cur, &mut self.prev_band2, &mut self.prev_band2_flag)
            && self.flash == 0
        {
            self.flash = 2;
        }

        // Trigger flash: whole keyboard lit for two frames.
        if self.flash > 0 {
            self.flash -= 1;
            for slot in 0..126 {
                Self::put(frame, slot, self.key_color(slot));
            }
            return;
        }

        // Notes update every second frame.
        self.fall_gate = !self.fall_gate;
        if !self.fall_gate {
            return;
        }

        // Spawn a note in each free group with signal: random start in
        // the first third, length from the band level, kind 1..=3.
        for (gi, group) in ROW_GROUPS.iter().enumerate() {
            let band = bands[gi + 1].min(100) as usize;
            let occupied = self.notes.iter().any(|n| n.group == gi);
            if occupied || band == 0 {
                continue;
            }
            let size = group.len();
            let start = self.rng_below(size / 3 + 1);
            let mut len = band * size / 100 + 1;
            if start + len > size {
                len = size.saturating_sub(start + 1);
            }
            let kind = (self.rng_below(3) + 1) as u8;
            self.notes.push(FallNote {
                group: gi,
                start,
                len,
                pos: 0,
                kind,
            });
        }

        // Render and advance: kinds 1-2 grow a segment from the start
        // offset; kind 3 flashes the whole group once then frees.
        let mut notes = std::mem::take(&mut self.notes);
        let mut alive = Vec::with_capacity(notes.len());
        for mut note in notes.drain(..) {
            let group = ROW_GROUPS[note.group];
            if note.kind == 3 {
                for &slot in group.iter() {
                    Self::put(frame, slot as usize, self.key_color(slot as usize));
                }
                continue;
            }
            let drawn = note.pos.min(note.len);
            for &slot in &group[note.start..note.start + drawn] {
                Self::put(frame, slot as usize, self.key_color(slot as usize));
            }
            note.pos += if note.len <= 6 { 1 } else { 2 };
            if note.pos <= note.len {
                alive.push(note);
            }
        }
        self.notes = alive;
    }

    fn sparkle_fall(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        let cur = bands[1].min(100);
        if Self::rising_trigger(59, cur, &mut self.prev_band1, &mut self.prev_band1_flag)
            && self.flash == 0
        {
            self.flash = 2;
        }
        if self.flash > 0 {
            self.flash -= 1;
            return;
        }

        self.fall_gate = !self.fall_gate;
        if !self.fall_gate {
            return;
        }

        for (gi, group) in ROW_GROUPS.iter().enumerate() {
            let band = bands[gi + 1].min(100);
            let half = group.len() / 2;
            // Scaled level for the inactive sparkle width (x1.3, clamp).
            let scaled = ((band as f32 * 1.3) as u16).min(100);
            let (lit, _) = lit_count(scaled, half);

            if !self.sparkle_active[gi] && band >= 50 {
                self.sparkle_active[gi] = true;
                self.sparkle_offset[gi] = 0;
            }

            if self.sparkle_active[gi] {
                // Two fronts closing in from both ends: keys within
                // `offset` of either end are lit.
                let offset = self.sparkle_offset[gi];
                for counter in 0..=half {
                    let idx = half - counter;
                    if counter <= offset {
                        let slot = group[idx] as usize;
                        Self::put(frame, slot, self.key_color(slot));
                    }
                }
                for (counter, &slot) in group[half + 1..].iter().enumerate() {
                    if counter <= offset {
                        let slot = slot as usize;
                        Self::put(frame, slot, self.key_color(slot));
                    }
                }
                // Advance the fronts: +2 for large groups (until near
                // the middle), +1 otherwise; deactivate past the middle.
                let offset = &mut self.sparkle_offset[gi];
                if group.len() > 15 && *offset < half.saturating_sub(2) {
                    *offset += 2;
                } else {
                    *offset += 1;
                }
                if self.sparkle_offset[gi] > half {
                    self.sparkle_active[gi] = false;
                }
            } else if lit > 0 && self.rng_below(3) == 2 {
                // Inactive sparkle: keys within `lit` of either end,
                // shown only on a one-in-three roll for this group.
                for counter in 0..=half {
                    if counter <= lit {
                        let slot = group[half - counter] as usize;
                        Self::put(frame, slot, self.key_color(slot));
                    }
                }
                for (counter, &slot) in group[half + 1..].iter().enumerate() {
                    if counter <= lit {
                        let slot = slot as usize;
                        Self::put(frame, slot, self.key_color(slot));
                    }
                }
            }
        }
    }

    fn sine_wave(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN], bands: &[u16; 23]) {
        // Sine wave across the physical key coordinates: x sweeps
        // across the canvas while y oscillates around the center by
        // an amplitude from band 1; each sample lights the key whose
        // rectangle contains the point. Phase decrements 20 degrees
        // per frame over 720.
        self.sine_phase -= 20;
        if self.sine_phase < 0 {
            self.sine_phase = 720;
        }
        let (min_x, min_y, max_x, max_y) = self.canvas_bounds();
        let unit = (max_x - min_x) / 720.0;
        let band = bands[1].min(100) as i32;
        let left = band * 126 / 100;
        let center_x = (min_x + max_x) / 2.0;
        let center_y = (min_y + max_y) / 2.0;
        let mut counter = 0i32;
        while counter <= 720 {
            let x = center_x + (counter as f32 - 360.0) * unit;
            let degrees = (self.sine_phase + counter) as f32;
            let y = center_y + degrees.to_radians().sin() * left as f32 * unit;
            for key in KEYS {
                if x >= key.x && x < key.x + key.w && y >= key.y && y < key.y + key.h {
                    let slot = key.slot as usize;
                    Self::put(frame, slot, self.key_color(slot));
                    break;
                }
            }
            counter += 63;
        }
    }

    fn chase(&mut self, frame: &mut [u8; MUSIC_FRAME_LEN]) {
        let total: usize = ROW_GROUPS.iter().map(|g| g.len()).sum();
        if total == 0 {
            return;
        }
        self.chase_index = (self.chase_index + 1) % total;
        let mut remaining = self.chase_index;
        for group in ROW_GROUPS {
            if remaining < group.len() {
                let slot = group[remaining] as usize;
                Self::put(frame, slot, self.key_color(slot));
                return;
            }
            remaining -= group.len();
        }
    }
}

/// Truncating per-channel color scale by `level / 100`.
fn scale_color_by_level(color: [u8; 3], level: u16) -> [u8; 3] {
    color.map(|c| ((c as u16 * level.min(100)) / 100) as u8)
}

/// Color for the single-color mode by level threshold.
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
        // Brightness scales by level/100: 255 * 80 / 100 = 204.
        assert!(frame.chunks(3).all(|t| t == [0, 204, 0]));

        let mut engine = MusicEngine::new(3, [0, 255, 0], true);
        let frame = engine.frame(&bands);
        // Threshold orange at level 80, scaled by 80/100.
        assert!(frame.chunks(3).all(|t| t == [204, 102, 0]));
    }

    #[test]
    fn stream_full_bands_light_all_group_keys() {
        let mut engine = MusicEngine::new(0, [255, 0, 0], false);
        let frame = engine.frame(&[100; 23]);
        let lit = lit_slots(&frame);
        let unique: std::collections::HashSet<u8> = AUDIOBAR_LINES
            .iter()
            .flat_map(|line| line.iter().flat_map(|sub| sub.iter().copied()))
            .collect();
        assert_eq!(lit.len(), unique.len());
    }

    #[test]
    fn stream_is_driven_per_band() {
        // Band 1 drives audiobar line 0 only (bands offset by one).
        let mut engine = MusicEngine::new(0, [255, 0, 0], false);
        let mut bands = [0u16; 23];
        bands[1] = 100;
        let frame = engine.frame(&bands);
        let lit = lit_slots(&frame);
        let line0: std::collections::HashSet<u8> = AUDIOBAR_LINES[0]
            .iter()
            .flat_map(|sub| sub.iter().copied())
            .collect();
        assert_eq!(lit.len(), line0.len());
        assert!(line0.contains(&(AUDIOBAR_LINES[0][0][0])));
    }

    #[test]
    fn stream_variant_uses_offset_bands_prefix() {
        // Group 0 of the variant is driven by band 1, filled as a prefix.
        let mut engine = MusicEngine::new(2, [255, 0, 0], false);
        let mut bands = [0u16; 23];
        bands[1] = 50;
        let frame = engine.frame(&bands);
        let lit = lit_slots(&frame);
        let group = ROW_GROUPS[0];
        assert!(lit.contains(&(group[0] as usize)));
        assert!(!lit.contains(&(group[group.len() - 1] as usize)));
    }

    #[test]
    fn audiobar_is_delay_line_of_band1() {
        let mut engine = MusicEngine::new(4, [255, 0, 0], false);
        let mut bands = [0u16; 23];
        bands[1] = 100;
        let frame1 = engine.frame(&bands);
        // Current level shows in group 0 only.
        assert!(lit_slots(&frame1).contains(&(AUDIOBAR_LINES[0][0][0] as usize)));
        assert!(!lit_slots(&frame1).contains(&(AUDIOBAR_LINES[1][0][0] as usize)));
        // Next (silent) frame: level has delayed into group 1.
        let frame2 = engine.frame(&[0; 23]);
        assert!(!lit_slots(&frame2).contains(&(AUDIOBAR_LINES[0][0][0] as usize)));
        assert!(lit_slots(&frame2).contains(&(AUDIOBAR_LINES[1][0][0] as usize)));
    }

    #[test]
    fn blooms_spawn_on_loud_and_expire() {
        let mut engine = MusicEngine::new(5, [0, 255, 0], false);
        let mut bands = [0u16; 23];
        bands[1] = 100;
        bands[2] = 100;
        let mut lit_any = false;
        for _ in 0..40 {
            let frame = engine.frame(&bands);
            lit_any |= !lit_slots(&frame).is_empty();
        }
        assert!(lit_any, "blooms should light keys on loud input");
        let mut dark = false;
        for _ in 0..30 {
            let frame = engine.frame(&[0; 23]);
            dark = lit_slots(&frame).is_empty();
            if dark {
                break;
            }
        }
        assert!(dark, "blooms should expire after max age");
    }

    #[test]
    fn happy_prefix_fill() {
        let mut engine = MusicEngine::new(6, [255, 0, 0], false);
        let mut bands = [0u16; 23];
        bands[1] = 100;
        let frame = engine.frame(&bands);
        let lit = lit_slots(&frame);
        let line0: usize = HAPPY_LINES[0].iter().map(|sub| sub.len()).sum();
        assert_eq!(lit.len(), line0);
        assert!(lit.contains(&(HAPPY_LINES[0][0][0] as usize)));
    }

    #[test]
    fn falling_notes_flash_then_spawn() {
        let mut engine = MusicEngine::new(7, [255, 0, 0], false);
        // Rising edge on band 2 above 59: the trigger fires on the
        // frame the rising flag flips back while still above 59.
        let mut bands = [0u16; 23];
        bands[2] = 30;
        engine.frame(&bands);
        bands[2] = 80;
        engine.frame(&bands);
        let flash1 = engine.frame(&bands);
        assert_eq!(
            lit_slots(&flash1).len(),
            126,
            "trigger should flash all keys"
        );
        let flash2 = engine.frame(&bands);
        assert_eq!(lit_slots(&flash2).len(), 126);
        // Notes then spawn in group 1 (driven by band 2) and travel.
        let mut saw_note = false;
        for _ in 0..10 {
            let frame = engine.frame(&bands);
            if !lit_slots(&frame).is_empty() {
                saw_note = true;
            }
        }
        assert!(saw_note, "notes should appear after the flash");
    }

    #[test]
    fn sparkle_fall_activates_on_loud_band() {
        let mut engine = MusicEngine::new(8, [255, 0, 0], false);
        let mut bands = [0u16; 23];
        bands[1] = 40;
        engine.frame(&bands);
        bands[1] = 100;
        let mut lit_any = false;
        for _ in 0..20 {
            let frame = engine.frame(&bands);
            lit_any |= !lit_slots(&frame).is_empty();
        }
        assert!(lit_any, "sparkle fall should light keys on loud input");
    }

    #[test]
    fn sine_wave_lights_a_wave_and_moves() {
        let mut engine = MusicEngine::new(9, [255, 0, 0], false);
        let mut bands = [0u16; 23];
        bands[1] = 80;
        let first = engine.frame(&bands);
        let lit = lit_slots(&first);
        assert!(!lit.is_empty() && lit.len() <= 30, "wave keys: {lit:?}");
        let mut moved = false;
        for _ in 0..20 {
            let frame = engine.frame(&bands);
            if lit_slots(&frame) != lit {
                moved = true;
                break;
            }
        }
        assert!(moved, "wave phase should advance");
    }

    #[test]
    fn chase_advances_one_key_at_a_time() {
        let mut engine = MusicEngine::new(10, [255, 0, 0], false);
        let first = engine.frame(&[0; 23]);
        let lit_first = lit_slots(&first);
        assert_eq!(lit_first.len(), 1, "chase lights exactly one key");
        let second = engine.frame(&[0; 23]);
        assert_eq!(lit_slots(&second).len(), 1);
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
    fn mode_switch_takes_effect_immediately() {
        let mut engine = MusicEngine::new(0, [255, 0, 0], false);
        let _ = engine.frame(&[50; 23]);
        engine.mode = 3;
        let frame = engine.frame(&[50; 23]);
        assert_eq!(lit_slots(&frame).len(), 126);
        // Non-colorful single mode scales base color by level/100.
        assert!(frame.chunks(3).all(|t| t == [127, 0, 0]));
    }

    #[test]
    fn mode_names_cover_all_modes() {
        assert_eq!(MODE_NAMES.len(), 11);
        assert_eq!(MODE_NAMES[5], "Blooms");
        assert_eq!(MODE_NAMES[10], "Chase");
    }

    #[test]
    fn smoothness_is_clamped() {
        let engine = MusicEngine::with_smoothness(4, [0, 0, 0], false, 99);
        assert_eq!(engine.smoothness, SMOOTHNESS_MAX);
        let engine = MusicEngine::with_smoothness(4, [0, 0, 0], false, 0);
        assert_eq!(engine.smoothness, SMOOTHNESS_MIN);
    }

    #[test]
    fn colorful_gradient_is_smooth_and_varies() {
        let engine = MusicEngine::new(0, [0, 0, 0], true);
        let a = engine.key_color(0);
        let b = engine.key_color(1);
        let far = engine.key_color(60);
        // Adjacent slots interpolate (small per-channel steps)...
        for ch in 0..3 {
            assert!(
                (a[ch] as i32 - b[ch] as i32).abs() <= 20,
                "adjacent colors should be close: {a:?} vs {b:?}"
            );
        }
        // ...while distant slots differ.
        assert_ne!(a, far);
        assert_ne!(engine.rng, 0);
    }

    #[test]
    fn gain_table_values() {
        assert_eq!(gain_value(0), 0.5);
        assert_eq!(gain_value(5), 1.0);
        assert_eq!(gain_value(15), 2.0);
        assert_eq!(gain_value(99), 2.0);
    }
}
