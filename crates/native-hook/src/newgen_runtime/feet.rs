use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use fm27_tuner_core::newgen::elite::weak_foot_counts;

use super::{ENABLED, NewgenRules, PLAYER_BLOCK, PosCategory, primary_position, verify_code};
use crate::{flair_boost::splitmix64, hook, logger, memory};

const CALL: usize = 0x031EE871;
const NORMALIZE: usize = 0x017BC710;
const LEFT: usize = 39;
const RIGHT: usize = 40;
const BLOCK_LEN: usize = hook::ATTR_BLOCK_LEN;
// Temporary player, not the match cache: written at 0x031EE601, read at 0x03694E5F.
const POTENTIAL: usize = 0x266;

type Normalize = unsafe extern "system" fn(*mut u8, *mut u8, u8, u8, *const u8);
static FINALIZER: OnceLock<(Normalize, NewgenRules)> = OnceLock::new();

pub(super) fn install(base: usize, rules: NewgenRules) -> Result<(), String> {
    // Only the newgen finalizer's call, not other users of the normalization routine.
    verify_code(
        base,
        0x031EE7C5,
        221,
        "c89617614716472694b0bb9eeff124bf2251ca3b9229a17b0c8eab464936db6b",
    )?;
    verify_code(
        base,
        NORMALIZE,
        1175,
        "b297f8a6509c98eb50cd6a6484889db17205fe27f55b943ad8f1c73a1d5aba22",
    )?;
    let original = unsafe { std::mem::transmute::<usize, Normalize>(base + NORMALIZE) };
    FINALIZER
        .set((original, rules))
        .map_err(|_| "preferred-foot hook already initialized")?;
    unsafe { redirect_call(base + CALL, base + NORMALIZE, normalize as *const () as usize) }
}

/// The unaligned rel32 operand fits in one aligned word on the verified build.
unsafe fn redirect_call(call: usize, original: usize, wrapper: usize) -> Result<(), String> {
    use memory::{FlushInstructionCache, GetCurrentProcess, PAGE_EXECUTE_READWRITE, VirtualProtect};
    let addr = call - 1;
    if !addr.is_multiple_of(8) || !memory::is_range_readable(addr, 8) {
        return Err("invalid preferred-foot call site".into());
    }
    let before = unsafe { (addr as *const [u8; 8]).read() };
    let offset = |target: usize| {
        i32::try_from(target as isize - (call as isize + 5))
            .map(i32::to_le_bytes)
            .map_err(|_| "preferred-foot call out of reach")
    };
    if before[1] != 0xe8 || before[2..6] != offset(original)? {
        return Err("unexpected preferred-foot call target".into());
    }
    let stub = hook::patch::near_jump_stub(call, wrapper)?;
    let mut after = before;
    after[2..6].copy_from_slice(&offset(stub)?);
    let mut old = 0;
    if unsafe { VirtualProtect(addr as *mut _, 8, PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
        return Err("cannot unprotect preferred-foot call".into());
    }
    let word = unsafe { &*(addr as *const AtomicU64) };
    let result = word.compare_exchange(
        u64::from_le_bytes(before),
        u64::from_le_bytes(after),
        Ordering::AcqRel,
        Ordering::Acquire,
    );
    let mut discard = 0;
    let restored = unsafe { VirtualProtect(addr as *mut _, 8, old, &mut discard) };
    let flushed = unsafe { FlushInstructionCache(GetCurrentProcess(), addr as *const _, 8) };
    if restored == 0 || flushed == 0 {
        return Err("could not restore or flush preferred-foot call; hook disabled".into());
    }
    result.map_err(|_| "preferred-foot call changed during installation")?;
    Ok(())
}

unsafe extern "system" fn normalize(attributes: *mut u8, player: *mut u8, mode: u8, flag: u8, missing: *const u8) {
    let (original, rules) = FINALIZER.get().expect("published Newgens finalizer");
    if !ENABLED.load(Ordering::Acquire) || hook::is_disabled() {
        return unsafe { original(attributes, player, mode, flag, missing) };
    }
    unsafe { finalize(*original, rules, attributes, player, mode, flag, missing) };
}

unsafe fn finalize(
    original: Normalize,
    rules: &NewgenRules,
    attributes: *mut u8,
    player: *mut u8,
    mode: u8,
    flag: u8,
    missing: *const u8,
) {
    let generated = mode == 0
        && flag == 0xff
        && attributes.wrapping_add(8) == player.wrapping_add(PLAYER_BLOCK)
        && memory::is_range_readable(missing as usize, BLOCK_LEN)
        && unsafe { missing.add(LEFT).read() == 1 && missing.add(RIGHT).read() == 1 };
    unsafe { original(attributes, player, mode, flag, missing) };
    if !generated || hook::is_disabled() {
        return;
    }
    let ptr = attributes.wrapping_add(8);
    if !memory::is_range_readable(ptr as usize, BLOCK_LEN) || !memory::is_range_writable(ptr as usize, BLOCK_LEN) {
        super::report_rejected("inaccessible newgen attributes");
        return;
    }
    let block = unsafe { ptr.cast::<[u8; BLOCK_LEN]>().read() };
    let pa = if rules.elite_weak_foot {
        let addr = player.wrapping_add(POTENTIAL);
        if !memory::is_range_readable(addr as usize, 2) {
            super::report_rejected("unreadable newgen potential");
            return;
        }
        let value = unsafe { addr.cast::<u16>().read_unaligned() };
        if !(1..=200).contains(&value) {
            super::report_rejected("invalid newgen potential");
            return;
        }
        value
    } else {
        0
    };
    let mut adjusted = block;
    apply_rules(&mut adjusted, rules, pa, profile_seed(&block));
    if adjusted != block {
        for i in [9, 11, LEFT, RIGHT] {
            if adjusted[i] != block[i] {
                unsafe { ptr.add(i).write(adjusted[i]) };
            }
        }
        static LOGGED: AtomicBool = AtomicBool::new(false);
        if !LOGGED.swap(true, Ordering::Relaxed) {
            logger::info("Newgens: applied first finalizer adjustment");
        }
    }
}

// Exclude both feet so a role inversion never changes the draw or advances FM's RNG.
fn profile_seed(block: &[u8; BLOCK_LEN]) -> u64 {
    block[super::ATTR_FIRST..LEFT]
        .iter()
        .chain(&block[RIGHT + 1..])
        .fold(0u64, |s, &v| splitmix64(s ^ u64::from(v)))
}

fn apply_rules(block: &mut [u8; BLOCK_LEN], rules: &NewgenRules, pa: u16, seed: u64) {
    let (left, right) = (block[LEFT], block[RIGHT]);
    // FM scales the generated 1..20 attributes to 1..100 before normalization.
    if left == right || !(1..=100).contains(&left) || !(1..=100).contains(&right) {
        return;
    }
    let Some(pos) = primary_position(block) else {
        return;
    };
    if let Some(&pct) = rules.left_foot_pct.get(&pos)
        && (seed % 100 < u64::from(pct)) != (left > right)
    {
        block.swap(LEFT, RIGHT);
    }
    let weak_seed = splitmix64(seed);
    if rules.elite_weak_foot
        && let Some(counts) = weak_foot_counts(pos, pa)
    {
        let strong = block[LEFT].max(block[RIGHT]);
        let weak = if block[LEFT] < block[RIGHT] { LEFT } else { RIGHT };
        let mut roll = weak_seed % counts.iter().copied().map(u64::from).sum::<u64>();
        for (i, &count) in counts.iter().enumerate() {
            if roll < u64::from(count) {
                block[weak] = (5 * (i as u8 + 1)).min(strong - 1);
                break;
            }
            roll -= u64::from(count);
        }
    }
    if rules.elite_both_wings {
        // Top up the native 1/7 and 1/6 draws to about 41%, after role selection.
        let (other, chance) = match pos {
            PosCategory::Amr => (9, 31),
            PosCategory::Aml => (11, 29),
            _ => return,
        };
        let roll = splitmix64(weak_seed);
        if block[other] < 15 && roll % 100 < chance {
            block[other] = 15 + ((roll / 100) % 5) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm27_tuner_core::newgen::FootRules;

    fn should_swap(block: &[u8; BLOCK_LEN], rules: &FootRules, seed: u64) -> bool {
        let mut result = *block;
        let rules = NewgenRules {
            left_foot_pct: rules.clone(),
            ..Default::default()
        };
        apply_rules(&mut result, &rules, 0, seed);
        result[LEFT] != block[LEFT]
    }

    #[test]
    fn primary_decides_after_role_inversion_and_never_uses_a_secondary_rule() {
        let mut block = [1; BLOCK_LEN];
        block[11] = 20;
        block[9] = 19;
        block[LEFT] = 100;
        block[RIGHT] = 57;
        let mut rules = FootRules::from([(PosCategory::Aml, 0)]);
        assert!(!should_swap(&block, &rules, 99));
        rules.insert(PosCategory::Amr, 37);
        for roll in 0..100 {
            assert_eq!(should_swap(&block, &rules, roll), roll >= 37);
        }
        block.swap(LEFT, RIGHT);
        for roll in 0..100 {
            assert_eq!(should_swap(&block, &rules, roll), roll < 37);
        }
        block[9] = 20;
        assert!(!should_swap(&block, &rules, 0));
        block[9] = 19;
        block[RIGHT] = block[LEFT];
        assert!(!should_swap(&block, &rules, 0));
        block[RIGHT] = 101;
        assert!(!should_swap(&block, &rules, 0));
    }

    #[test]
    fn custom_chance_is_stable_across_inversions_and_varies_across_profiles() {
        let rules = FootRules::from([(PosCategory::Dl, 37)]);
        let mut block = [1; BLOCK_LEN];
        block[2] = 20;
        block[LEFT] = 55;
        block[RIGHT] = 100;
        let mut left_count = 0;
        for i in 0..10_000 {
            block[15] = (i / 100 + 1) as u8;
            block[16] = (i % 100 + 1) as u8;
            let roll = profile_seed(&block);
            let left = should_swap(&block, &rules, roll);
            block.swap(LEFT, RIGHT);
            assert_eq!(profile_seed(&block), roll);
            assert_eq!(should_swap(&block, &rules, roll), !left);
            block.swap(LEFT, RIGHT);
            left_count += usize::from(left);
        }
        assert!((3500..=3900).contains(&left_count), "{left_count} of 10000");
    }

    #[test]
    fn elite_draws_match_foot_and_opposite_wing_targets_without_erasing_other_positions() {
        let (_, rules) = fm27_tuner_core::newgen::elite::preset();
        for (slot, other, original_rate, expected_left) in [(9, 11, 6, 14), (11, 9, 7, 70)] {
            let (mut left, mut both) = (0, 0);
            for i in 0..20_000 {
                let mut block = [1; BLOCK_LEN];
                block[slot] = 20;
                block[10] = 16;
                block[RIGHT] = 100;
                block[LEFT] = 80;
                if i % original_rate == 0 {
                    block[other] = 18;
                }
                block[15] = (i % 100 + 1) as u8;
                block[16] = (i / 100 % 100 + 1) as u8;
                block[17] = (i / 10_000 + 1) as u8;
                let seed = profile_seed(&block);
                apply_rules(&mut block, &rules, 160, seed);
                assert_eq!((block[slot], block[10]), (20, 16));
                if i % original_rate == 0 {
                    assert_eq!(block[other], 18);
                }
                assert!(block[other] <= 19);
                assert_eq!(block[LEFT].max(block[RIGHT]), 100);
                left += i32::from(block[LEFT] > block[RIGHT]);
                both += i32::from(block[other] >= 15);
            }
            assert!((left - expected_left * 200).abs() < 200, "{left}");
            assert!((both - 41 * 200).abs() < 200, "{both}");
        }
    }

    #[test]
    fn weak_foot_keeps_the_strong_side_and_varies_by_position_and_potential() {
        let rules = NewgenRules {
            elite_weak_foot: true,
            ..Default::default()
        };
        for (slot, pa, expected_low) in [(0, 140, 40), (7, 140, 5), (7, 139, 14), (7, 119, 54)] {
            let mut low = 0;
            for seed in 0..20_000 {
                let mut block = [1; BLOCK_LEN];
                block[slot] = 20;
                block[LEFT] = 100;
                block[RIGHT] = 50;
                apply_rules(&mut block, &rules, pa, seed);
                assert_eq!(block[LEFT], 100);
                assert!((5..=95).contains(&block[RIGHT]) && block[RIGHT] % 5 == 0);
                low += i32::from(block[RIGHT] <= 35);
            }
            assert!((low - expected_low * 200).abs() < 200, "{slot} PA {pa}: {low}");
        }
    }

    #[test]
    fn elite_finalizer_reads_the_temporary_player_and_respects_preassigned_feet() {
        unsafe extern "system" fn original(attrs: *mut u8, _: *mut u8, _: u8, _: u8, _: *const u8) {
            unsafe { attrs.add(8 + LEFT).cast::<[u8; 2]>().write([97, 100]) };
        }
        let (_, rules) = fm27_tuner_core::newgen::elite::preset();
        let mut player = [0u8; POTENTIAL + 2];
        player[PLAYER_BLOCK + 11] = 20;
        let mut missing = [1; BLOCK_LEN];
        for (pa, assigned) in [(0u16, false), (201, false), (140, true), (140, false)] {
            player[POTENTIAL..].copy_from_slice(&pa.to_le_bytes());
            missing[RIGHT] = u8::from(!assigned);
            let ptr = player.as_mut_ptr();
            let attrs = ptr.wrapping_add(PLAYER_BLOCK - 8);
            unsafe { finalize(original, &rules, attrs, ptr, 0, 0xff, missing.as_ptr()) };
            let feet = &player[PLAYER_BLOCK + LEFT..=PLAYER_BLOCK + RIGHT];
            if assigned || pa != 140 {
                assert_eq!(feet, [97, 100]);
                assert_eq!(player[PLAYER_BLOCK + 9], 0);
            } else {
                assert!(feet.contains(&100) && !feet.contains(&97));
            }
        }
    }

    #[test]
    fn finalizer_only_exchanges_new_feet_after_the_original_pass() {
        unsafe extern "system" fn original(attrs: *mut u8, _: *mut u8, _: u8, _: u8, _: *const u8) {
            unsafe { attrs.add(8 + LEFT).cast::<[u8; 2]>().write([55, 100]) };
        }
        let rules = NewgenRules {
            left_foot_pct: FootRules::from([(PosCategory::Wbr, 100), (PosCategory::Wbl, 0)]),
            ..Default::default()
        };
        let mut player = [0u8; PLAYER_BLOCK + BLOCK_LEN];
        player[PLAYER_BLOCK + 14] = 20;
        player[PLAYER_BLOCK + 13] = 17;
        let mut missing = [1; BLOCK_LEN];
        let ptr = player.as_mut_ptr();
        let attrs = ptr.wrapping_add(PLAYER_BLOCK - 8);
        let mut expected = player;
        expected[PLAYER_BLOCK + LEFT..=PLAYER_BLOCK + RIGHT].copy_from_slice(&[100, 55]);
        unsafe { finalize(original, &rules, attrs, ptr, 0, 0xff, missing.as_ptr()) };
        assert_eq!(player, expected);
        missing[LEFT] = 0;
        expected.swap(PLAYER_BLOCK + LEFT, PLAYER_BLOCK + RIGHT);
        unsafe { finalize(original, &rules, attrs, ptr, 0, 0xff, missing.as_ptr()) };
        assert_eq!(player, expected);
    }
}
