use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use fastrand::Rng;
use fm27_tuner_core::newgen::{MULT_MAX, MULT_MIN};

use super::{ATTR_FIRST, PLAYER_BLOCK, PosCategory, primary_position};
use crate::{hook, logger, memory};

mod training;
use training::{Affinity, BUNDLES, affinity};

type Multipliers = [f32; hook::ATTR_BLOCK_LEN];
type Mask = u128; // One bit per native attribute ID.
const FLOOR: f32 = 0.35;

#[derive(Clone, Copy, Default)]
struct Side {
    all: Mask,
    bundles: [Mask; 3],
}

#[derive(Clone, Copy)]
struct Profile {
    gain: Side,
    loss: Side,
}

type Pools = [Vec<Profile>; 3];
pub(super) struct Profiles([Pools; PosCategory::ALL.len()]);

fn extend(previous: &[Side], options: &[Vec<Mask>], index: usize) -> Vec<Side> {
    let mut distinct = BTreeMap::new();
    for side in previous {
        for focuses in options {
            // A shared attribute belongs to the first bundle only. Every focus
            // must still contribute, and each final bundle must change 4+ slots.
            if focuses.iter().any(|m| m & !side.all == 0) {
                continue;
            }
            let added = focuses.iter().fold(0, |a, b| a | b) & !side.all;
            let count = added.count_ones();
            if count < 4
                || side.bundles[..index]
                    .iter()
                    .any(|m| count.abs_diff(m.count_ones()) > 1)
            {
                continue;
            }
            let mut next = *side;
            next.all |= added;
            next.bundles[index] = added;
            next.bundles[..=index].sort_unstable_by_key(|m| m.count_ones());
            // Don't make a set of attributes more likely just because several
            // orders or combinations of training focuses yield the same set.
            distinct.entry(next.all).or_insert(next);
        }
    }
    distinct.into_values().collect()
}

fn pools(pos: PosCategory) -> Pools {
    let mut gains = Vec::new();
    let mut losses = Vec::new();
    for &bundle in BUNDLES {
        if bundle
            .iter()
            .any(|&f| affinity(pos, f) == Affinity::Unrelated)
        {
            continue;
        }
        let masks = bundle
            .iter()
            .map(|f| f.attributes().iter().fold(0, |m, id| m | (1_u128 << id)))
            .collect();
        if bundle
            .iter()
            .any(|&f| affinity(pos, f) == Affinity::Typical)
        {
            losses.push(masks);
        } else {
            gains.push(masks);
        }
    }
    let mut positive = vec![Side::default()];
    let mut negative = vec![Side::default()];
    std::array::from_fn(|index| {
        positive = extend(&positive, &gains, index);
        negative = extend(&negative, &losses, index);
        let mut profiles = Vec::new();
        for &gain in &positive {
            for &loss in &negative {
                if gain.all & loss.all != 0
                    || gain.all.count_ones().abs_diff(loss.all.count_ones()) > 1
                {
                    continue;
                }
                let min = gain.bundles[0]
                    .count_ones()
                    .min(loss.bundles[0].count_ones());
                let max = gain.bundles[index]
                    .count_ones()
                    .max(loss.bundles[index].count_ones());
                if max - min <= 1 {
                    profiles.push(Profile { gain, loss });
                }
            }
        }
        profiles
    })
}

fn ids(mut mask: Mask) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if mask == 0 {
            return None;
        }
        let id = mask.trailing_zeros() as usize;
        mask &= mask - 1;
        Some(id)
    })
}

impl Profile {
    fn fits(&self, values: &Multipliers) -> bool {
        // Keep enough room for the change to survive rounding to f32 on both sides.
        ids(self.gain.all).all(|i| values[i] > 0.0 && MULT_MAX - values[i] > 1e-6)
            && ids(self.loss.all).all(|i| values[i] - FLOOR > 1e-6)
    }

    fn redistribute(&self, values: &mut Multipliers, rng: &mut Rng) {
        for (gain, loss) in self.gain.bundles.into_iter().zip(self.loss.bundles) {
            if gain == 0 {
                break;
            }
            // A common budget also covers unequal sizes (e.g. 4 gains vs 5 losses).
            let (g, l) = (gain.count_ones(), loss.count_ones());
            let mut budget = f64::from(rng.u32(200 * g.max(l)..=350 * g.min(l))) / 1000.0;
            let (g, l) = (f64::from(g), f64::from(l));
            for i in ids(gain) {
                budget = budget.min((f64::from(MULT_MAX) - f64::from(values[i])) * g);
            }
            for i in ids(loss) {
                budget = budget.min((f64::from(values[i]) - f64::from(FLOOR)) * l);
            }
            for i in ids(gain) {
                values[i] = (f64::from(values[i]) + budget / g) as f32;
            }
            for i in ids(loss) {
                values[i] = (f64::from(values[i]) - budget / l) as f32;
            }
        }
    }
}

impl Profiles {
    pub(super) fn new() -> Result<Self, String> {
        let profiles = PosCategory::ALL.map(pools);
        for (pos, [single, double, _]) in PosCategory::ALL.into_iter().zip(&profiles) {
            if single.is_empty() || double.is_empty() {
                return Err(format!(
                    "Newgens: incomplete training bundles for {}",
                    pos.code()
                ));
            }
        }
        Ok(Self(profiles))
    }

    fn choose(
        &self,
        pos: PosCategory,
        count: usize,
        values: &Multipliers,
        rng: &mut Rng,
    ) -> Option<&Profile> {
        let pools = &self.0[pos.index() as usize];
        // Never turn a multiple profile into a single one. Some positions cannot
        // supply six disjoint bundles, and custom tables can disable attributes.
        let minimum = count.min(2);
        for n in (minimum..=count).rev() {
            let pool = &pools[n - 1];
            if !pool.is_empty() {
                let profile = &pool[rng.usize(..pool.len())];
                if profile.fits(values) {
                    return Some(profile);
                }
                let mut valid = pool.iter().filter(|p| p.fits(values));
                let eligible = valid.clone().count();
                if eligible > 0 {
                    return valid.nth(rng.usize(..eligible));
                }
            }
        }
        None
    }

    // A successful call at 0x03696066 copies 69 floats to the caller's per-player
    // buffer. FM reads them at 0x03696A77, after role selection and before normalization.
    pub(super) unsafe fn apply(&self, player: *mut c_void, mults: *mut f32, rng: &mut Rng) {
        let count = match rng.u8(..200) {
            0..=10 => 1, // 5.5% of all eligible players
            11..=12 => 2,
            13..=14 => 3,
            _ => return,
        };
        let positions = player.cast::<u8>().wrapping_add(PLAYER_BLOCK);
        if !memory::is_range_readable(positions as usize, ATTR_FIRST)
            || !memory::is_range_readable(mults as usize, size_of::<Multipliers>())
            || !memory::is_range_writable(mults as usize, size_of::<Multipliers>())
        {
            logger::warn("Newgens: skipped atypical profile, inaccessible selector buffers");
            return;
        }
        let positions = unsafe { positions.cast::<[u8; ATTR_FIRST]>().read() };
        let Some(pos) = primary_position(&positions) else {
            return;
        };
        let output = mults.cast::<Multipliers>();
        let mut values = unsafe { output.read_unaligned() };
        if values[..ATTR_FIRST].iter().any(|&v| v != 0.0)
            || values[ATTR_FIRST..]
                .iter()
                .any(|v| !(MULT_MIN..=MULT_MAX).contains(v))
        {
            logger::warn("Newgens: skipped atypical profile, invalid template multipliers");
            return;
        }
        let Some(profile) = self.choose(pos, count, &values, rng) else {
            static WARNED: AtomicBool = AtomicBool::new(false);
            if !WARNED.swap(true, Ordering::Relaxed) {
                logger::warn(
                    "Newgens: template limits prevent a complete atypical profile; no partial changes applied",
                );
            }
            return;
        };
        profile.redistribute(&mut values, rng);
        unsafe { output.write_unaligned(values) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm27_tuner_core::newgen::elite;
    use std::sync::OnceLock;

    fn profiles() -> &'static Profiles {
        static PROFILES: OnceLock<Profiles> = OnceLock::new();
        PROFILES.get_or_init(|| Profiles::new().unwrap())
    }

    #[test]
    fn single_and_multiple_rates_are_shares_of_all_newgens() {
        let mut player = [0u8; PLAYER_BLOCK + ATTR_FIRST];
        player[PLAYER_BLOCK + 11] = 20;
        player[PLAYER_BLOCK + 8] = 17;
        let mut original = [1.0; hook::ATTR_BLOCK_LEN];
        original[..ATTR_FIRST].fill(0.0);
        let mut rng = Rng::with_seed(42);
        let (mut single, mut multiple) = (0, 0);
        for _ in 0..200_000 {
            let mut values = original;
            unsafe { profiles().apply(player.as_mut_ptr().cast(), values.as_mut_ptr(), &mut rng) };
            match values.iter().filter(|&&v| v > 1.0).count() {
                0 => assert_eq!(values, original),
                4..=7 => single += 1,
                8.. => multiple += 1,
                n => panic!("partial exchange of {n} attributes"),
            }
        }
        assert!((10_600..=11_400).contains(&single), "{single} single");
        assert!((3_750..=4_250).contains(&multiple), "{multiple} multiple");
        player[PLAYER_BLOCK + 9] = 20;
        let mut values = original;
        for _ in 0..500 {
            unsafe { profiles().apply(player.as_mut_ptr().cast(), values.as_mut_ptr(), &mut rng) };
        }
        assert_eq!(values, original);
    }

    #[test]
    fn every_exchange_is_disjoint_balanced_and_preserves_weight() {
        let mut rng = Rng::with_seed(7);
        for pools in &profiles().0 {
            for (i, pool) in pools.iter().enumerate() {
                for profile in pool {
                    let mut seen = 0;
                    let mut sizes = Vec::new();
                    for side in [profile.gain, profile.loss] {
                        for &bundle in &side.bundles[..=i] {
                            assert_eq!(bundle & seen, 0);
                            seen |= bundle;
                            sizes.push(bundle.count_ones());
                        }
                    }
                    let min = *sizes.iter().min().unwrap();
                    assert!(min >= 4 && sizes.iter().max().unwrap() - min <= 1);
                    let mut values = [1.0; hook::ATTR_BLOCK_LEN];
                    profile.redistribute(&mut values, &mut rng);
                    let mut delta = 0.0;
                    for (id, v) in values.into_iter().enumerate() {
                        let bit = 1_u128 << id;
                        assert_eq!(v > 1.0, profile.gain.all & bit != 0);
                        assert_eq!(v < 1.0, profile.loss.all & bit != 0);
                        if id < ATTR_FIRST
                            || matches!(id, 23 | 39 | 40 | 42 | 45 | 55 | 56 | 59 | 62..=66)
                        {
                            assert_eq!(v, 1.0);
                        }
                        delta += v - 1.0;
                    }
                    assert!(delta.abs() < 1e-5);
                }
            }
        }
    }

    #[test]
    fn affinities_allow_unusual_but_relevant_players() {
        use PosCategory::*;
        let pools = |pos: PosCategory| &profiles().0[pos.index() as usize];
        let includes = |pos, gain: &[usize], loss: &[usize]| {
            pools(pos)[0].iter().any(|p| {
                ids(p.gain.all).eq(gain.iter().copied()) && ids(p.loss.all).eq(loss.iter().copied())
            })
        };
        assert!(includes(
            DefMid,
            &[16, 33, 37, 38, 43, 67, 68],
            &[44, 49, 51, 52, 53, 54]
        ));
        assert!(includes(
            Dr,
            &[15, 22, 25, 33, 38, 41],
            &[18, 20, 24, 58, 60, 68]
        ));
        assert!(includes(Amr, &[18, 51, 54, 58], &[49, 53, 57, 61]));
        for p in pools(Aml).iter().flatten() {
            assert!(!ids(p.gain.all).any(|i| i == 16));
        }
        for p in pools(CentreBack).iter().flatten() {
            assert!(!ids(p.gain.all | p.loss.all).any(|i| matches!(i, 17 | 19)));
        }
    }

    #[test]
    fn triple_draws_use_two_exchanges_only_when_three_cannot_fit() {
        let mut rng = Rng::with_seed(8);
        let base = [1.0; hook::ATTR_BLOCK_LEN];
        for pos in PosCategory::ALL {
            let selected = profiles().choose(pos, 3, &base, &mut rng).unwrap();
            let expected = if matches!(pos, PosCategory::Gk | PosCategory::CentreBack) {
                2
            } else {
                3
            };
            for side in [selected.gain, selected.loss] {
                assert_eq!(
                    side.bundles.iter().filter(|&&b| b != 0).count(),
                    expected,
                    "{pos:?}"
                );
            }
        }
    }

    #[test]
    fn all_elite_rows_allow_multiple_exchanges_but_custom_limits_can_block_them() {
        let mut rng = Rng::with_seed(19);
        for row in elite::preset().0 {
            let mut base = [0.0; hook::ATTR_BLOCK_LEN];
            base[ATTR_FIRST..].copy_from_slice(&row.mults);
            for count in 1..=3 {
                let p = profiles()
                    .choose(row.category, count, &base, &mut rng)
                    .unwrap();
                let mut values = base;
                p.redistribute(&mut values, &mut rng);
                assert!(values.iter().all(|v| (MULT_MIN..=MULT_MAX).contains(v)));
                assert!(ids(p.gain.all).all(|i| values[i] > base[i]));
                assert!(ids(p.loss.all).all(|i| values[i] < base[i] && values[i] >= FLOOR));
                let delta: f32 = values.iter().zip(base).map(|(a, b)| a - b).sum();
                assert!(delta.abs() < 1e-5);
                if count > 1 {
                    assert!(p.gain.all.count_ones() >= 8 && p.loss.all.count_ones() >= 8);
                }
            }
        }
        let mut locked = [0.0; hook::ATTR_BLOCK_LEN];
        locked[20] = MULT_MAX;
        locked[24] = FLOOR;
        assert!(
            profiles()
                .choose(PosCategory::DefMid, 3, &locked, &mut rng)
                .is_none()
        );
    }
}
