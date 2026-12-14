//! Reflex Tap: a fast pattern-tap game played on a keyboard grid.
//!
//! Targets light up on random keys for a short window; tap them before
//! they fade. A decoy colour also appears - leave it alone. Missed
//! targets are strikes; five strikes ends the run. The playfield size
//! (how many keys targets can appear on) is a difficulty setting:
//! bigger fields are harder to scan. Device-agnostic: the caller
//! supplies the candidate key slots and the frame size.

pub(crate) const TARGET_COLOR: [u8; 3] = [0, 255, 0];
pub(crate) const DECOY_COLOR: [u8; 3] = [255, 0, 0];
pub(crate) const BONUS_COLOR: [u8; 3] = [255, 200, 0];
const HIT_COLOR: [u8; 3] = [255, 255, 255];

const WINDOW_START_MS: u64 = 1000;
const WINDOW_MIN_MS: u64 = 350;
const WINDOW_RAMP_MS: u64 = 25;
const BONUS_WINDOW_MS: u64 = 450;
const MAX_STRIKES: u32 = 5;
const MAX_TARGETS: usize = 4;
const SPAWN_GAP_MS: u64 = 200;
const DECOY_PERIOD_MS: u64 = 2500;
const DECOY_CHANCE_PCT: u64 = 35;
const BONUS_CHANCE_PCT: u64 = 3;
const HIT_FLASH_MS: u64 = 120;

pub const MIN_FIELD_SLOTS: usize = 12;

/// Result of a click, for callers that play feedback sounds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClickOutcome {
    Hit,
    Bonus,
    Decoy,
    Miss,
    Inactive,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Target,
    Decoy,
    Bonus,
}

#[derive(Clone, Copy)]
struct Target {
    slot: u8,
    kind: Kind,
    window_ms: u64,
    expires_ms: u64,
}

pub struct ReflexGame {
    active: bool,
    over: bool,
    score: u32,
    strikes: u32,
    combo: u32,
    best_combo: u32,
    elapsed_ms: u64,
    targets: Vec<Target>,
    flashes: Vec<(u8, u64, [u8; 3])>,
    field: Vec<u8>,
    score_multiplier: f32,
    frame_len: usize,
    next_spawn_ms: u64,
    next_decoy_ms: u64,
    rng: u64,
}

impl ReflexGame {
    pub fn new() -> Self {
        Self {
            active: false,
            over: false,
            score: 0,
            strikes: 0,
            combo: 0,
            best_combo: 0,
            elapsed_ms: 0,
            targets: Vec::new(),
            flashes: Vec::new(),
            field: Vec::new(),
            score_multiplier: 1.0,
            frame_len: 0,
            next_spawn_ms: 0,
            next_decoy_ms: 0,
            rng: 1,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn is_over(&self) -> bool {
        self.over
    }

    pub fn score(&self) -> u32 {
        self.score
    }

    pub fn strikes(&self) -> u32 {
        self.strikes
    }

    pub fn combo(&self) -> u32 {
        self.combo
    }

    pub fn best_combo(&self) -> u32 {
        self.best_combo
    }

    pub fn elapsed_ms(&self) -> u64 {
        self.elapsed_ms
    }

    pub fn score_multiplier(&self) -> f32 {
        self.score_multiplier
    }

    fn next_rand(&mut self) -> u64 {
        // Knuth MMIX LCG constants.
        const RNG_MULT: u64 = 6364136223846793005;
        const RNG_INC: u64 = 1442695040888963407;
        self.rng = self.rng.wrapping_mul(RNG_MULT).wrapping_add(RNG_INC);
        self.rng >> 33
    }

    fn pick_index(&mut self, n: usize) -> usize {
        (self.next_rand() % n as u64) as usize
    }

    fn roll_pct(&mut self, pct: u64) -> bool {
        self.next_rand() % 100 < pct
    }

    pub fn start(&mut self, seed: u64, slots: &[u8], frame_len: usize) {
        self.rng = seed.max(1);
        self.active = true;
        self.over = false;
        self.score = 0;
        self.strikes = 0;
        self.combo = 0;
        self.best_combo = 0;
        self.elapsed_ms = 0;
        self.frame_len = frame_len;
        self.targets.clear();
        self.flashes.clear();
        self.next_spawn_ms = 0;
        self.next_decoy_ms = DECOY_PERIOD_MS;
        self.field = slots.to_vec();
        // Reward scales with the added search time of a bigger field
        // (choice time grows logarithmically with the number of keys;
        // baseline of MIN_FIELD_SLOTS keys scores x1.0).
        self.score_multiplier =
            (self.field.len() as f32 + 1.0).log2() / (MIN_FIELD_SLOTS as f32 + 1.0).log2();
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.targets.clear();
        self.flashes.clear();
    }

    fn window_ms(&self) -> u64 {
        let ramp = (self.elapsed_ms / 10_000) * WINDOW_RAMP_MS;
        WINDOW_START_MS.saturating_sub(ramp).max(WINDOW_MIN_MS)
    }

    fn free_slot(&mut self) -> Option<u8> {
        if self.field.is_empty() {
            return None;
        }
        for _ in 0..16 {
            let pick = self.pick_index(self.field.len());
            let slot = self.field[pick];
            if !self.targets.iter().any(|t| t.slot == slot) {
                return Some(slot);
            }
        }
        None
    }

    fn spawn(&mut self, kind: Kind) {
        let Some(slot) = self.free_slot() else {
            return;
        };
        let window_ms = if kind == Kind::Bonus {
            BONUS_WINDOW_MS
        } else {
            self.window_ms()
        };
        self.targets.push(Target {
            slot,
            kind,
            window_ms,
            expires_ms: self.elapsed_ms + window_ms,
        });
    }

    pub fn update(&mut self, dt_ms: u64) {
        if !self.active || self.over {
            return;
        }
        self.elapsed_ms += dt_ms;

        let mut strikes = 0;
        self.targets.retain(|t| {
            if self.elapsed_ms >= t.expires_ms {
                if t.kind == Kind::Target {
                    strikes += 1;
                }
                false
            } else {
                true
            }
        });
        if strikes > 0 {
            self.strikes += strikes;
            self.combo = 0;
        }
        self.flashes
            .retain(|&(_, expiry, _)| self.elapsed_ms < expiry);
        if self.strikes >= MAX_STRIKES {
            self.over = true;
            self.targets.clear();
            return;
        }

        let active_targets = self
            .targets
            .iter()
            .filter(|t| t.kind == Kind::Target)
            .count();
        let desired = ((self.elapsed_ms / 10_000) as usize + 1).min(MAX_TARGETS);
        if active_targets < desired && self.elapsed_ms >= self.next_spawn_ms {
            self.next_spawn_ms = self.elapsed_ms + SPAWN_GAP_MS;
            if self.roll_pct(BONUS_CHANCE_PCT)
                && !self.targets.iter().any(|t| t.kind == Kind::Bonus)
            {
                self.spawn(Kind::Bonus);
            } else {
                self.spawn(Kind::Target);
            }
        }
        if self.elapsed_ms >= self.next_decoy_ms {
            self.next_decoy_ms = self.elapsed_ms + DECOY_PERIOD_MS;
            if !self.targets.iter().any(|t| t.kind == Kind::Decoy)
                && self.roll_pct(DECOY_CHANCE_PCT)
            {
                self.spawn(Kind::Decoy);
            }
        }
    }

    pub fn click(&mut self, slot: u8) -> ClickOutcome {
        if !self.active || self.over {
            return ClickOutcome::Inactive;
        }
        let Some(pos) = self.targets.iter().position(|t| t.slot == slot) else {
            return ClickOutcome::Miss;
        };
        let target = self.targets.remove(pos);
        let remaining = target.expires_ms.saturating_sub(self.elapsed_ms);
        match target.kind {
            Kind::Target => {
                let speed_bonus = remaining * 20 / target.window_ms.max(1);
                let base = 10 + speed_bonus as u32 + self.combo.min(20);
                self.score += (base as f32 * self.score_multiplier).round() as u32;
                self.combo += 1;
                self.best_combo = self.best_combo.max(self.combo);
                self.flashes
                    .push((slot, self.elapsed_ms + HIT_FLASH_MS, HIT_COLOR));
                ClickOutcome::Hit
            }
            Kind::Bonus => {
                let speed_bonus = remaining * 50 / target.window_ms.max(1);
                let base = 50 + speed_bonus as u32;
                self.score += (base as f32 * self.score_multiplier).round() as u32;
                self.combo += 1;
                self.best_combo = self.best_combo.max(self.combo);
                self.flashes
                    .push((slot, self.elapsed_ms + HIT_FLASH_MS, HIT_COLOR));
                ClickOutcome::Bonus
            }
            Kind::Decoy => {
                self.score = self.score.saturating_sub(10);
                self.combo = 0;
                self.flashes
                    .push((slot, self.elapsed_ms + HIT_FLASH_MS, DECOY_COLOR));
                ClickOutcome::Decoy
            }
        }
    }

    pub fn frame(&self) -> Vec<u8> {
        let mut frame = vec![0u8; self.frame_len];
        if !self.active {
            return frame;
        }
        for target in &self.targets {
            let color = match target.kind {
                Kind::Target => TARGET_COLOR,
                Kind::Decoy => DECOY_COLOR,
                Kind::Bonus => BONUS_COLOR,
            };
            put(&mut frame, target.slot, color);
        }
        for &(slot, _, color) in &self.flashes {
            put(&mut frame, slot, color);
        }
        frame
    }
}

fn put(frame: &mut [u8], slot: u8, color: [u8; 3]) {
    let slot = slot as usize;
    if slot * 3 + 2 < frame.len() {
        frame[slot * 3..slot * 3 + 3].copy_from_slice(&color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots() -> Vec<u8> {
        (0..96u8).collect()
    }

    fn started() -> ReflexGame {
        let mut game = ReflexGame::new();
        game.start(42, &slots(), 378);
        game.update(16);
        game
    }

    #[test]
    fn spawns_a_target_on_first_update() {
        let game = started();
        assert!(!game.targets.is_empty());
        assert!(game.targets.iter().any(|t| t.kind == Kind::Target));
    }

    #[test]
    fn clicking_a_target_scores_and_clears_it() {
        let mut game = started();
        let slot = game.targets[0].slot;
        game.click(slot);
        assert!(game.score() > 0);
        assert!(!game.targets.iter().any(|t| t.slot == slot));
        assert_eq!(game.combo(), 1);
    }

    #[test]
    fn clicking_empty_slot_is_free() {
        let mut game = started();
        let used: Vec<u8> = game.targets.iter().map(|t| t.slot).collect();
        let empty = game
            .field
            .iter()
            .find(|s| !used.contains(s))
            .copied()
            .unwrap();
        let before = game.score();
        game.click(empty);
        assert_eq!(game.score(), before);
        assert_eq!(game.combo(), 0);
    }

    #[test]
    fn missed_targets_are_strikes_and_five_strikes_end_the_run() {
        let mut game = ReflexGame::new();
        game.start(7, &slots(), 378);
        for _ in 0..MAX_STRIKES {
            game.next_spawn_ms = 0;
            game.update(16);
            let expiry = game
                .targets
                .iter()
                .filter(|t| t.kind == Kind::Target)
                .map(|t| t.expires_ms)
                .min()
                .unwrap_or(game.elapsed_ms + 1);
            game.update(expiry - game.elapsed_ms + 1);
            game.next_spawn_ms = u64::MAX - 1;
            game.next_decoy_ms = u64::MAX - 1;
        }
        assert_eq!(game.strikes(), MAX_STRIKES);
        assert!(game.is_over());
    }

    #[test]
    fn decoy_click_costs_points_and_combo() {
        let mut game = ReflexGame::new();
        game.start(99, &slots(), 378);
        game.spawn(Kind::Decoy);
        game.score = 30;
        game.combo = 4;
        let slot = game
            .targets
            .iter()
            .find(|t| t.kind == Kind::Decoy)
            .unwrap()
            .slot;
        game.click(slot);
        assert_eq!(game.score(), 20);
        assert_eq!(game.combo(), 0);
    }

    #[test]
    fn playfield_stays_within_supplied_slots() {
        let mut game = ReflexGame::new();
        let subset: Vec<u8> = (0..24).collect();
        game.start(1234, &subset, 378);
        assert_eq!(game.field.len(), 24);
        for _ in 0..50 {
            game.update(100);
            assert!(game.targets.iter().all(|t| game.field.contains(&t.slot)));
        }
    }

    #[test]
    fn score_multiplier_scales_with_field_size() {
        let mut small = ReflexGame::new();
        small.start(42, &(0..12u8).collect::<Vec<_>>(), 378);
        assert!((small.score_multiplier() - 1.0).abs() < 1e-6);
        small.update(16);
        let slot = small.targets[0].slot;
        small.click(slot);

        let mut large = ReflexGame::new();
        large.start(42, &slots(), 378);
        assert!(large.score_multiplier() > 1.7 && large.score_multiplier() < 1.9);
        large.update(16);
        let slot = large.targets[0].slot;
        large.click(slot);

        assert!(large.score() > small.score());
    }

    #[test]
    fn frame_shows_target_colour_at_slot() {
        let game = started();
        let frame = game.frame();
        let slot = game.targets[0].slot as usize;
        let kind = game.targets[0].kind;
        let expected = match kind {
            Kind::Target => TARGET_COLOR,
            Kind::Decoy => DECOY_COLOR,
            Kind::Bonus => BONUS_COLOR,
        };
        assert_eq!(&frame[slot * 3..slot * 3 + 3], &expected);
    }
}
