//! `aging.cfg`: post-scaling of the physical attribute losses FM27 applies during its daily
//! player progression, with optional weights for Natural Fitness and each attribute's level.
//!
//! The native hook snapshots a player's persistent 69-byte block (15 position ratings 1-20 then
//! 54 attributes 1-100, internal FM order) around the game's own per-player progression call and
//! only rescales the physical attributes that the game itself lowered. Gains are never touched.
//!
//! Both weights use pre-progression values. High NF reduces all losses, whereas a high
//! attribute level increases only the loss of that attribute.

/// Sibling of `levers.cfg` and `heroes.cfg` in the plugin folder.
pub const AGING_CFG_FILE_NAME: &str = "aging.cfg";

/// Length of the persistent block (positions + attributes).
pub const PLAYER_BLOCK_LEN: usize = 69;
/// Position ratings stored before the attributes.
pub const PLAYER_BLOCK_POSITIONS: usize = 15;

/// Attribute indices (internal FM storage order, 0-based after the 15 positions) of FM's
/// Physical category: Acceleration, Strength, Stamina, Pace, Jumping Reach, Balance, Agility,
/// Natural Fitness.
pub const PHYSICAL_ATTR_INDICES: [usize; 8] = [34, 36, 37, 38, 39, 42, 46, 50];
/// Natural Fitness in the internal storage order.
pub const NATURAL_FITNESS_INDEX: usize = 50;

pub const DEFAULT_DECLINE_PCT: u16 = 100;
pub const MAX_DECLINE_PCT: u16 = 300;
pub const DEFAULT_NF_INFLUENCE_PCT: u16 = 0;
pub const MAX_NF_INFLUENCE_PCT: u16 = 100;
pub const MAX_ATTRIBUTE_INFLUENCE_PCT: u16 = 100;

const KEY_DECLINE: &str = "physical_decline_pct";
const KEY_NF: &str = "natural_fitness_influence_pct";
const KEY_ATTRIBUTE: &str = "attribute_level_influence_pct";

/// Keep sub-point precision as an attribute falls through the 1–20 range.
pub fn physical_rating(raw: u8) -> f64 {
    f64::from(raw.clamp(5, 100)) / 5.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgingConfig {
    /// Share of the game's own physical loss that is kept (100 = vanilla, 0 = no loss).
    pub decline_pct: u16,
    /// Extra weight of Natural Fitness on that loss (0 = vanilla).
    pub nf_influence_pct: u16,
    /// Symmetric penalty for high and protection for low physical ratings (0 = off).
    pub attribute_influence_pct: u16,
}

impl Default for AgingConfig {
    fn default() -> Self {
        Self::VANILLA
    }
}

impl AgingConfig {
    pub const VANILLA: Self = Self {
        decline_pct: DEFAULT_DECLINE_PCT,
        nf_influence_pct: DEFAULT_NF_INFLUENCE_PCT,
        attribute_influence_pct: 0,
    };

    pub fn is_vanilla(&self) -> bool {
        *self == Self::VANILLA
    }

    pub fn clamped(self) -> Self {
        Self {
            decline_pct: self.decline_pct.min(MAX_DECLINE_PCT),
            nf_influence_pct: self.nf_influence_pct.min(MAX_NF_INFLUENCE_PCT),
            attribute_influence_pct: self.attribute_influence_pct.min(MAX_ATTRIBUTE_INFLUENCE_PCT),
        }
    }

    /// Keep decline in the upper word and use one byte for each 0–100 weight.
    pub const fn pack(&self) -> u32 {
        let [hi, lo] = self.decline_pct.to_be_bytes();
        u32::from_be_bytes([hi, lo, self.attribute_influence_pct as u8, self.nf_influence_pct as u8])
    }

    pub fn unpack(raw: u32) -> Self {
        Self {
            decline_pct: (raw >> 16) as u16,
            attribute_influence_pct: ((raw >> 8) & 0xff) as u16,
            nf_influence_pct: (raw & 0xff) as u16,
        }
        .clamped()
    }

    pub fn loss_multiplier(&self, nf_raw: u8, attribute_raw: u8) -> f64 {
        let cfg = self.clamped();
        let nf = physical_rating(nf_raw).round();
        let rating = physical_rating(attribute_raw);
        let nf_factor = 1.0 + f64::from(cfg.nf_influence_pct) / 100.0 * (10.5 - nf) / 9.5;
        let level_factor = 1.0 + f64::from(cfg.attribute_influence_pct) / 100.0 * (rating - 10.5) / 9.5;
        f64::from(cfg.decline_pct) / 100.0 * nf_factor * level_factor
    }

    /// Guaranteed raw loss and probability of losing one more unit, bounded by the raw floor.
    pub fn loss_distribution(&self, loss: u8, nf_raw: u8, attribute_raw: u8) -> (u8, f64) {
        let expected = (f64::from(loss) * self.loss_multiplier(nf_raw, attribute_raw))
            .min(f64::from(attribute_raw.saturating_sub(1)));
        (expected.floor() as u8, expected.fract())
    }

    pub fn tuned_loss(&self, loss: u8, nf_raw: u8, attribute_raw: u8, unit: f64) -> u8 {
        let (whole, extra) = self.loss_distribution(loss, nf_raw, attribute_raw);
        whole + u8::from(unit < extra)
    }

    /// Rewrites `after` so each physical loss between `before` and `after` is rescaled.
    /// Returns the number of attributes changed. Both blocks must pass [`is_valid_player_block`].
    pub fn apply_to_block(
        &self,
        before: &[u8; PLAYER_BLOCK_LEN],
        after: &mut [u8; PLAYER_BLOCK_LEN],
        mut unit: impl FnMut() -> f64,
    ) -> usize {
        if self.is_vanilla() {
            return 0;
        }
        let nf_raw = before[PLAYER_BLOCK_POSITIONS + NATURAL_FITNESS_INDEX];
        let mut changed = 0;
        for idx in PHYSICAL_ATTR_INDICES {
            let at = PLAYER_BLOCK_POSITIONS + idx;
            let (old, new) = (before[at], after[at]);
            if new >= old {
                continue;
            }
            let tuned = old - self.tuned_loss(old - new, nf_raw, old, unit());
            if tuned != new {
                after[at] = tuned;
                changed += 1;
            }
        }
        changed
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut cfg = Self::default();
        for (n, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            let [key, value] = parts.as_slice() else {
                return Err(format!("line {}: expected `<key> <value>`", n + 1));
            };
            let (max, slot) = match *key {
                KEY_DECLINE => (MAX_DECLINE_PCT, &mut cfg.decline_pct),
                KEY_NF => (MAX_NF_INFLUENCE_PCT, &mut cfg.nf_influence_pct),
                KEY_ATTRIBUTE => (MAX_ATTRIBUTE_INFLUENCE_PCT, &mut cfg.attribute_influence_pct),
                other => return Err(format!("line {}: unknown key `{other}`", n + 1)),
            };
            let v: u16 = value.parse().map_err(|_| format!("line {}: `{value}` is not a whole number", n + 1))?;
            if v > max {
                return Err(format!("line {}: {key} must be 0-{max}", n + 1));
            }
            *slot = v;
        }
        Ok(cfg)
    }

    pub fn serialize(&self) -> String {
        format!(
            "# FM27 Engine Tuner - physical decline (daily player progression)\n\
             # {KEY_DECLINE}: share of the game's own physical attribute losses kept (100 = vanilla, 0-{MAX_DECLINE_PCT})\n\
             # {KEY_NF}: extra Natural Fitness weight on those losses (0 = vanilla, 0-{MAX_NF_INFLUENCE_PCT})\n\
             # {KEY_ATTRIBUTE}: higher ratings lose more and lower ratings lose less (0 = off, 0-{MAX_ATTRIBUTE_INFLUENCE_PCT})\n\
             {KEY_DECLINE} {}\n{KEY_NF} {}\n{KEY_ATTRIBUTE} {}\n",
            self.decline_pct, self.nf_influence_pct, self.attribute_influence_pct
        )
    }
}

/// Same guard as the FM27 editor: positions 1-20 and attributes 1-100.
pub fn is_valid_player_block(block: &[u8; PLAYER_BLOCK_LEN]) -> bool {
    block[..PLAYER_BLOCK_POSITIONS].iter().all(|&v| (1..=20).contains(&v))
        && block[PLAYER_BLOCK_POSITIONS..].iter().all(|&v| (1..=100).contains(&v))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(nf: u8) -> [u8; PLAYER_BLOCK_LEN] {
        let mut b = [10u8; PLAYER_BLOCK_LEN];
        b[PLAYER_BLOCK_POSITIONS..].fill(60);
        b[PLAYER_BLOCK_POSITIONS + NATURAL_FITNESS_INDEX] = nf;
        b
    }

    #[test]
    fn parse_round_trips_and_rejects_bad_lines() {
        let cfg = AgingConfig { decline_pct: 300, nf_influence_pct: 75, attribute_influence_pct: 60 };
        assert_eq!(AgingConfig::parse(&cfg.serialize()), Ok(cfg));
        assert_eq!(AgingConfig::parse(""), Ok(AgingConfig::default()));
        assert!(AgingConfig::parse("physical_decline_pct 301").is_err());
        assert!(AgingConfig::parse("natural_fitness_influence_pct 101").is_err());
        assert!(AgingConfig::parse("attribute_level_influence_pct 101").is_err());
        let legacy = AgingConfig::parse("physical_decline_pct 60\nnatural_fitness_influence_pct 25").unwrap();
        assert_eq!(legacy.attribute_influence_pct, 0);
        assert_eq!(legacy.loss_multiplier(100, 100), legacy.loss_multiplier(100, 5));
        assert!(AgingConfig::parse("physical_decline_pct -1").is_err());
        assert!(AgingConfig::parse("pace 50").is_err());
        assert_eq!(AgingConfig::unpack(cfg.pack()), cfg);
    }

    #[test]
    fn natural_fitness_influence_scales_losses_around_nf_10_5() {
        let cfg = AgingConfig { nf_influence_pct: 100, ..AgingConfig::default() };
        assert_eq!(cfg.loss_multiplier(100, 60), 0.0);
        assert!((cfg.loss_multiplier(5, 60) - 2.0).abs() < 1e-9);
        let half = AgingConfig { decline_pct: 50, ..AgingConfig::default() };
        assert!((half.loss_multiplier(5, 60) - 0.5).abs() < 1e-9);
        assert!((half.loss_multiplier(100, 60) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn level_alone_scales_each_loss_from_its_own_pre_progression_rating() {
        let cfg = AgingConfig::parse("attribute_level_influence_pct 50").unwrap();
        let mut before = block(80);
        let pace = PLAYER_BLOCK_POSITIONS + 38;
        let strength = PLAYER_BLOCK_POSITIONS + 36;
        before[pace] = 100;
        before[strength] = 5;
        let mut after = before;
        after[pace] -= 2;
        after[strength] -= 2;
        assert_eq!(cfg.apply_to_block(&before, &mut after, || 0.99), 2);
        assert_eq!((after[pace], after[strength]), (97, 4));
        assert!(cfg.loss_multiplier(80, 97) < cfg.loss_multiplier(80, 100));
    }

    #[test]
    fn level_compounds_with_fitness_and_rate_without_overriding_zero_loss() {
        let cfg = AgingConfig { decline_pct: 50, nf_influence_pct: 100, attribute_influence_pct: 100 };
        assert_eq!(cfg.loss_multiplier(5, 100), 2.0);
        assert_eq!(cfg.loss_multiplier(100, 100), 0.0);
        assert_eq!(cfg.loss_multiplier(5, 1), 0.0);
        assert_eq!(AgingConfig { decline_pct: 0, ..cfg }.loss_multiplier(5, 100), 0.0);
    }

    #[test]
    fn only_physical_losses_are_rescaled_and_gains_kept() {
        let before = block(25);
        let mut after = before;
        after[PLAYER_BLOCK_POSITIONS + 38] = 56; // Pace -4
        after[PLAYER_BLOCK_POSITIONS + 2] = 55; // Finishing -5 (not physical)
        after[PLAYER_BLOCK_POSITIONS + 36] = 62; // Strength +2
        let cfg = AgingConfig { decline_pct: 50, ..AgingConfig::default() };
        assert_eq!(cfg.apply_to_block(&before, &mut after, || 0.99), 1);
        assert_eq!(after[PLAYER_BLOCK_POSITIONS + 38], 58);
        assert_eq!(after[PLAYER_BLOCK_POSITIONS + 2], 55);
        assert_eq!(after[PLAYER_BLOCK_POSITIONS + 36], 62);

        let mut doubled = before;
        doubled[PLAYER_BLOCK_POSITIONS + 38] = 58;
        let cfg = AgingConfig { decline_pct: 300, ..AgingConfig::default() };
        cfg.apply_to_block(&before, &mut doubled, || 0.0);
        assert_eq!(doubled[PLAYER_BLOCK_POSITIONS + 38], 54);
    }

    #[test]
    fn fractional_losses_round_stochastically_and_never_drop_below_one() {
        let cfg = AgingConfig { decline_pct: 50, ..AgingConfig::default() };
        assert_eq!(cfg.tuned_loss(1, 50, 60, 0.49), 1);
        assert_eq!(cfg.tuned_loss(1, 50, 60, 0.51), 0);
        let mut before = block(50);
        before[PLAYER_BLOCK_POSITIONS + 34] = 3;
        let mut after = before;
        after[PLAYER_BLOCK_POSITIONS + 34] = 2;
        let cfg = AgingConfig { decline_pct: 300, ..AgingConfig::default() };
        cfg.apply_to_block(&before, &mut after, || 0.0);
        assert_eq!(after[PLAYER_BLOCK_POSITIONS + 34], 1);
    }

    #[test]
    fn block_guard_matches_positions_and_attribute_ranges() {
        assert!(is_valid_player_block(&block(60)));
        let mut bad = block(60);
        bad[3] = 21;
        assert!(!is_valid_player_block(&bad));
        let mut bad = block(60);
        bad[PLAYER_BLOCK_POSITIONS] = 0;
        assert!(!is_valid_player_block(&bad));
    }
}
