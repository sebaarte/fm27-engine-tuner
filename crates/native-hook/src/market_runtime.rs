//! FM27 27.2.1 Windows x64. Only the base valuation caller passes a price
//! immediately after the position output. Never intercept the shared callee globally.

use crate::{aging_hook, hook, logger, win32};
use fm27_tuner_core::aging::{PLAYER_BLOCK_LEN, is_valid_player_block};
use fm27_tuner_core::market::{MARKET_CFG_FILE_NAME, MarketConfig};
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const CALL: usize = 0x016B627A;
const POSITION: usize = 0x00108540;
const POSITIONS_THIS: usize = 0x148;
const CURRENT_REP: usize = 0x260;
const CA: usize = 0x264;
const PA: usize = 0x266;

// At this call RDX = rsp+0x38, with the local price at rsp+0x3c.
#[repr(C)]
struct Quote {
    position_mask: u32,
    price: i32,
}

type PositionFn = unsafe extern "system" fn(*const u8, *mut Quote, u8) -> *mut Quote;
static STATE: OnceLock<(PositionFn, MarketConfig)> = OnceLock::new();
static ENABLED: AtomicBool = AtomicBool::new(false);
static REPORTED: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn position_wrapper(positions: *const u8, quote: *mut Quote, natural: u8) -> *mut Quote {
    // STATE is published before the call can reach this wrapper.
    let &(original, cfg) = STATE.get().expect("market call installed without state");
    let result = unsafe { original(positions, quote, natural) };
    if ENABLED.load(Ordering::Acquire) && !hook::is_disabled() && natural == 1 && result == quote {
        unsafe { adjust_price(positions, quote, cfg) };
    }
    result
}

/// The verified caller owns the two stack locals and passes player+0x148 as `this`.
unsafe fn adjust_price(positions: *const u8, quote: *mut Quote, cfg: MarketConfig) {
    let addr = positions as usize;
    if !win32::is_range_readable(addr, PA + 2 - POSITIONS_THIS)
        || !win32::is_range_writable(quote as usize, size_of::<Quote>())
    {
        return;
    }
    let block = unsafe { positions.add(8).cast::<[u8; PLAYER_BLOCK_LEN]>().read() };
    if !is_valid_player_block(&block) {
        return;
    }
    let rating = |offset: usize| unsafe { positions.add(offset - POSITIONS_THIS).cast::<u16>().read_unaligned() };
    let local = unsafe { (*quote).price };
    let tuned = cfg.tune_base(local, rating(CURRENT_REP), rating(CA), rating(PA));
    if tuned != local {
        unsafe { (*quote).price = tuned };
        if !REPORTED.swap(true, Ordering::Relaxed) {
            logger::info(&format!(
                "Market value: first base price adjusted GBP {local} -> {tuned}"
            ));
        }
    }
}

pub(crate) fn install(base: usize, cache_path: &Path) -> Result<(), String> {
    let path = cache_path.with_file_name(MARKET_CFG_FILE_NAME);
    let Some(cfg) = MarketConfig::read(&path).map_err(|e| format!("{}: {e}", path.display()))? else {
        return Ok(());
    };
    if cfg.is_vanilla() {
        logger::info("Market value: vanilla, no hook installed");
        return Ok(());
    }
    win32::verify_fm2721_code(
        base,
        &[
            (
                0x016B5DF0,
                0x522,
                "c6f3f98423b3f5a21e2c4cf6091238027a86a89b6a9f9f216dabadb08c9fb2a3",
            ),
            (
                POSITION,
                0x3F1,
                "cfe86f3e324e4def6d454d745122c778ecb5c80edbcf24f201231224a975940b",
            ),
        ],
    )?;
    if hook::is_disabled() || win32::is_conflicting_module_loaded() {
        return Err("hook disabled or conflicting module loaded".into());
    }
    let original = unsafe { std::mem::transmute::<usize, PositionFn>(base + POSITION) };
    STATE
        .set((original, cfg))
        .map_err(|_| "market hook already initialized")?;
    let call = base + CALL;
    let stub = aging_hook::near_jump_stub(call, position_wrapper as *const () as usize)?;
    unsafe { redirect_call(call, stub) }?;
    ENABLED.store(true, Ordering::Release);
    logger::info(&format!(
        "Market value: installed, local {}%, CA/PA/reputation {}/{}/{}",
        cfg.country_pct, cfg.ca_weight, cfg.pa_weight, cfg.reputation_weight
    ));
    Ok(())
}

// The whole five-byte call fits in one aligned word. Compare the original instruction
// and both neighbours atomically so a concurrent change is never overwritten.
const ORIGINAL: [u8; 8] = [0xB0, 0x01, 0xE8, 0xC1, 0x22, 0xA5, 0xFE, 0x8B];
const _: () = {
    let rel = i32::from_le_bytes([ORIGINAL[3], ORIGINAL[4], ORIGINAL[5], ORIGINAL[6]]);
    assert!(CALL % 8 == 2 && (CALL + 5).wrapping_add_signed(rel as isize) == POSITION);
};

fn replace_displacement(slot: &AtomicU64, rel: i32) -> Result<(), String> {
    let mut replacement = ORIGINAL;
    replacement[3..7].copy_from_slice(&rel.to_le_bytes());
    slot.compare_exchange(
        u64::from_le_bytes(ORIGINAL),
        u64::from_le_bytes(replacement),
        Ordering::AcqRel,
        Ordering::Acquire,
    )
    .map(|_| ())
    .map_err(|_| "market call already changed".into())
}

unsafe fn redirect_call(call: usize, stub: usize) -> Result<(), String> {
    use win32::{FlushInstructionCache, GetCurrentProcess, PAGE_EXECUTE_READWRITE, VirtualProtect};
    let rel = i32::try_from(stub as isize - (call + 5) as isize).map_err(|_| "stub too far")?;
    let ptr = (call - 2) as *mut u64;
    let mut old = 0;
    if unsafe { VirtualProtect(ptr.cast(), 8, PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
        return Err("cannot change market call protection".into());
    }
    let slot = unsafe { AtomicU64::from_ptr(ptr) };
    let changed = replace_displacement(slot, rel);
    let mut discard = 0;
    let restored = unsafe { VirtualProtect(ptr.cast(), 8, old, &mut discard) };
    let flushed = unsafe { FlushInstructionCache(GetCurrentProcess(), ptr.cast(), 8) };
    if restored == 0 || flushed == 0 {
        return Err("cannot restore protection or flush the market call".into());
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_callers_price_changes_for_a_valid_player() {
        let mut player = [0u8; 0x268];
        player[0x150..0x150 + PLAYER_BLOCK_LEN].fill(15);
        player[0x260..0x262].copy_from_slice(&6500u16.to_le_bytes());
        player[0x264..0x266].copy_from_slice(&120u16.to_le_bytes());
        player[0x266..0x268].copy_from_slice(&160u16.to_le_bytes());
        let before = player;
        let mut quote = Quote {
            position_mask: 0x800,
            price: 20_000_000,
        };
        let cfg = MarketConfig::default();
        unsafe { adjust_price(player.as_ptr().add(0x148), &mut quote, cfg) };
        assert_eq!(quote.price, cfg.tune_base(20_000_000, 6500, 120, 160));
        assert_eq!(quote.position_mask, 0x800);
        assert_eq!(player, before);
        player[0x150] = 255;
        quote.price = 20_000_000;
        unsafe { adjust_price(player.as_ptr().add(0x148), &mut quote, cfg) };
        assert_eq!(quote.price, 20_000_000);
    }

    #[test]
    fn call_replacement_preserves_neighbours_and_rejects_another_owner() {
        let word = AtomicU64::new(u64::from_le_bytes(ORIGINAL));
        replace_displacement(&word, 100).unwrap();
        let patched = word.load(Ordering::Relaxed).to_le_bytes();
        assert_eq!(&patched[..3], &ORIGINAL[..3]);
        assert_eq!(&patched[3..7], &100i32.to_le_bytes());
        assert_eq!(patched[7], ORIGINAL[7]);
        assert!(replace_displacement(&word, 200).is_err());
        assert_eq!(word.into_inner().to_le_bytes(), patched);
    }
}
