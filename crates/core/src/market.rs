//! The workbench preview and the game use the same pre-position price calculation.

use std::path::Path;

pub const MARKET_CFG_FILE_NAME: &str = "market.cfg";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketConfig {
    pub country_pct: u8,
    pub reputation_weight: u8,
    pub ca_weight: u8,
    pub pa_weight: u8,
}

impl Default for MarketConfig {
    fn default() -> Self {
        Self::ABILITY_FIRST
    }
}

impl MarketConfig {
    pub const ABILITY_FIRST: Self = Self {
        country_pct: 20,
        reputation_weight: 15,
        ca_weight: 60,
        pa_weight: 25,
    };
    pub const VANILLA: Self = Self {
        country_pct: 100,
        reputation_weight: 100,
        ca_weight: 0,
        pa_weight: 0,
    };

    pub fn is_vanilla(self) -> bool {
        self.country_pct == 100
    }

    pub fn total_weight(self) -> u32 {
        u32::from(self.reputation_weight) + u32::from(self.ca_weight) + u32::from(self.pa_weight)
    }

    /// CA and PA are on a 200-point scale, reputation on a 10,000-point scale.
    /// Blend ratings before pricing so an unproven youngster isn't priced as a fraction
    /// of an already world-class player. Unresolved ratings keep the original price.
    pub fn tune_base(self, local: i32, reputation: u16, ca: u16, pa: u16) -> i32 {
        let total = self.total_weight();
        if self.country_pct >= 100
            || total == 0
            || local <= 0
            || reputation > 10_000
            || !(1..=200).contains(&ca)
            || !(1..=200).contains(&pa)
        {
            return local;
        }
        let score = (u32::from(reputation) * u32::from(self.reputation_weight)
            + 50 * u32::from(ca) * u32::from(self.ca_weight)
            + 50 * u32::from(pa) * u32::from(self.pa_weight)
            + total / 2)
            / total;
        let country = i64::from(self.country_pct);
        ((i64::from(local) * country + reference_price(score) * (100 - country) + 50) / 100) as i32
    }

    pub fn read(path: &Path) -> Result<Option<Self>, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text).map(Some),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut country = None;
        let mut rep = None;
        let mut ca = None;
        let mut pa = None;
        for (i, line) in text.lines().enumerate() {
            let mut words = line.split('#').next().unwrap_or_default().split_whitespace();
            let Some(key) = words.next() else { continue };
            let n = i + 1;
            let slot = match key {
                "country_pct" => &mut country,
                "reputation_weight" => &mut rep,
                "ca_weight" => &mut ca,
                "pa_weight" => &mut pa,
                _ => return Err(format!("line {n}: unknown key `{key}`")),
            };
            let value = words.next().and_then(|v| v.parse::<u8>().ok());
            if words.next().is_some() || value.is_none_or(|v| v > 100) {
                return Err(format!("line {n}: expected `{key}` and one integer from 0 to 100"));
            }
            if slot.is_some() {
                return Err(format!("line {n}: duplicate key `{key}`"));
            }
            *slot = value;
        }
        let config = Self {
            country_pct: country.ok_or("missing country_pct")?,
            reputation_weight: rep.ok_or("missing reputation_weight")?,
            ca_weight: ca.ok_or("missing ca_weight")?,
            pa_weight: pa.ok_or("missing pa_weight")?,
        };
        if config.total_weight() == 0 {
            return Err("at least one of reputation_weight, ca_weight, pa_weight must be positive".into());
        }
        Ok(config)
    }

    pub fn serialize(self) -> String {
        format!(
            "# FM27 Engine Tuner - base market value (restart FM27)\n\
             # Country: share of FM's original local price (100 = vanilla).\n\
             # The other three weights are relative to their sum.\n\
             country_pct {}\nreputation_weight {}\nca_weight {}\npa_weight {}\n",
            self.country_pct, self.reputation_weight, self.ca_weight, self.pa_weight
        )
    }
}

/// Tuner reference curve in GBP, not a particular country's FM table.
/// Each knot spans ten ability points (500 reputation points).
fn reference_price(score: u32) -> i64 {
    const GBP: [i64; 21] = [
        500,
        1_000,
        2_000,
        4_000,
        7_500,
        15_000,
        25_000,
        45_000,
        80_000,
        150_000,
        300_000,
        800_000,
        2_000_000,
        6_000_000,
        13_000_000,
        25_000_000,
        44_000_000,
        64_000_000,
        85_000_000,
        110_000_000,
        135_000_000,
    ];
    let i = (score / 500).min(19) as usize;
    let dx = i64::from(score) - i as i64 * 500;
    GBP[i] + (GBP[i + 1] - GBP[i]) * dx / 500
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ability_first_compresses_both_country_and_reputation_gaps() {
        let cfg = MarketConfig::default();
        let england = cfg.tune_base(20_000_000, 6500, 130, 130);
        let france = cfg.tune_base(5_600_000, 6500, 130, 130);
        assert_eq!((england, france), (8_800_000, 5_920_000));
        let higher_rep = cfg.tune_base(35_000_000, 7000, 130, 130);
        assert!((1..15_000_000).contains(&(higher_rep - england)));
        let higher_ca = cfg.tune_base(20_000_000, 6500, 140, 150);
        let higher_pa = cfg.tune_base(20_000_000, 6500, 130, 160);
        let base = cfg.tune_base(20_000_000, 6500, 130, 150);
        assert!(higher_ca > higher_pa && higher_pa > base);
    }

    #[test]
    fn weights_are_relative_and_invalid_players_are_untouched() {
        let cfg = MarketConfig {
            country_pct: 0,
            ca_weight: 1,
            pa_weight: 1,
            reputation_weight: 0,
        };
        assert_eq!(cfg.tune_base(800_000, 5000, 120, 140), 6_000_000);
        assert_eq!(cfg.tune_base(800_000, 8000, 120, 140), 6_000_000);
        assert_eq!(cfg.tune_base(800_000, 10000, 200, 200), 135_000_000);
        assert_eq!(cfg.tune_base(800_000, 5000, 120, u16::MAX), 800_000);
        assert_eq!(cfg.tune_base(0, 5000, 120, 140), 0);
        assert_eq!(MarketConfig::VANILLA.tune_base(800_000, 5000, 120, 140), 800_000);
    }

    #[test]
    fn config_round_trips_and_rejects_partial_or_ambiguous_files() {
        for cfg in [MarketConfig::default(), MarketConfig::VANILLA] {
            assert_eq!(MarketConfig::parse(&cfg.serialize()), Ok(cfg));
        }
        let valid = MarketConfig::default().serialize();
        for bad in [
            "country_pct 0".to_owned(),
            format!("{valid}ca_weight 50"),
            format!("{valid}foo 1"),
            valid.replace("country_pct 20", "country_pct 101"),
            valid.replace("pa_weight 25", "pa_weight -5"),
            "country_pct 10\nca_weight 0\npa_weight 0\nreputation_weight 0".to_owned(),
        ] {
            assert!(MarketConfig::parse(&bad).is_err(), "{bad}");
        }
    }
}
