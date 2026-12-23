//! Physical decline tuning (`aging.cfg`).
//!
//! FM27's daily progression handler (`PERSON_PROGRESSION_MANAGER` message handler) walks every
//! person and, unless the "freeze attributes" bit (`0x20` at `[person + vbase + 0x10A]`) is set,
//! calls the per-person progression routine through a direct `call rel32`. Retargeting that one
//! call through a near stub lets the wrapper diff the player's persistent block (15 positions +
//! 54 attributes at `person - 0x130`, FM 27.2) and rescale the physical losses the game applied.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use fm27_tuner_core::aging::{AGING_CFG_FILE_NAME, AgingConfig, PLAYER_BLOCK_LEN, is_valid_player_block};

use crate::logger;

/// Distance from the object the progression routine receives to its 69-byte player block.
/// Verified on FM 27.2 against 8,270 live players (0 of 45,018 staff objects pass the guard).
pub const BLOCK_BEFORE_PERSON: usize = 0x130;

/// `mov rax,[rbx]; movsxd rax,[rax+8]; test byte [rbx+rax+0x10A],0x20; jne ..;
/// cmp word [rbp+..],0; sete dl; mov rcx,rbx; call rel32`. `None` = wildcard.
const CALL_SITE_SIGNATURE: [Option<u8>; 37] = {
    const fn b(v: u8) -> Option<u8> { Some(v) }
    const W: Option<u8> = None;
    [
        b(0x48), b(0x8B), b(0x03), b(0x48), b(0x63), b(0x40), b(0x08),
        b(0xF6), b(0x84), b(0x03), b(0x0A), b(0x01), b(0x00), b(0x00), b(0x20),
        b(0x0F), b(0x85), W, W, W, W,
        b(0x66), b(0x83), b(0x7D), W, b(0x00),
        b(0x0F), b(0x94), b(0xC2),
        b(0x48), b(0x89), b(0xD9),
        b(0xE8), W, W, W, W,
    ]
};
const CALL_OFFSET_IN_SIGNATURE: usize = 32;
const MAX_LOGGED_ADJUSTMENTS: u64 = 25;

static PACKED_CFG: AtomicU32 = AtomicU32::new(AgingConfig::VANILLA.pack());
static CFG_PATH: OnceLock<PathBuf> = OnceLock::new();
static CFG_MTIME: Mutex<Option<Option<SystemTime>>> = Mutex::new(None);
static ORIG_PROGRESSION: AtomicUsize = AtomicUsize::new(0);
static PLAYERS_ADJUSTED: AtomicU64 = AtomicU64::new(0);
static RNG_STATE: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

pub fn current_config() -> AgingConfig {
    AgingConfig::unpack(PACKED_CFG.load(Ordering::Relaxed))
}

pub fn players_adjusted() -> u64 {
    PLAYERS_ADJUSTED.load(Ordering::Relaxed)
}

pub fn is_installed() -> bool {
    ORIG_PROGRESSION.load(Ordering::Acquire) != 0
}

/// Reads the sibling `aging.cfg` once; [`poll_config`] keeps it hot-reloaded.
pub fn init_config(levers_path: &Path) {
    let _ = CFG_PATH.set(levers_path.with_file_name(AGING_CFG_FILE_NAME));
    poll_config();
}

pub fn poll_config() {
    let Some(path) = CFG_PATH.get() else { return };
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let Ok(mut seen) = CFG_MTIME.lock() else { return };
    if seen.as_ref() == Some(&mtime) {
        return;
    }
    *seen = Some(mtime);
    let next = match std::fs::read_to_string(path) {
        Err(_) => AgingConfig::default(),
        Ok(text) => match AgingConfig::parse(&text) {
            Ok(cfg) => cfg,
            Err(e) => {
                logger::warn(&format!("{} ignored ({e}) — physical decline stays vanilla", path.display()));
                AgingConfig::default()
            }
        },
    };
    let prev = PACKED_CFG.swap(next.pack(), Ordering::Relaxed);
    if prev != next.pack() || mtime.is_some() {
        logger::info(&format!(
            "Physical decline: {}% of the game's losses, Natural Fitness influence {}%, attribute level influence {}%{}",
            next.decline_pct,
            next.nf_influence_pct,
            next.attribute_influence_pct,
            if next.is_vanilla() { " (vanilla)" } else { "" }
        ));
    }
}

/// Offsets of the `call rel32` inside every match of the call-site signature.
pub fn find_progression_calls(code: &[u8]) -> Vec<usize> {
    let n = CALL_SITE_SIGNATURE.len();
    if code.len() < n {
        return Vec::new();
    }
    (0..=code.len() - n)
        .filter(|&i| {
            code[i + 7] == 0xF6
                && CALL_SITE_SIGNATURE.iter().zip(&code[i..i + n]).all(|(s, &v)| s.is_none_or(|s| s == v))
        })
        .map(|i| i + CALL_OFFSET_IN_SIGNATURE)
        .collect()
}

fn next_unit() -> f64 {
    let mut x = RNG_STATE.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    RNG_STATE.store(x, Ordering::Relaxed);
    (x >> 11) as f64 / (1u64 << 53) as f64
}

type ProgressionFn = unsafe extern "system" fn(person: *mut u8, flag: u8) -> usize;

#[cfg(windows)]
fn read_block(person: *mut u8) -> Option<[u8; PLAYER_BLOCK_LEN]> {
    let addr = (person as usize).checked_sub(BLOCK_BEFORE_PERSON)?;
    if !crate::win32::is_range_readable(addr, PLAYER_BLOCK_LEN) {
        return None;
    }
    let block = unsafe { std::ptr::read_unaligned(addr as *const [u8; PLAYER_BLOCK_LEN]) };
    is_valid_player_block(&block).then_some(block)
}

#[cfg(windows)]
fn rescale_losses(person: *mut u8, before: &[u8; PLAYER_BLOCK_LEN], cfg: AgingConfig) {
    let Some(game_after) = read_block(person) else { return };
    let mut tuned = game_after;
    if cfg.apply_to_block(before, &mut tuned, next_unit) == 0 {
        return;
    }
    let addr = person as usize - BLOCK_BEFORE_PERSON;
    if !crate::win32::is_range_writable(addr, PLAYER_BLOCK_LEN) {
        return;
    }
    for (i, (&g, &t)) in game_after.iter().zip(&tuned).enumerate() {
        if g != t {
            unsafe { *((addr + i) as *mut u8) = t };
        }
    }
    let n = PLAYERS_ADJUSTED.fetch_add(1, Ordering::Relaxed) + 1;
    if n <= MAX_LOGGED_ADJUSTMENTS {
        let names = ["Acc", "Str", "Sta", "Pac", "Jum", "Bal", "Agi", "NF"];
        let detail: Vec<String> = fm27_tuner_core::aging::PHYSICAL_ATTR_INDICES
            .iter()
            .zip(names)
            .filter_map(|(&idx, name)| {
                let at = fm27_tuner_core::aging::PLAYER_BLOCK_POSITIONS + idx;
                (game_after[at] < before[at]).then(|| format!("{name} {}->{} (game {})", before[at], tuned[at], game_after[at]))
            })
            .collect();
        logger::info(&format!(
            "Physical decline rescaled for person {person:p} (NF {}): {}",
            before[fm27_tuner_core::aging::PLAYER_BLOCK_POSITIONS + fm27_tuner_core::aging::NATURAL_FITNESS_INDEX],
            detail.join(", ")
        ));
    }
}

#[cfg(windows)]
unsafe extern "system" fn progression_wrapper(person: *mut u8, flag: u8) -> usize {
    let orig: ProgressionFn = unsafe { std::mem::transmute(ORIG_PROGRESSION.load(Ordering::Acquire)) };
    let cfg = current_config();
    if cfg.is_vanilla() || crate::hook::is_disabled() {
        return unsafe { orig(person, flag) };
    }
    let before = std::panic::catch_unwind(|| read_block(person)).ok().flatten();
    let ret = unsafe { orig(person, flag) };
    if let Some(before) = before {
        let _ = std::panic::catch_unwind(|| rescale_losses(person, &before, cfg));
    }
    ret
}

#[cfg(windows)]
fn executable_sections(base: usize) -> Vec<(usize, usize)> {
    let rd32 = |a: usize| unsafe { std::ptr::read_unaligned(a as *const u32) } as usize;
    let rd16 = |a: usize| unsafe { std::ptr::read_unaligned(a as *const u16) } as usize;
    if !crate::win32::is_range_readable(base, 0x400) || rd16(base) != 0x5A4D {
        return Vec::new();
    }
    let nt = base + rd32(base + 0x3C);
    if !crate::win32::is_range_readable(nt, 0x108) || rd32(nt) != 0x4550 {
        return Vec::new();
    }
    let count = rd16(nt + 6);
    let table = nt + 24 + rd16(nt + 20);
    if count == 0 || count > 256 || !crate::win32::is_range_readable(table, count * 40) {
        return Vec::new();
    }
    (0..count)
        .map(|i| table + i * 40)
        .filter(|&sh| rd32(sh + 36) & 0x2000_0000 != 0)
        .flat_map(|sh| crate::win32::collect_readable_subranges(base + rd32(sh + 12), rd32(sh + 8)))
        .collect()
}

/// Reserves a page within ±2 GiB of `near` (a `call rel32` can only reach that far).
#[cfg(windows)]
fn alloc_near(near: usize) -> Option<usize> {
    use crate::win32::{MEM_COMMIT, MEM_FREE, MEM_RESERVE, MemoryBasicInformation, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualQuery};
    const GRAN: usize = 0x1_0000;
    const REACH: usize = 0x7FF0_0000;
    let lo = near.saturating_sub(REACH);
    let hi = near.saturating_add(REACH);
    let mut addr = lo.next_multiple_of(GRAN);
    while addr < hi {
        let mut mbi = MemoryBasicInformation::default();
        let ok = unsafe { VirtualQuery(addr as *const _, &mut mbi, size_of::<MemoryBasicInformation>()) };
        if ok == 0 || mbi.region_size == 0 {
            addr += GRAN;
            continue;
        }
        let region_end = mbi.base_address as usize + mbi.region_size;
        if mbi.state == MEM_FREE && region_end.saturating_sub(addr) >= GRAN {
            let p = unsafe { VirtualAlloc(addr as *mut _, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE) };
            if !p.is_null() {
                return Some(p as usize);
            }
        }
        addr = region_end.max(addr + GRAN).next_multiple_of(GRAN);
    }
    None
}

/// Builds a rel32-reachable `jmp [rip+0]; dq target` and seals the page as RX.
#[cfg(windows)]
pub(crate) fn near_jump_stub(call: usize, target: usize) -> Result<usize, String> {
    use crate::win32::{FlushInstructionCache, GetCurrentProcess, PAGE_EXECUTE_READ, VirtualFree, VirtualProtect};
    let stub = alloc_near(call).ok_or("no free page within ±2 GiB of the call")?;
    let mut code = [0xFFu8, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    code[6..].copy_from_slice(&target.to_le_bytes());
    let mut old = 0u32;
    unsafe {
        std::ptr::copy_nonoverlapping(code.as_ptr(), stub as *mut u8, code.len());
        if VirtualProtect(stub as *mut _, 0x1000, PAGE_EXECUTE_READ, &mut old) == 0
            || FlushInstructionCache(GetCurrentProcess(), stub as *const _, code.len()) == 0
        {
            VirtualFree(stub as *mut _, 0, 0x8000);
            return Err("could not prepare executable jump stub".into());
        }
    }
    Ok(stub)
}

/// Locates the unique call site in `game_plugin` and retargets it to [`progression_wrapper`].
///
/// # Safety
/// `module_base` must be the mapped `game_plugin.dll` image.
#[cfg(windows)]
pub unsafe fn install(module_base: usize) -> Result<(), String> {
    use crate::win32::{FlushInstructionCache, GetCurrentProcess, PAGE_EXECUTE_READWRITE, VirtualProtect};
    let mut sites = Vec::new();
    for (start, len) in executable_sections(module_base) {
        let code = unsafe { std::slice::from_raw_parts(start as *const u8, len) };
        sites.extend(find_progression_calls(code).into_iter().map(|off| start + off));
    }
    let [call] = sites.as_slice() else {
        return Err(format!("progression call site not unique ({} matches)", sites.len()));
    };
    let call = *call;
    let rel = unsafe { std::ptr::read_unaligned((call + 1) as *const i32) };
    let orig = (call as isize + 5 + rel as isize) as usize;
    if !crate::win32::is_address_executable(orig) {
        return Err(format!("progression routine {orig:#x} is not executable"));
    }
    let stub = near_jump_stub(call, progression_wrapper as *const () as usize)?;
    let new_rel = i32::try_from(stub as isize - (call as isize + 5)).map_err(|_| "stub out of rel32 reach")?;
    let mut old = 0u32;

    ORIG_PROGRESSION.store(orig, Ordering::Release);
    if unsafe { VirtualProtect((call + 1) as *mut _, 4, PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
        ORIG_PROGRESSION.store(0, Ordering::Release);
        return Err("VirtualProtect failed on the progression call".into());
    }
    unsafe { std::ptr::write_unaligned((call + 1) as *mut i32, new_rel) };
    let mut discard = 0u32;
    unsafe {
        VirtualProtect((call + 1) as *mut _, 4, old, &mut discard);
        FlushInstructionCache(GetCurrentProcess(), (call + 1) as *const _, 4);
    }
    logger::info(&format!(
        "Physical decline hook installed (call rva={:#x}, routine rva={:#x})",
        call - module_base,
        orig - module_base
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes of FM 27.2's handler around the call (`0x1837C4B5F..`).
    const REAL_SITE: [u8; 37] = [
        0x48, 0x8B, 0x03, 0x48, 0x63, 0x40, 0x08, 0xF6, 0x84, 0x03, 0x0A, 0x01, 0x00, 0x00, 0x20, 0x0F, 0x85,
        0x71, 0xFD, 0xFF, 0xFF, 0x66, 0x83, 0x7D, 0x20, 0x00, 0x0F, 0x94, 0xC2, 0x48, 0x89, 0xD9, 0xE8, 0xCC,
        0x79, 0x01, 0x00,
    ];

    #[test]
    fn signature_finds_the_call_and_rejects_other_flag_bits() {
        let mut code = vec![0xCC; 64];
        code.extend_from_slice(&REAL_SITE);
        code.extend_from_slice(&[0xE9, 0, 0, 0, 0]);
        assert_eq!(find_progression_calls(&code), vec![64 + 32]);
        code[64 + 14] = 0x40;
        assert!(find_progression_calls(&code).is_empty());
        assert!(find_progression_calls(&REAL_SITE[..20]).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn near_stub_is_rel32_reachable_and_forwards_the_call() {
        unsafe extern "system" fn target(person: *mut u8, flag: u8) -> usize {
            person as usize + flag as usize
        }
        let here = target as *const () as usize;
        let stub = near_jump_stub(here, here).expect("near page");
        assert!(i32::try_from(stub as isize - here as isize).is_ok());
        let via: ProgressionFn = unsafe { std::mem::transmute(stub) };
        assert_eq!(unsafe { via(0x1000 as *mut u8, 7) }, 0x1007);
    }
}
