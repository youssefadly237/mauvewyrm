//! LED effect simulation for the Preview tab.
//!
//! Each effect keeps its own counters, per-key colour structs
//! and marker bytes, stepped at the effect's frame threshold
//! and rendered to a 378-byte frame (one RGB triplet per key).
//! Colours come from the RGB table record for the effect
//! (colour index 0..=6) or from a shared hue cycle (index 7).

use crate::k::k681::fw_tables::{
    ARM_COORD, FADE_RAMP, FETCH1, FRAME_THRESHOLDS, RAMP, SLOT_GATE, SPECTRUM, WINDMILL_HUE,
};
use crate::k::k681::layout::{KEYS, KNOB_SLOT};
use crate::k::k681::protocol::{
    LED_EFFECT_BLOSSOMING, LED_EFFECT_COLORFUL_WATERFALL, LED_EFFECT_FIXED_ON,
    LED_EFFECT_FLASH_AWAY, LED_EFFECT_NEON_STREAM, LED_EFFECT_OFF, LED_EFFECT_RAINBOW,
    LED_EFFECT_RAINBOW_WHEEL, LED_EFFECT_RAINDROPS, LED_EFFECT_REACTION, LED_EFFECT_RESPIRE,
    LED_EFFECT_RETINUE_SCANNING, LED_EFFECT_RETRO_SNAKE, LED_EFFECT_RIPPLES_SHINING,
    LED_EFFECT_ROTATING_STORM, LED_EFFECT_ROTATING_WINDMILL, LED_EFFECT_SELF_DEFINE,
    LED_EFFECT_SHADOW_DISAPPEAR, LED_EFFECT_SINE_WAVE, LED_EFFECT_STARS_TWINKLE, LedParams,
    MUSIC_FRAME_LEN, led_effect_id, led_params,
};

const MARKER_FULL: u8 = 0x20;
/// Fetch-table group values at or above this limit are skipped.
const FETCH_GROUP_LIMIT: u8 = 0x15;
const SPECTRUM_INDEX_MAX: u8 = 0xBF;
const EMPTY_BYTE: u8 = 0xFF;
/// Brightness-byte bit selecting phase-counter direction.
const DIRECTION_BIT: u8 = 0x80;
/// Phase counter ranges (steps within `[0, range)`).
const PHASE_RANGE_FADE: u8 = 0x80;
const PHASE_RANGE_SPECTRUM: u8 = 0xC0;
const PHASE_RANGE_NEON_RECORD: u8 = 0x60;
const NEON_INDEX_LIMIT: u8 = 0x5F;
/// Spectrum advance wrap constants per effect.
const WRAP_ARM: u8 = 0x4D;
const WRAP_RESPPIRE: u8 = 0x46;
const WRAP_NEON: u8 = 0xAA;
const WRAP_NEON_GRADIENT: u8 = 0x47;
const WRAP_WATERFALL: u8 = 0x59;
/// LFSR state byte xor constants (by byte position).
const LFSR_XOR: [u8; 4] = [0xCC, 0x4C, 0x4E, 0xCE];
/// LFSR reseed byte for the first two state bytes.
const LFSR_SEED: u8 = 0xA5;
const LFSR_RETURN_MASK: u8 = 0x7F;
const MARKER_RANGE: u16 = 128;
const GROUP_MASK: usize = 0x1F;

/// Whether the LED block selects a standard effect (1..=0x12),
/// whose simulated frame Preview should show.
pub fn active(block: &[u8]) -> bool {
    matches!(
        led_effect_id(block),
        Some(LED_EFFECT_FIXED_ON..=LED_EFFECT_ROTATING_STORM)
    )
}

/// Whether the LED block's effect animates in Preview.
pub fn animates(block: &[u8]) -> bool {
    match led_effect_id(block) {
        Some(LED_EFFECT_OFF | LED_EFFECT_FIXED_ON | LED_EFFECT_SELF_DEFINE) | None => false,
        Some(_) => true,
    }
}

/// Stateful effect simulator. One frame step per threshold
/// interval; `advance` runs as many steps as elapsed time
/// requires.
#[derive(Clone)]
pub struct Sim {
    effect: u8,
    acc_ms: u32,
    frame_no: u64,
    c08ba: u8,
    snake_row: u8,
    snake_col: u8,
    snake_col_dir: bool,
    snake_row_dir: bool,
    wheel_state: [u8; 16],
    lfsr: [u8; 4],
    structs: [[u8; 3]; 96],
    markers: [u8; 96],
    star_mask: [bool; 96],
    star_counter: u8,
    waves: Vec<Wave>,
    fb: FeedbackBuffers,
    seed_counter: u8,
    seed_toggle: bool,
    render_acc_ms: u32,
    out: Vec<u8>,
}

/// Feedback-wave group mask buffers, one mask byte per group
/// (0..15), bit per key (0..5): `z` copies toward higher
/// groups, `y` copies toward group 0, `x` shifts toward
/// higher keys, `w` shifts toward key 0.
#[derive(Clone)]
struct FeedbackBuffers {
    z: [u8; 16],
    y: [u8; 16],
    x: [u8; 16],
    w: [u8; 16],
}

impl FeedbackBuffers {
    fn clear(&mut self) {
        self.z = [0; 16];
        self.y = [0; 16];
        self.x = [0; 16];
        self.w = [0; 16];
    }

    fn seed_all(&mut self, group: usize, bit: u8) {
        self.z[group] |= bit;
        self.y[group] |= bit;
        self.x[group] |= bit;
        self.w[group] |= bit;
    }
}

#[derive(Clone, Copy)]
struct Wave {
    slot: u8,
    frame: u64,
}

impl Default for Sim {
    fn default() -> Self {
        Self::new()
    }
}

impl Sim {
    pub fn new() -> Self {
        let mut sim = Self {
            effect: EMPTY_BYTE,
            acc_ms: 0,
            frame_no: 0,
            c08ba: 0,
            snake_row: 0,
            snake_col: 0,
            snake_col_dir: true,
            snake_row_dir: true,
            wheel_state: [EMPTY_BYTE; 16],
            lfsr: [0; 4],
            structs: [[0; 3]; 96],
            markers: [0; 96],
            star_mask: [false; 96],
            star_counter: 0,
            waves: Vec::new(),
            fb: FeedbackBuffers {
                z: [0; 16],
                y: [0; 16],
                x: [0; 16],
                w: [0; 16],
            },
            seed_counter: 0,
            seed_toggle: false,
            render_acc_ms: 0,
            out: vec![0; MUSIC_FRAME_LEN],
        };
        sim.out = vec![0; MUSIC_FRAME_LEN];
        sim
    }

    /// Current simulated frame (378 interleaved bytes); empty
    /// before the first advance with a standard effect.
    pub fn frame(&self) -> &[u8] {
        &self.out
    }

    /// Advance by `elapsed_ms` wall-clock milliseconds, consuming any
    /// new Preview presses `(slot, tick)`.
    pub fn advance(
        &mut self,
        block: &[u8],
        rgb_table: &[u8],
        elapsed_ms: u32,
        presses: &[(u8, u64)],
    ) {
        let Some(id) = led_effect_id(block) else {
            self.out = Vec::new();
            return;
        };
        if id != self.effect {
            let params0 = led_params(block, id).unwrap_or(LedParams {
                brightness: 0,
                speed: 0,
                color: 0,
            });
            self.reset(id, params0, rgb_table);
        }
        if id == LED_EFFECT_OFF {
            self.out = vec![0; MUSIC_FRAME_LEN];
            return;
        }
        if id == LED_EFFECT_SELF_DEFINE {
            return;
        }
        let Some(params) = led_params(block, id) else {
            return;
        };
        for &(slot, _tick) in presses {
            self.waves.push(Wave {
                slot,
                frame: self.frame_no,
            });
        }
        if self.waves.len() > 16 {
            let drop = self.waves.len() - 16;
            self.waves.drain(..drop);
        }
        // Effects with no handler behind them stay black.
        if matches!(
            id,
            LED_EFFECT_RAINBOW_WHEEL | LED_EFFECT_RETINUE_SCANNING | LED_EFFECT_ROTATING_STORM
        ) {
            self.out = vec![0; MUSIC_FRAME_LEN];
            return;
        }
        let threshold = threshold_ms(id, params);
        self.acc_ms = self.acc_ms.saturating_add(elapsed_ms);
        let mut steps = self.acc_ms / threshold.max(1);
        if steps > 80 {
            steps = 80;
            self.acc_ms = 0;
        } else {
            self.acc_ms %= threshold.max(1);
        }
        for _ in 0..steps {
            self.step_frame(id, params, rgb_table);
            self.frame_no += 1;
        }
        // Struct renders run on their own cadence, not per
        // effect frame.
        let gate = render_gate_ms(id, threshold);
        if gate != u32::MAX {
            self.render_acc_ms = self.render_acc_ms.saturating_add(elapsed_ms);
            let mut renders = self.render_acc_ms / gate;
            if renders > 8 {
                renders = 8;
                self.render_acc_ms = 0;
            } else {
                self.render_acc_ms %= gate;
            }
            for _ in 0..renders {
                self.render_structs(id);
            }
        }
    }

    fn reset(&mut self, id: u8, params: LedParams, rgb_table: &[u8]) {
        self.effect = id;
        self.acc_ms = 0;
        self.c08ba = 0;
        self.snake_row = 0;
        self.snake_col = 0;
        self.snake_col_dir = true;
        self.snake_row_dir = true;
        self.wheel_state = [EMPTY_BYTE; 16];
        // LFSR state persists across effect changes; only
        // the all-zero reseed in lfsr_step touches it.
        self.structs = [[0; 3]; 96];
        self.markers = [0; 96];
        self.star_mask = [false; 96];
        self.waves.clear();
        self.fb.clear();
        self.seed_counter = 0;
        self.seed_toggle = false;
        if id == LED_EFFECT_SINE_WAVE {
            // Sine init seeds bit 0 into group 6 of all four
            // feedback buffers.
            self.fb.seed_all(6, 1);
        }
        if id == LED_EFFECT_ROTATING_WINDMILL {
            // Windmill marker seeds: per-key angle around the
            // board centre scaled to the 128-step hue cycle;
            // the uniform marker step then rotates the pattern
            // over time.
            let mut minx = f32::MAX;
            let mut miny = f32::MAX;
            let mut maxx = f32::MIN;
            let mut maxy = f32::MIN;
            for k in KEYS {
                minx = minx.min(k.x);
                miny = miny.min(k.y);
                maxx = maxx.max(k.x + k.w);
                maxy = maxy.max(k.y + k.h);
            }
            let cx = (minx + maxx) / 2.0;
            let cy = (miny + maxy) / 2.0;
            for k in KEYS {
                let dx = k.x + k.w / 2.0 - cx;
                let dy = k.y + k.h / 2.0 - cy;
                let deg = dy.atan2(dx).to_degrees().rem_euclid(360.0);
                self.markers[k.slot as usize] =
                    (deg * MARKER_RANGE as f32 / 360.0).round() as u16 as u8 % MARKER_RANGE as u8;
            }
        }
        if id == LED_EFFECT_SHADOW_DISAPPEAR {
            // Shadow init fills every struct: the record
            // triplet for record colours, or a fresh LFSR
            // spectrum triplet per key for colour 7.
            for slot in 0..96 {
                let triplet = if params.color >= 7 {
                    SPECTRUM[self.lfsr_mod(192)]
                } else {
                    record_triplet(rgb_table, LED_EFFECT_SHADOW_DISAPPEAR, params)
                };
                self.structs[slot] = bright(triplet, params);
            }
        }
    }

    fn step_frame(&mut self, id: u8, params: LedParams, rgb_table: &[u8]) {
        // Direct-apply effects redraw the whole frame each step;
        // struct-rendered effects are composited by render_structs.
        if !matches!(
            id,
            LED_EFFECT_FLASH_AWAY
                | LED_EFFECT_RAINDROPS
                | LED_EFFECT_RIPPLES_SHINING
                | LED_EFFECT_STARS_TWINKLE
                | LED_EFFECT_SHADOW_DISAPPEAR
                | LED_EFFECT_RETRO_SNAKE
                | LED_EFFECT_REACTION
                | LED_EFFECT_SINE_WAVE
        ) {
            self.out.fill(0);
        }
        match id {
            LED_EFFECT_OFF => self.out = vec![0; MUSIC_FRAME_LEN],
            LED_EFFECT_FIXED_ON => self.step_fixed(params, rgb_table),
            LED_EFFECT_RESPIRE => self.step_respire(params, rgb_table),
            LED_EFFECT_RAINBOW => self.step_rainbow(params),
            LED_EFFECT_FLASH_AWAY => self.step_feedback(LED_EFFECT_FLASH_AWAY, params, rgb_table),
            LED_EFFECT_RAINDROPS => self.step_raindrops(params, rgb_table),
            LED_EFFECT_RIPPLES_SHINING => {
                self.step_feedback(LED_EFFECT_RIPPLES_SHINING, params, rgb_table)
            }
            LED_EFFECT_STARS_TWINKLE => self.step_stars(params, rgb_table),
            LED_EFFECT_SHADOW_DISAPPEAR => self.step_shadow(),
            LED_EFFECT_RETRO_SNAKE => self.step_snake(params, rgb_table),
            LED_EFFECT_NEON_STREAM => self.step_neon(params, rgb_table),
            LED_EFFECT_REACTION => self.step_reaction(params, rgb_table),
            LED_EFFECT_SINE_WAVE => self.step_sine(params, rgb_table),
            LED_EFFECT_ROTATING_WINDMILL => self.step_windmill(params),
            LED_EFFECT_COLORFUL_WATERFALL => self.step_waterfall(params),
            LED_EFFECT_BLOSSOMING => self.step_blossoming(params, rgb_table),
            _ => {}
        }
    }

    fn fetch(&self, rgb_table: &[u8], id: u8, params: LedParams, spec_idx: u8) -> [u8; 3] {
        if params.color >= 7 {
            return SPECTRUM[(spec_idx % 192) as usize];
        }
        record_triplet(rgb_table, id, params)
    }

    /// Struct-writer colour: spectrum via one LFSR step for
    /// colour index 7, otherwise the record triplet;
    /// brightness-scaled. The LFSR only advances on the
    /// colour-7 path.
    fn struct_colour(&mut self, rgb_table: &[u8], id: u8, params: LedParams) -> [u8; 3] {
        let triplet = if params.color >= 7 {
            SPECTRUM[self.lfsr_mod(192)]
        } else {
            record_triplet(rgb_table, id, params)
        };
        bright(triplet, params)
    }

    fn write_struct(&mut self, slot: usize, color: [u8; 3]) {
        self.structs[slot] = color;
        self.markers[slot] = MARKER_FULL;
    }

    /// Phase counter step: direction from the brightness
    /// byte's high bit, wrapping within `[0, range)`.
    fn b108(&mut self, params: LedParams, range: u8, step: u8) -> u8 {
        let up = params.brightness & DIRECTION_BIT != 0;
        if up {
            self.c08ba = self.c08ba.wrapping_add(step);
            if self.c08ba >= range {
                self.c08ba = 0;
            }
        } else {
            self.c08ba = self.c08ba.wrapping_sub(step);
            if self.c08ba >= range {
                self.c08ba = range - 1;
            }
        }
        self.c08ba
    }

    /// LFSR step: reseeds the first two state bytes if the
    /// state is all zero, then runs 16 shift+xor iterations
    /// (carry out of the last byte's bit 0 feeds the xor
    /// constants); returns `state[2]` masked to 7 bits.
    fn lfsr_step(&mut self) -> u8 {
        let mut p = self.lfsr;
        if p == [0, 0, 0, 0] {
            p = [LFSR_SEED, LFSR_SEED, 0, 0];
        }
        for _ in 0..16 {
            let carry = p[3] & 1;
            let mut next = [
                p[0] >> 1,
                (p[1] >> 1) | (p[0] << 7),
                (p[2] >> 1) | (p[1] << 7),
                (p[3] >> 1) | (p[2] << 7),
            ];
            if carry == 1 {
                for i in 0..4 {
                    next[i] ^= LFSR_XOR[i];
                }
            }
            p = next;
        }
        self.lfsr = p;
        p[2] & LFSR_RETURN_MASK
    }

    /// One LFSR step followed by a divide remainder: the
    /// dividend is `(return << 8) + state[3]`, and the
    /// remainder mod `m` is the index (spectrum index for
    /// `m = 192`, pick for `m = 16`).
    fn lfsr_mod(&mut self, m: u16) -> usize {
        let ret = self.lfsr_step() as u16;
        let dividend = (ret << 8) + self.lfsr[3] as u16;
        (dividend % m) as usize
    }

    fn put(&mut self, slot: usize, color: [u8; 3]) {
        if slot < 126 && gate(slot) {
            self.out[slot * 3..slot * 3 + 3].copy_from_slice(&color);
        }
    }

    /// Fetch-table guard check used by respire/windmill/neon/
    /// arm-fill computes: coords come from the fetch tables at
    /// `[key*21+group]` (fetch1 = group, fetch2 = key).
    fn fetch_guard_suppressed(&self, group: usize, key: usize) -> bool {
        guard_suppressed(FETCH1[key * 21 + group] as usize, key)
    }

    /// Slot-gate-decoded guard check used by rainbow/waterfall:
    /// coords come from the slot-gate table byte for the slot.
    fn gate_guard_suppressed(&self, slot: usize) -> bool {
        let g = SLOT_GATE[slot] as usize;
        guard_suppressed((g >> 3) & GROUP_MASK, g & 7)
    }

    /// Struct+marker render (6038 family): slot colour is
    /// struct * marker / 32, then markers decay (or grow for
    /// the Shadow/Stars renderers). The suppression guard
    /// is consulted with loop coords (group, key)
    /// before applying, with marker updates still running.
    fn render_structs(&mut self, id: u8) {
        self.out.fill(0);
        for slot in 0..96 {
            if gate(slot) && !guard_suppressed(slot / 6, slot % 6) {
                let m = self.markers[slot] as u32;
                let c = self.structs[slot];
                let color = [
                    (c[0] as u32 * m / 32).min(255) as u8,
                    (c[1] as u32 * m / 32).min(255) as u8,
                    (c[2] as u32 * m / 32).min(255) as u8,
                ];
                self.out[slot * 3..slot * 3 + 3].copy_from_slice(&color);
            }
            if id == LED_EFFECT_SHADOW_DISAPPEAR {
                if self.markers[slot] < MARKER_FULL {
                    self.markers[slot] += 1;
                }
            } else if id == LED_EFFECT_STARS_TWINKLE {
                // Stars renderer: masked slots grow their
                // marker to full (then unmask), unmasked
                // slots decay by 1.
                if self.star_mask[slot] {
                    let m = self.markers[slot].saturating_add(1);
                    if m > MARKER_FULL {
                        self.markers[slot] = MARKER_FULL;
                        self.star_mask[slot] = false;
                    } else {
                        self.markers[slot] = m;
                    }
                } else {
                    self.markers[slot] = self.markers[slot].saturating_sub(1);
                }
            } else if id == LED_EFFECT_SINE_WAVE {
                self.markers[slot] = self.markers[slot].saturating_sub(2);
            } else {
                self.markers[slot] = self.markers[slot].saturating_sub(1);
            }
        }
    }

    fn step_fixed(&mut self, params: LedParams, rgb_table: &[u8]) {
        self.c08ba = (self.c08ba + 1).min(9);
        let count = self.c08ba as usize;
        let mut idx: u8 = 0;
        for arm in 0..count {
            let triplet = self.fetch(rgb_table, LED_EFFECT_FIXED_ON, params, idx);
            let color = bright(triplet, params);
            for pos in 0..13 {
                let coord = ARM_COORD[arm * 13 + pos];
                if coord != EMPTY_BYTE {
                    let group = coord as usize >> 3;
                    let key = coord as usize & 7;
                    if !self.fetch_guard_suppressed(group, key) {
                        self.put(group * 6 + key, color);
                    }
                }
            }
            idx = spec_advance(idx, 13, WRAP_ARM, SPECTRUM_INDEX_MAX);
        }
    }

    fn step_respire(&mut self, params: LedParams, rgb_table: &[u8]) {
        let idx = self.b108(params, PHASE_RANGE_FADE, 1);
        let factor = FADE_RAMP[(idx.min(127)) as usize] as u32;
        let mut spec: u8 = 0;
        for group in 0..16 {
            let triplet = self.fetch(rgb_table, LED_EFFECT_RESPIRE, params, spec);
            spec = spec_advance(spec, 6, WRAP_RESPPIRE, SPECTRUM_INDEX_MAX);
            let faded = scale255(triplet, factor);
            let color = bright(faded, params);
            for key in 0..6 {
                if !self.fetch_guard_suppressed(group, key) {
                    self.put(group * 6 + key, color);
                }
            }
        }
    }

    fn step_rainbow(&mut self, params: LedParams) {
        let idx = self.b108(params, PHASE_RANGE_SPECTRUM, 1);
        let color = bright(SPECTRUM[(idx % 192) as usize], params);
        for slot in 0..96 {
            if !self.gate_guard_suppressed(slot) {
                self.put(slot, color);
            }
        }
    }

    // Feedback wave shared by Flash, Ripples and Sine.
    fn step_feedback(&mut self, id: u8, params: LedParams, rgb_table: &[u8]) {
        // Press seeding differs per mode (Sine seeds nothing):
        // queued press slots decode through the slot-gate table
        // to (group, key); Flash ORs the bit into z/y,
        // Ripples into all four buffers.
        for wave in self.waves.drain(..) {
            let slot = wave.slot as usize;
            if slot >= 96 {
                continue;
            }
            let coord = SLOT_GATE[slot];
            if coord == EMPTY_BYTE {
                continue;
            }
            let group = (coord as usize >> 3) & GROUP_MASK;
            let bit = 1u8 << (coord & 7);
            if group >= 16 || coord & 7 >= 6 {
                continue;
            }
            match id {
                LED_EFFECT_FLASH_AWAY => {
                    self.fb.z[group] |= bit;
                    self.fb.y[group] |= bit;
                }
                LED_EFFECT_RIPPLES_SHINING => self.fb.seed_all(group, bit),
                _ => {}
            }
        }
        // Mask loop: write structs for set bits. The struct
        // group comes from FETCH1; entries at or above the
        // fetch limit are skipped
        // by the group-colour helper.
        for group in 0..16 {
            let mask = self.fb.z[group] | self.fb.y[group] | self.fb.x[group] | self.fb.w[group];
            for key in 0..6usize {
                let fg = FETCH1[key * 21 + group] as usize;
                if mask >> key & 1 == 1 && fg < FETCH_GROUP_LIMIT as usize {
                    let color = self.struct_colour(rgb_table, id, params);
                    self.write_struct(fg * 6 + key, color);
                }
            }
        }
        // Shifts, in place in ascending group order exactly as
        // the listing: w >>= 1, x <<= 1, y copies toward group
        // 0, z copies toward higher groups.
        for g in 0..16 {
            self.fb.w[g] >>= 1;
            self.fb.x[g] = self.fb.x[g].wrapping_shl(1);
            if g >= 1 {
                self.fb.y[g - 1] = self.fb.y[g];
            }
            if g < 15 {
                self.fb.z[15 - g] = self.fb.z[14 - g];
            }
        }
        self.fb.y[15] = 0;
        self.fb.z[0] = 0;
        // OR feedback: y |= x|w, then z |= x|w, per group
        // (x/w are shift-only, read post-shift by both stores).
        for g in 0..16 {
            self.fb.y[g] |= self.fb.x[g] | self.fb.w[g];
            self.fb.z[g] |= self.fb.x[g] | self.fb.w[g];
        }
        if id == LED_EFFECT_SINE_WAVE {
            self.seed_counter += 1;
            if self.seed_counter > 5 {
                self.seed_counter = 0;
                self.seed_toggle = !self.seed_toggle;
                let bit = if self.seed_toggle { 1 << 5 } else { 1 };
                self.fb.seed_all(6, bit);
            }
        }
    }

    fn step_raindrops(&mut self, params: LedParams, rgb_table: &[u8]) {
        let pick = self.lfsr_mod(16);
        if self.wheel_state[pick] == EMPTY_BYTE {
            self.wheel_state[pick] = 0;
        }
        for group in 0..16 {
            let st = self.wheel_state[group];
            if st < 6 {
                let color = self.struct_colour(rgb_table, LED_EFFECT_RAINDROPS, params);
                let fg = FETCH1[st as usize * 21 + group] as usize;
                if fg < FETCH_GROUP_LIMIT as usize {
                    self.write_struct(fg * 6 + st as usize, color);
                }
                self.wheel_state[group] = st + 1;
            } else {
                self.wheel_state[group] = EMPTY_BYTE;
            }
        }
    }

    fn step_stars(&mut self, params: LedParams, rgb_table: &[u8]) {
        // Five picks per call (counter increments once per
        // call): each steps the LFSR, forms the dividend
        // (return<<8) + counter + state[3] and takes it modulo
        // 132 as an index into the fetch tables; picks with
        // fetch1 group >= 16 are skipped (no colour step).
        // Surviving picks always step the LFSR again for the
        // colour index (remainder mod 192), then seed only a
        // slot whose marker is 0 and mask bit is clear: struct
        // colour written, marker left at 0, mask bit set (the
        // renderer grows it). Indices >= 126 are skipped.
        self.star_counter = self.star_counter.wrapping_add(1);
        for _ in 0..5 {
            let ret = self.lfsr_step() as u16;
            let dividend = (ret << 8) + self.star_counter as u16 + self.lfsr[3] as u16;
            let idx = (dividend % 132) as usize;
            if idx >= 126 {
                continue;
            }
            let group = FETCH1[idx] as usize;
            if group >= 16 {
                continue;
            }
            let key = idx / 21;
            let colour_idx = self.lfsr_mod(192);
            let slot = group * 6 + key;
            if self.markers[slot] == 0 && !self.star_mask[slot] {
                let triplet = if params.color >= 7 {
                    SPECTRUM[colour_idx]
                } else {
                    record_triplet(rgb_table, LED_EFFECT_STARS_TWINKLE, params)
                };
                self.structs[slot] = bright(triplet, params);
                self.markers[slot] = 0;
                self.star_mask[slot] = true;
            }
        }
    }

    fn step_shadow(&mut self) {
        // A queued press clears that slot's struct and
        // marker. The frame step itself is only the
        // marker-growth render in render_structs.
        for wave in self.waves.drain(..) {
            let slot = wave.slot as usize;
            if slot >= 96 {
                continue;
            }
            let coord = SLOT_GATE[slot];
            if coord == EMPTY_BYTE {
                continue;
            }
            let group = (coord as usize >> 3) & GROUP_MASK;
            let key = coord as usize & 7;
            if group >= 16 || key >= 6 {
                continue;
            }
            let fg = FETCH1[key * 21 + group] as usize;
            if fg < FETCH_GROUP_LIMIT as usize {
                self.structs[fg * 6 + key] = [0; 3];
                self.markers[fg * 6 + key] = 0;
            }
        }
    }

    // Snake walk: write the struct at the current head, then
    // advance. snake_row is the key row (0..5), snake_col the
    // group column (0..15); the direction flags select
    // increasing (true) or decreasing walks.
    fn step_snake(&mut self, params: LedParams, rgb_table: &[u8]) {
        let row = self.snake_row as usize;
        let col = self.snake_col as usize;
        let fg = FETCH1[row * 21 + col] as usize;
        if fg < FETCH_GROUP_LIMIT as usize {
            let color = self.struct_colour(rgb_table, LED_EFFECT_RETRO_SNAKE, params);
            self.write_struct(fg * 6 + row, color);
        }
        let mut col = self.snake_col;
        let mut row = self.snake_row;
        let mut col_dir = self.snake_col_dir;
        let mut row_dir = self.snake_row_dir;
        if col_dir {
            col = col.wrapping_add(1);
            if col >= 0x10 {
                col_dir = false;
                col = 15;
                row = if row_dir {
                    row.wrapping_add(1)
                } else {
                    row.wrapping_sub(1)
                };
            }
        } else {
            col = col.wrapping_sub(1);
            if col >= 0x10 {
                col_dir = true;
                col = 0;
                row = if row_dir {
                    row.wrapping_add(1)
                } else {
                    row.wrapping_sub(1)
                };
            }
        }
        if row == EMPTY_BYTE {
            row_dir = !row_dir;
            row = 1;
        } else if row >= 6 {
            row_dir = !row_dir;
            row = 4;
        }
        self.snake_col = col;
        self.snake_col_dir = col_dir;
        self.snake_row = row;
        self.snake_row_dir = row_dir;
    }

    fn step_neon(&mut self, params: LedParams, rgb_table: &[u8]) {
        // Neon has separate paths by colour index:
        // colour 7 takes spectrum triplets with a +7 index
        // advance and no ramp scaling; record colours take the
        // record triplet ramp-scaled by the phase index with a
        // +10 advance over the smaller phase range.
        if params.color >= 7 {
            let mut idx = self.b108(params, PHASE_RANGE_SPECTRUM, 2);
            for group in 0..16 {
                let color = bright(SPECTRUM[(idx % 192) as usize], params);
                for key in 0..6 {
                    let fg = FETCH1[key * 21 + group] as usize;
                    if fg < 16 && !guard_suppressed(fg, key) {
                        self.put(fg * 6 + key, color);
                    }
                }
                idx = spec_advance(idx, 7, WRAP_NEON_GRADIENT, SPECTRUM_INDEX_MAX);
            }
        } else {
            let mut idx = self.b108(params, PHASE_RANGE_NEON_RECORD, 2);
            for group in 0..16 {
                let triplet = record_triplet(rgb_table, LED_EFFECT_NEON_STREAM, params);
                let scaled = ramp_scale(triplet, idx);
                let color = bright(scaled, params);
                for key in 0..6 {
                    let fg = FETCH1[key * 21 + group] as usize;
                    if fg < 16 && !guard_suppressed(fg, key) {
                        self.put(fg * 6 + key, color);
                    }
                }
                idx = spec_advance(idx, 10, WRAP_NEON, NEON_INDEX_LIMIT);
            }
        }
    }

    fn step_reaction(&mut self, params: LedParams, rgb_table: &[u8]) {
        let due: Vec<Wave> = self
            .waves
            .drain(..)
            .filter(|w| w.frame == self.frame_no)
            .collect();
        for wave in due {
            let slot = wave.slot as usize;
            if slot >= 96 {
                continue;
            }
            // Press path decodes the slot through the slot-gate
            // table, then writes the fetch-group struct.
            let coord = SLOT_GATE[slot];
            if coord == EMPTY_BYTE {
                continue;
            }
            let group = (coord as usize >> 3) & GROUP_MASK;
            let key = coord as usize & 7;
            if group >= 16 || key >= 6 {
                continue;
            }
            let fg = FETCH1[key * 21 + group] as usize;
            if fg < FETCH_GROUP_LIMIT as usize {
                let color = self.struct_colour(rgb_table, LED_EFFECT_REACTION, params);
                self.write_struct(fg * 6 + key, color);
            }
        }
    }

    fn step_sine(&mut self, params: LedParams, rgb_table: &[u8]) {
        self.step_feedback(LED_EFFECT_SINE_WAVE, params, rgb_table);
    }

    // Windmill: each marker steps by 1 within its range
    // (direction from the brightness byte bit 7) and indexes
    // the windmill hue table directly. Markers are seeded on
    // reset (see reset()).
    fn step_windmill(&mut self, params: LedParams) {
        let up = params.brightness & DIRECTION_BIT != 0;
        for group in 0..16 {
            for key in 0..6 {
                let slot = group * 6 + key;
                let m = self.markers[slot];
                let next = if up {
                    let n = m.wrapping_add(1);
                    if (n as u16) < MARKER_RANGE { n } else { 0 }
                } else {
                    let n = m.wrapping_sub(1);
                    if (n as u16) < MARKER_RANGE {
                        n
                    } else {
                        (MARKER_RANGE - 1) as u8
                    }
                };
                self.markers[slot] = next;
                // Applies only when fetch1 < 16 and the guard
                // (fetch coords) allows.
                let fg = FETCH1[key * 21 + group] as usize;
                if fg < 16 && !guard_suppressed(fg, key) {
                    self.put(slot, bright(WINDMILL_HUE[next as usize], params));
                }
            }
        }
    }

    fn step_waterfall(&mut self, params: LedParams) {
        let base = self.b108(params, PHASE_RANGE_SPECTRUM, 1);
        let mut idx = base;
        for row in 0..6 {
            let color = bright(SPECTRUM[(idx % 192) as usize], params);
            for group in 0..16 {
                let slot = group * 6 + row;
                if !self.gate_guard_suppressed(slot) {
                    self.put(slot, color);
                }
            }
            idx = spec_advance(idx, 25, WRAP_WATERFALL, SPECTRUM_INDEX_MAX);
        }
    }

    fn step_blossoming(&mut self, params: LedParams, rgb_table: &[u8]) {
        let mut idx = self.b108(params, PHASE_RANGE_SPECTRUM, 2);
        for arm in 0..9 {
            // Arm-fill: spectrum triplets are used
            // directly; only record colours are ramp-scaled.
            let triplet = self.fetch(rgb_table, LED_EFFECT_BLOSSOMING, params, idx);
            let triplet = if params.color >= 7 {
                triplet
            } else {
                ramp_scale(triplet, idx)
            };
            let color = bright(triplet, params);
            for pos in 0..13 {
                let coord = ARM_COORD[arm * 13 + pos];
                if coord != EMPTY_BYTE {
                    let group = coord as usize >> 3;
                    let key = coord as usize & 7;
                    if !self.fetch_guard_suppressed(group, key) {
                        self.put(group * 6 + key, color);
                    }
                }
            }
            idx = spec_advance(idx, 13, WRAP_ARM, SPECTRUM_INDEX_MAX);
        }
    }
}

/// Effect tick in ms. Frame thresholds are expressed in
/// ticks.
const TICK_MS: u32 = 1;

/// Dispatch cadence in ms (estimated, not a firmware
/// constant): effective periods quantize up to multiples.
const DISPATCH_MS: u32 = 30;

fn quantize_period(ms: u32) -> u32 {
    if ms == 0 {
        return 0;
    }
    ms.div_ceil(DISPATCH_MS) * DISPATCH_MS
}

/// Spectrum index advance: add `step`; if the result exceeds
/// `limit`, add `wrap` (wrapping) instead of the plain step.
fn spec_advance(idx: u8, step: u8, wrap: u8, limit: u8) -> u8 {
    if idx.wrapping_add(step) > limit {
        idx.wrapping_add(wrap)
    } else {
        idx.wrapping_add(step)
    }
}

fn threshold_ms(id: u8, params: LedParams) -> u32 {
    if id == LED_EFFECT_FIXED_ON {
        return quantize_period(40 * TICK_MS);
    }
    let row = FRAME_THRESHOLDS[(id as usize).min(17)];
    quantize_period(row[(params.speed.min(4)) as usize] as u32 * TICK_MS)
}

/// Periodic struct-render cadence in ms (Raindrops 11,
/// Flash/Ripples/Stars/Snake 16, Sine 3; Shadow/Reaction
/// render per effect frame). u32::MAX for direct-apply
/// effects.
fn render_gate_ms(id: u8, frame_threshold: u32) -> u32 {
    match id {
        LED_EFFECT_RAINDROPS => quantize_period(11 * TICK_MS),
        LED_EFFECT_FLASH_AWAY
        | LED_EFFECT_RIPPLES_SHINING
        | LED_EFFECT_STARS_TWINKLE
        | LED_EFFECT_RETRO_SNAKE => quantize_period(16 * TICK_MS),
        LED_EFFECT_SINE_WAVE => quantize_period(3 * TICK_MS),
        LED_EFFECT_SHADOW_DISAPPEAR | LED_EFFECT_REACTION => frame_threshold.max(1),
        _ => u32::MAX,
    }
}

fn gate(slot: usize) -> bool {
    slot < 96 && slot != KNOB_SLOT as usize && SLOT_GATE[slot] != EMPTY_BYTE
}

/// Coordinate suppression guard in its default state (no
/// command/entry-execution flags set, as in standalone
/// effect rendering): suppresses `(key, group)` in
/// `{(5,11), (5,12), (4,11), (5,3), (5,4), (5,6), (5,7)}`.
/// Conditional branches (OS-switch and indicator-row
/// suppression) are transient command-entry states that
/// cannot occur during effect rendering.
fn guard_suppressed(group: usize, key: usize) -> bool {
    matches!(
        (key, group),
        (5, 11) | (5, 12) | (4, 11) | (5, 3) | (5, 4) | (5, 6) | (5, 7)
    )
}

/// RGB-table record triplet for wire id and colour index 0..=6.
/// Records are 21 bytes (seven triplets); record index is the
/// wire id (record 0 is the zero header).
fn record_triplet(rgb_table: &[u8], effect_id: u8, params: LedParams) -> [u8; 3] {
    let rec = effect_id as usize * 21 + params.color as usize * 3;
    match rgb_table.get(rec..rec + 3) {
        Some(t) => [t[0], t[1], t[2]],
        None => [0, 0, 0],
    }
}

/// Brightness scaling: table values 0/20/40/60/80.
fn bright(color: [u8; 3], params: LedParams) -> [u8; 3] {
    const TABLE: [u32; 5] = [0, 20, 40, 60, 80];
    let f = TABLE[(params.brightness.min(4)) as usize];
    scale255(color, f * 255 / 80)
}

fn scale255(color: [u8; 3], factor: u32) -> [u8; 3] {
    let mut out = [0u8; 3];
    for i in 0..3 {
        out[i] = (color[i] as u32 * factor.min(255) / 255).min(255) as u8;
    }
    out
}

/// Ramp scaling: factor byte by index (ramp table, then
/// spectrum bytes past entry 96).
fn ramp_scale(color: [u8; 3], idx: u8) -> [u8; 3] {
    let i = idx as usize;
    let f = if i < 96 {
        RAMP[i]
    } else {
        let s = i - 96;
        SPECTRUM[s / 3][s % 3]
    };
    scale255(color, f as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::k::k681::protocol::{LED_EFFECT_ID_OFFSET, LED_EFFECT_PARAM_OFFSET};

    fn block(id: u8, brightness: u8, speed: u8, color: u8) -> Vec<u8> {
        let mut b = vec![0u8; 128];
        b[LED_EFFECT_ID_OFFSET] = id;
        if (LED_EFFECT_FIXED_ON..=LED_EFFECT_ROTATING_STORM).contains(&id) {
            let off = LED_EFFECT_PARAM_OFFSET + 2 * (id as usize - 1);
            b[off] = brightness;
            b[off + 1] = (speed << 4) | color;
        }
        b
    }

    fn run(sim: &mut Sim, blk: &[u8], polls: u32) -> Vec<u8> {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        sim.advance(blk, &rgb, polls * 62, &[]);
        sim.frame().to_vec()
    }

    #[test]
    fn masked_effects_are_black() {
        for id in [0x06u8, 0x0e, 0x12] {
            let mut sim = Sim::new();
            let out = run(&mut sim, &block(id, 4, 4, 0), 10);
            assert_eq!(out.len(), MUSIC_FRAME_LEN);
            assert!(out.iter().all(|&v| v == 0), "effect {id:#x}");
        }
    }

    #[test]
    fn fixed_fills_after_ramp() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        // Fixed fetches record 1 in FACTORY_RGB (red triplet 0).
        let out = run(&mut sim, &block(LED_EFFECT_FIXED_ON, 4, 4, 0), 40);
        assert!(out.iter().take(300).any(|&v| v != 0));
        let _ = rgb;
    }

    #[test]
    fn respire_fades() {
        let mut sim = Sim::new();
        let a = run(&mut sim, &block(LED_EFFECT_RESPIRE, 4, 4, 0), 2);
        let b = run(&mut sim, &block(LED_EFFECT_RESPIRE, 4, 4, 0), 40);
        assert_ne!(a, b);
    }

    #[test]
    fn reaction_press_lights_and_decays() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        // Speed 0 (32 ms threshold) so one poll is ~2 frames.
        sim.advance(&block(LED_EFFECT_REACTION, 4, 0, 0), &rgb, 62, &[(10, 0)]);
        assert!(sim.frame()[30..33].iter().any(|&v| v != 0));
        for _ in 0..40 {
            sim.advance(&block(LED_EFFECT_REACTION, 4, 0, 0), &rgb, 62, &[]);
        }
        assert!(sim.frame().iter().all(|&v| v == 0));
    }

    #[test]
    fn flash_wave_propagates_from_press() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        // Press slot 48 (group 8, key 0) and step several frames.
        sim.advance(&block(LED_EFFECT_FLASH_AWAY, 4, 4, 0), &rgb, 62, &[(0, 0)]);
        let mut lit_early = Vec::new();
        for _ in 0..30 {
            sim.advance(&block(LED_EFFECT_FLASH_AWAY, 4, 4, 0), &rgb, 62, &[]);
            if sim.frame()[0..3].iter().any(|&v| v != 0) {
                lit_early.push(sim.frame_no);
            }
        }
        assert!(!lit_early.is_empty(), "pressed slot never lit");
    }

    #[test]
    fn snake_traverses_rows_ltr_then_rtl() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        let blk = block(LED_EFFECT_RETRO_SNAKE, 4, 0, 7);
        // Speed 0: threshold 40 ms quantizes to a 60 ms
        // effective period; one frame step per 60 ms advance.
        let step = |sim: &mut Sim| sim.advance(&blk, &rgb, 60, &[]);
        step(&mut sim);
        assert_eq!((sim.snake_row, sim.snake_col), (0, 1));
        assert!(sim.structs[0].iter().any(|&v| v != 0), "slot 0 (top-left)");
        for _ in 0..15 {
            step(&mut sim);
        }
        // Row 0 done left-to-right; head wraps to row 1 col 15,
        // now walking decreasing columns.
        assert_eq!((sim.snake_row, sim.snake_col), (1, 15));
        assert!(!sim.snake_col_dir);
        step(&mut sim);
        assert!(
            sim.structs[15 * 6 + 1].iter().any(|&v| v != 0),
            "row 1 right end"
        );
        for _ in 0..15 {
            step(&mut sim);
        }
        assert_eq!((sim.snake_row, sim.snake_col), (2, 0));
        assert!(sim.snake_col_dir);
        // Finish rows 2..5 (64 more steps): row bounces 5 -> 4.
        for _ in 0..64 {
            step(&mut sim);
        }
        assert_eq!((sim.snake_row, sim.snake_col), (4, 0));
        assert!(sim.snake_col_dir);
        assert!(!sim.snake_row_dir);
    }

    #[test]
    fn ripple_spreads_to_all_neighbours() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        // Ripples at speed 0: threshold 88 ms quantizes to a
        // 90 ms effective period. Press slot 50 (group 8, key 2).
        sim.advance(
            &block(LED_EFFECT_RIPPLES_SHINING, 4, 0, 0),
            &rgb,
            90,
            &[(50, 0)],
        );
        let bit2 = 1u8 << 2;
        assert_ne!(sim.fb.y[7] & bit2, 0, "y toward group 0");
        assert_ne!(sim.fb.z[9] & bit2, 0, "z toward higher groups");
        assert_ne!(sim.fb.w[8] & (1 << 1), 0, "w toward key 0");
        assert_ne!(sim.fb.x[8] & (1 << 3), 0, "x toward key 5");
    }

    #[test]
    fn flash_seeds_only_group_buffers() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        sim.advance(&block(LED_EFFECT_FLASH_AWAY, 4, 0, 0), &rgb, 90, &[(50, 0)]);
        let bit2 = 1u8 << 2;
        assert_ne!(sim.fb.y[7] & bit2, 0, "y toward group 0");
        assert_ne!(sim.fb.z[9] & bit2, 0, "z toward higher groups");
        assert_eq!(sim.fb.w[8], 0, "w not seeded by Flash");
        assert_eq!(sim.fb.x[8], 0, "x not seeded by Flash");
    }

    #[test]
    fn ripple_reaches_top_right() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        // Ripples speed 4 (8 ms frames), press slot 50
        // (group 8, key 2) at t=0, then 16 ms advances.
        sim.advance(
            &block(LED_EFFECT_RIPPLES_SHINING, 4, 4, 0),
            &rgb,
            16,
            &[(50, 0)],
        );
        let mut saw_top_right = false;
        for _ in 0..40 {
            sim.advance(&block(LED_EFFECT_RIPPLES_SHINING, 4, 4, 0), &rgb, 16, &[]);
            // Slot 91 = group 15, key 1 (top right area).
            if sim.frame()[91 * 3..91 * 3 + 3].iter().any(|&v| v != 0) {
                saw_top_right = true;
            }
        }
        assert!(saw_top_right, "group 15 key 1 never lit");
    }

    #[test]
    fn flash_stays_in_seed_row() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        sim.advance(&block(LED_EFFECT_FLASH_AWAY, 4, 4, 0), &rgb, 16, &[(50, 0)]);
        let mut leaked_down = false;
        for _ in 0..40 {
            sim.advance(&block(LED_EFFECT_FLASH_AWAY, 4, 4, 0), &rgb, 16, &[]);
            // Key 3 is one row below the seed key 2.
            for g in 0..16 {
                let s = g * 6 + 3;
                if sim.frame()[s * 3..s * 3 + 3].iter().any(|&v| v != 0) {
                    leaked_down = true;
                }
            }
        }
        assert!(!leaked_down, "Flash lit a key below the seed row");
    }

    #[test]
    fn neon_gradient_advances_by_seven() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        // Neon speed 0, colour 7: first frame phase wraps to
        // 191 (spectrum [255,0,0]); group 1 advances +7 with
        // the +0x47 wrap to index 6 ([255,18,0]).
        sim.advance(&block(LED_EFFECT_NEON_STREAM, 4, 0, 7), &rgb, 30, &[]);
        assert_eq!(&sim.frame()[0..3], &[255, 0, 0]);
        // Group 1 key 1 (slot 7; slot 6 is an empty matrix slot).
        assert_eq!(&sim.frame()[21..24], &[255, 18, 0]);
    }

    #[test]
    fn stars_seed_masked_slots() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        sim.advance(&block(LED_EFFECT_STARS_TWINKLE, 4, 0, 0), &rgb, 120, &[]);
        assert!(sim.star_mask.iter().any(|&m| m), "no star seeded");
        for _ in 0..20 {
            sim.advance(&block(LED_EFFECT_STARS_TWINKLE, 4, 0, 0), &rgb, 120, &[]);
        }
        assert!(sim.markers.iter().any(|&m| m > 0), "no star grew");
    }

    #[test]
    fn windmill_uses_hue_table_at_marker() {
        let mut sim = Sim::new();
        // Windmill speed 4: markers seed from per-key angle
        // (varied across slots), then step by 1 (decrementing);
        // the frame colour is the hue table entry at the marker.
        sim.advance(&block(LED_EFFECT_ROTATING_WINDMILL, 4, 4, 0), &[], 30, &[]);
        assert_ne!(sim.markers[0], sim.markers[91]);
        assert_eq!(&sim.frame()[0..3], &WINDMILL_HUE[sim.markers[0] as usize]);
    }

    #[test]
    fn shadow_press_clears_slot() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        // Shadow speed 0: threshold 115 ms, one frame per advance.
        sim.advance(&block(LED_EFFECT_SHADOW_DISAPPEAR, 4, 0, 0), &rgb, 115, &[]);
        assert!(sim.structs[50].iter().any(|&v| v != 0), "preset lit");
        sim.advance(
            &block(LED_EFFECT_SHADOW_DISAPPEAR, 4, 0, 0),
            &rgb,
            115,
            &[(50, 0)],
        );
        assert_eq!(sim.structs[50], [0; 3]);
        assert!(sim.frame()[150..153].iter().all(|&v| v == 0), "slot 50 lit");
    }

    #[test]
    fn off_is_black() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        let lit = run(&mut sim, &block(LED_EFFECT_FIXED_ON, 4, 4, 0), 40);
        assert!(lit.iter().any(|&v| v != 0));
        let blk = block(0x00, 0, 0, 0);
        sim.advance(&blk, &rgb, 62, &[]);
        assert!(sim.frame().iter().all(|&v| v == 0));
    }

    #[test]
    fn guard_default_suppressions() {
        // (group, key) pairs suppressed in the guard's default state.
        for (g, k) in [(11, 5), (12, 5), (11, 4), (3, 5), (4, 5), (6, 5), (7, 5)] {
            assert!(guard_suppressed(g, k), "({g},{k})");
        }
        for (g, k) in [(0, 0), (15, 0), (2, 2), (1, 3), (11, 3), (12, 4)] {
            assert!(!guard_suppressed(g, k), "({g},{k})");
        }
    }

    #[test]
    fn snake_slot70_guard_suppressed_in_render() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        let blk = block(LED_EFFECT_RETRO_SNAKE, 4, 0, 7);
        // Row 4 col 12 is step 77 (4 full rows + 13); its
        // fetch group is 11, landing on plane slot 70.
        for i in 1..=77 {
            sim.advance(&blk, &rgb, 60, &[]);
            if i == 77 {
                // Struct was written for plane slot 70...
                assert!(sim.structs[70].iter().any(|&v| v != 0));
                // ...but the guard suppresses it in the render.
                assert!(sim.frame()[210..213].iter().all(|&v| v == 0));
                // Neighbour plane slot 64 (fetch group 10) is lit.
                assert!(sim.frame()[64 * 3..64 * 3 + 3].iter().any(|&v| v != 0));
            }
        }
    }

    #[test]
    fn rainbow_slot70_lit_via_direct_guard_decode() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        // Rainbow speed 4: one step per 6 ms. Direct-apply guard
        // uses slot-gate-decoded coords (12,4) for slot 70, which
        // is not suppressed, so the plane byte is lit (the slot
        // has no drawn key in the preview).
        sim.advance(&block(0x03, 4, 4, 0), &rgb, 30, &[]);
        assert!(sim.frame()[210..213].iter().any(|&v| v != 0));
    }

    #[test]
    fn lfsr_first_step_from_boot_state() {
        // Hand-traced from the 0xB505 listing: boot state is
        // all zero, entry reseeds R4/R5 to 0xA5, then 16
        // shift iterations (carry never fires in the first
        // call) end at [0x00, 0x00, 0xA5, 0xA5], returning
        // R6 & 0x7F = 0x25.
        let mut sim = Sim::new();
        assert_eq!(sim.lfsr, [0, 0, 0, 0]);
        let ret = sim.lfsr_step();
        assert_eq!(ret, 0x25);
        assert_eq!(sim.lfsr, [0x00, 0x00, 0xa5, 0xa5]);
    }

    #[test]
    fn windmill_slash_key_lit() {
        // "/" is slot 64 (group 10, key 4): fetch1[94] = 9, so
        // the fetch-coord guard allows it (unlike the slot-gate
        // decode (11,4), which the guard suppresses).
        let mut sim = Sim::new();
        sim.advance(&block(LED_EFFECT_ROTATING_WINDMILL, 4, 4, 0), &[], 30, &[]);
        assert!(sim.frame()[64 * 3..64 * 3 + 3].iter().any(|&v| v != 0));
    }

    #[test]
    fn blossoming_spectrum_not_ramp_scaled() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        // Blossoming speed 0, colour 7: first frame phase wraps
        // to 191 (spectrum [255,0,0]) with no ramp scaling;
        // arm 0 coord 58 decodes to slot 44 (group 7, key 2).
        sim.advance(&block(LED_EFFECT_BLOSSOMING, 4, 0, 7), &rgb, 60, &[]);
        assert_eq!(&sim.frame()[44 * 3..44 * 3 + 3], &[255, 0, 0]);
    }

    #[test]
    fn snake_cycle_timing_quantized() {
        // Full snake cycle is 160 steps. With 30 ms dispatch
        // quantization: speed 4 (threshold 8) -> 30 ms/step ->
        // 4.8 s; speed 0 (threshold 40) -> 60 ms/step -> 9.6 s.
        // (Matches hardware stopwatch timings 4.78 s / 9.4 s.)
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        let blk4 = block(LED_EFFECT_RETRO_SNAKE, 4, 4, 0);
        for _ in 0..300 {
            sim.advance(&blk4, &rgb, 16, &[]);
        }
        assert_eq!(sim.frame_no, 160, "speed 4 cycle steps in 4.8 s");
        let mut sim0 = Sim::new();
        let blk0 = block(LED_EFFECT_RETRO_SNAKE, 4, 0, 0);
        for _ in 0..600 {
            sim0.advance(&blk0, &rgb, 16, &[]);
        }
        assert_eq!(sim0.frame_no, 160, "speed 0 cycle steps in 9.6 s");
    }

    #[test]
    fn snake_fetch_group_plane() {
        let rgb = crate::k::k681::transport::FACTORY_RGB;
        let mut sim = Sim::new();
        let blk = block(LED_EFFECT_RETRO_SNAKE, 4, 0, 7);
        // 66 steps at speed 0 (60 ms effective): head reaches
        // row 4, col 1. Fetch1[4*21+1] = 12, so the struct
        // lands on plane slot 76, not loop slot 10.
        for _ in 0..66 {
            sim.advance(&blk, &rgb, 60, &[]);
        }
        assert!(sim.frame()[76 * 3..76 * 3 + 3].iter().any(|&v| v != 0));
        assert!(sim.frame()[10 * 3..10 * 3 + 3].iter().all(|&v| v == 0));
    }

    #[test]
    fn colour_index_7_is_gradient() {
        let mut sim = Sim::new();
        let out = run(&mut sim, &block(LED_EFFECT_STARS_TWINKLE, 4, 4, 7), 30);
        assert_ne!(&out[0..3], &out[60..63]);
    }
}
