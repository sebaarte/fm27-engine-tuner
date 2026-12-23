use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use fm27_tuner_core::newgen::{
    DEPLOYED_NEWGEN_TEMPLATES_FILE, MAX_DEPLOYED_NEWGEN_BYTES, NEWGEN_ATTR_FIRST, NewgenRules, NewgenTemplate,
    PosCategory, parse_deployment, right_template_id, split_templates, vanilla_templates,
};
use sha2::{Digest, Sha256};

use crate::{hook, logger, memory};

mod atypical;
mod feet;

const VTABLE: usize = 0x050A81D8;
const LOCATOR: usize = 0x050A8320;
const WRAPPER: usize = 0x03204750;
const DLL_SHA: &str = "56f41570fc37ef339e31fa95646b5247c1c3d7fe2aea69f701a43d17783eb0e5";
const ATTR_FIRST: usize = NEWGEN_ATTR_FIRST as usize;
const PLAYER_BLOCK: usize = 0x150;

type Generate = unsafe extern "system" fn(*const c_void, u8, *mut c_void, *mut f32, *mut u8, *mut u64) -> u8;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Record {
    role: u64,
    weight: u32,
    region: i32,
    mults: [f32; 69],
    category: u8,
    size: u8,
}

#[repr(C)]
struct SelectorInput {
    vtable: usize,
    reserved: [usize; 17],
    begin: *const *const Record,
    end: *const *const Record,
    capacity_end: *const *const Record,
}

const _: () = {
    assert!(std::mem::offset_of!(SelectorInput, begin) == 0x90);
    assert!(std::mem::offset_of!(Record, mults) == 0x10);
    assert!(std::mem::offset_of!(Record, category) == 0x124);
    assert!(std::mem::size_of::<Record>() == 0x128);
};

struct Config {
    original: Generate,
    vtable: usize,
    atypical: Option<atypical::Profiles>,
    vanilla: Vec<NewgenTemplate>,
    desired: Vec<NewgenTemplate>,
    cached: Mutex<Option<(Source, Option<Arc<Table>>)>>,
}

struct Table {
    records: Vec<(Record, PosCategory)>,
    sided: bool,
}

fn primary_position(block: &[u8]) -> Option<PosCategory> {
    let mut primary = None;
    for (pos, slot) in PosCategory::POSITIONS {
        match block[slot] {
            0..=19 => {}
            20 if primary.is_none() => primary = Some(pos),
            _ => return None,
        }
    }
    primary
}

impl Table {
    fn new(records: Box<[Record]>, desired: &[NewgenTemplate]) -> Self {
        let records: Vec<_> = records
            .into_vec()
            .into_iter()
            .zip(desired.iter().map(|t| t.category))
            .filter(|(r, _)| r.weight != 0)
            .collect();
        let sided = records.iter().any(|(_, c)| *c != c.native());
        Self { records, sided }
    }

    fn entries(&self, positions: &[u8; ATTR_FIRST]) -> Result<Vec<*const Record>, &'static str> {
        // The selector sees one category even when the opposite flank is secondary.
        // Keep only the stronger side of each pair, including secondary categories.
        let mut sides = [None; PosCategory::ALL.len()];
        if self.sided {
            for (pos, slot) in PosCategory::POSITIONS {
                let rating = positions[slot];
                if rating > 20 {
                    return Err("invalid newgen position rating");
                }
                if rating < 15 || pos.native().sides().is_none() {
                    continue;
                }
                let chosen = &mut sides[pos.index() as usize];
                match *chosen {
                    Some((_, previous)) if previous == rating => return Err("ambiguous newgen flank"),
                    Some((_, previous)) if previous > rating => {}
                    _ => *chosen = Some((pos, rating)),
                }
            }
        }
        Ok(self
            .records
            .iter()
            .filter(|(r, pos)| {
                *pos == pos.native() || sides[r.category as usize].is_some_and(|(p, _)| p == *pos)
            })
            .map(|(r, _)| std::ptr::from_ref(r))
            .collect())
    }

    unsafe fn generate(
        &self,
        wrapper: Generate,
        vtable: usize,
        group: u8,
        player: *mut c_void,
        mults: *mut f32,
        matched: *mut u8,
        role: *mut u64,
    ) -> Result<u8, &'static str> {
        let mut positions = [0; ATTR_FIRST];
        if self.sided {
            let block = player.cast::<u8>().wrapping_add(PLAYER_BLOCK);
            if !memory::is_range_readable(block as usize, ATTR_FIRST) {
                return Err("unreadable newgen positions");
            }
            positions = unsafe { block.cast::<[u8; ATTR_FIRST]>().read() };
        }
        let entries = self.entries(&positions)?;
        let begin = entries.as_ptr();
        let end = begin.wrapping_add(entries.len());
        // The verified wrapper and its recursive selector read only begin/end from `this`.
        let input = SelectorInput {
            vtable,
            reserved: [0; 17],
            begin,
            end,
            capacity_end: end,
        };
        Ok(unsafe {
            wrapper(
                std::ptr::from_ref(&input).cast(),
                group,
                player,
                mults,
                matched,
                role,
            )
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Source {
    receiver: usize,
    bounds: [usize; 3],
}

static CONFIG: OnceLock<Config> = OnceLock::new();
static ENABLED: AtomicBool = AtomicBool::new(false);

pub(crate) fn install(base: usize, cache_path: &Path) -> Result<(), String> {
    let path = cache_path.with_file_name(DEPLOYED_NEWGEN_TEMPLATES_FILE);
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut text = String::new();
    file.take(MAX_DEPLOYED_NEWGEN_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let (desired, rules) = parse_deployment(&text)?;
    let vanilla = vanilla_templates();
    let custom_templates = !matches_baseline(&desired, &vanilla);
    let atypical = rules.elite_atypical;
    let use_selector = custom_templates || atypical;
    let custom_rules = rules.has_finalizer_rules();
    if !use_selector && !custom_rules {
        logger::info("Newgens: deployed settings match vanilla; no hook installed");
        return Ok(());
    }
    let dll = memory::module_path_for_address(base).ok_or("cannot identify the loaded game_plugin.dll")?;
    let mut dll = File::open(dll).map_err(|e| format!("cannot open game_plugin.dll: {e}"))?;
    let mut hash = Sha256::new();
    std::io::copy(&mut dll, &mut hash).map_err(|e| format!("cannot hash game_plugin.dll: {e}"))?;
    if format!("{:x}", hash.finalize()) != DLL_SHA {
        return Err("unsupported game_plugin.dll; expected FM27 27.2.1 Windows x64".into());
    }
    let vtable = base + VTABLE;
    let slot = vtable + 4 * size_of::<usize>();
    let original = base + WRAPPER;
    if use_selector {
        verify_code(
            base,
            WRAPPER,
            714,
            "ce0785df8c0ff042b7f2267f417fb125559ec897f6d59236e9ba467ab0aa99d0",
        )?;
        verify_code(
            base,
            0x031FA460,
            2441,
            "b5b377a760fd72b055b1e9b2ab343ce30b4aa7d2f2edacab0fd47050a53d2a19",
        )?;
        if !memory::is_range_readable(vtable - 8, 48)
            || unsafe { ((vtable - 8) as *const usize).read() } != base + LOCATOR
            || unsafe { (slot as *const usize).read() } != original
        {
            return Err("Newgens secondary vtable does not match the verified build".into());
        }
        // Atypical profiles alone must not introduce the editor's sided filters.
        let desired = if custom_templates {
            desired
        } else {
            vanilla.clone()
        };
        CONFIG
            .set(Config {
                original: unsafe { std::mem::transmute::<usize, Generate>(original) },
                vtable,
                atypical: atypical.then(atypical::Profiles::new).transpose()?,
                vanilla,
                desired,
                cached: Mutex::new(None),
            })
            .map_err(|_| "Newgens hook already initialized")?;
    }
    // Both wrappers stay in passthrough until all requested hooks are ready.
    if custom_rules {
        feet::install(base, rules)?;
    }
    if use_selector {
        unsafe {
            hook::patch::install_exclusive_vtable_slot(
                slot,
                original,
                generate as *const () as usize,
                &ENABLED,
            )
        }?;
    } else {
        ENABLED.store(true, Ordering::Release);
    }
    logger::info(&format!(
        "Newgens: hooks loaded (templates={custom_templates}, atypical={atypical}, finalizer rules={custom_rules})"
    ));
    Ok(())
}

fn matches_baseline(desired: &[NewgenTemplate], vanilla: &[NewgenTemplate]) -> bool {
    let split;
    let baseline = if desired.len() == vanilla.len() {
        vanilla
    } else {
        split = split_templates(vanilla.to_vec());
        &split
    };
    desired.len() == baseline.len()
        && desired.iter().zip(baseline).all(|(d, v)| {
            (
                d.role.as_str(),
                d.weight,
                d.region,
                d.category,
                d.size_class,
                d.mults,
            ) == (
                v.role.as_str(),
                v.weight,
                v.region,
                v.category,
                v.size_class,
                v.mults,
            )
        })
}

fn verify_code(base: usize, rva: usize, len: usize, expected: &str) -> Result<(), String> {
    let addr = base + rva;
    if !memory::is_range_readable(addr, len) || !memory::is_address_executable(addr) {
        return Err(format!("Newgens code at RVA {rva:#x} is not readable/executable"));
    }
    let bytes = unsafe { std::slice::from_raw_parts(addr as *const u8, len) };
    if format!("{:x}", Sha256::digest(bytes)) != expected {
        return Err(format!(
            "Newgens code at RVA {rva:#x} differs from the verified build"
        ));
    }
    Ok(())
}

fn build_records(
    vanilla: &[NewgenTemplate],
    live: &[Record],
    desired: &[NewgenTemplate],
) -> Result<Box<[Record]>, String> {
    if vanilla.len() != live.len() {
        return Err("unexpected vanilla table length".into());
    }
    let mut roles = HashMap::new();
    let mut names = HashMap::new();
    let mut by_id = HashMap::new();
    for (v, r) in vanilla.iter().zip(live) {
        if r.role.count_ones() != 1
            || r.weight != v.weight
            || r.region != v.region
            || r.category != v.category.index()
            || r.size != v.size_class
            || !r.mults[..ATTR_FIRST].iter().all(|&x| x == 0.0)
            || !r.mults[ATTR_FIRST..]
                .iter()
                .zip(v.mults)
                .all(|(&a, b)| (a - b).abs() <= 0.0005001)
            || roles.insert(v.role.as_str(), r.role).is_some_and(|m| m != r.role)
            || names.insert(r.role, v.role.as_str()).is_some_and(|n| n != v.role)
        {
            return Err(format!(
                "live vanilla template #{} does not match reference data",
                v.id
            ));
        }
        by_id.insert(v.id, (v, r));
        if v.category.sides().is_some() {
            by_id.insert(right_template_id(v.id), (v, r));
        }
    }
    desired
        .iter()
        .map(|d| {
            let mut mults = [0.0; 69];
            for (i, m) in d.mults.into_iter().enumerate() {
                mults[ATTR_FIRST + i] = match by_id.get(&d.id) {
                    Some((v, r)) if v.mults[i] == m => r.mults[ATTR_FIRST + i],
                    _ => m,
                };
            }
            let role = *roles
                .get(d.role.as_str())
                .ok_or_else(|| format!("missing role {}", d.role))?;
            Ok(Record {
                role,
                weight: d.weight,
                region: d.region,
                mults,
                category: d.category.index(),
                size: d.size_class,
            })
        })
        .collect()
}

unsafe fn read_source(receiver: usize, count: usize) -> Result<Source, String> {
    let header = receiver + 0x90;
    if !memory::is_range_readable(header, 24) {
        return Err("vanilla vector header is unreadable".into());
    }
    let bounds @ [begin, end, cap] = unsafe { (header as *const [usize; 3]).read_unaligned() };
    if end.checked_sub(begin) != Some(count * 8) || cap < end || !memory::is_range_readable(begin, count * 8)
    {
        return Err("unexpected vanilla vector bounds".into());
    }
    Ok(Source { receiver, bounds })
}

unsafe fn read_vanilla(source: Source, count: usize) -> Result<Vec<Record>, String> {
    let [begin, ..] = source.bounds;
    let mut seen = HashSet::new();
    let mut live = Vec::with_capacity(count);
    for i in 0..count {
        let ptr = unsafe { ((begin + i * 8) as *const usize).read_unaligned() };
        if !seen.insert(ptr) || !memory::is_range_readable(ptr, 0x126) {
            return Err(format!("invalid vanilla record at index {i}"));
        }
        live.push(Record {
            role: unsafe { (ptr as *const u64).read_unaligned() },
            weight: unsafe { ((ptr + 8) as *const u32).read_unaligned() },
            region: unsafe { ((ptr + 12) as *const i32).read_unaligned() },
            mults: unsafe { ((ptr + 16) as *const [f32; 69]).read_unaligned() },
            category: unsafe { ((ptr + 0x124) as *const u8).read() },
            size: unsafe { ((ptr + 0x125) as *const u8).read() },
        });
    }
    if unsafe { read_source(source.receiver, count) }? != source {
        return Err("vanilla vector changed during validation".into());
    }
    Ok(live)
}

impl Config {
    unsafe fn records(&self, receiver: usize) -> Result<Option<Arc<Table>>, String> {
        let count = self.vanilla.len();
        let source = unsafe { read_source(receiver, count) }?;
        let mut cached = self.cached.lock().map_err(|_| "Newgens cache lock poisoned")?;
        if let Some((previous, records)) = &*cached
            && *previous == source
        {
            return Ok(records.clone());
        }
        let result = unsafe { read_vanilla(source, count) }
            .and_then(|live| build_records(&self.vanilla, &live, &self.desired))
            .map(|records| Arc::new(Table::new(records, &self.desired)));
        *cached = Some((source, result.as_ref().ok().cloned()));
        if let Ok(records) = &result {
            logger::info(&format!(
                "Newgens: applying {} deployed templates",
                records.records.len()
            ));
        }
        result.map(Some)
    }
}

unsafe extern "system" fn generate(
    receiver: *const c_void,
    group: u8,
    player: *mut c_void,
    mults: *mut f32,
    matched: *mut u8,
    role: *mut u64,
) -> u8 {
    // CONFIG is published before the slot can point here.
    let cfg = CONFIG.get().expect("published Newgens hook configuration");
    if ENABLED.load(Ordering::Acquire) && !hook::is_disabled() {
        if !memory::is_range_readable(receiver as usize, 8)
            || unsafe { receiver.cast::<usize>().read_unaligned() } != cfg.vtable
        {
            report_rejected("unexpected regeneration manager");
            return unsafe { (cfg.original)(receiver, group, player, mults, matched, role) };
        }
        match unsafe { cfg.records(receiver as usize) } {
            Ok(Some(records)) => {
                match unsafe {
                    records.generate(cfg.original, cfg.vtable, group, player, mults, matched, role)
                } {
                    Ok(result) => {
                        if result == 1 && let Some(profiles) = &cfg.atypical && !hook::is_disabled() {
                            // The selector has already consumed FM's draw. Never retry it here.
                            unsafe { profiles.apply(player, mults, &mut fastrand::Rng::new()) };
                        }
                        return result;
                    }
                    Err(reason) => report_rejected(reason),
                }
            }
            Ok(None) => {}
            Err(e) => report_rejected(&e),
        }
    }
    unsafe { (cfg.original)(receiver, group, player, mults, matched, role) }
}

fn report_rejected(reason: &str) {
    static LAST: Mutex<Option<String>> = Mutex::new(None);
    if let Ok(mut last) = LAST.lock()
        && last.as_deref() != Some(reason)
    {
        logger::warn(&format!("Newgens: keeping vanilla generation: {reason}"));
        *last = Some(reason.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn native_baseline(vanilla: &[NewgenTemplate]) -> Vec<Record> {
        let mut role_bits = HashMap::new();
        vanilla
            .iter()
            .map(|v| {
                let next = 1 << role_bits.len();
                let mut mults = [0.0; 69];
                mults[ATTR_FIRST..].copy_from_slice(&v.mults);
                Record {
                    role: *role_bits.entry(&v.role).or_insert(next),
                    weight: v.weight,
                    region: v.region,
                    mults,
                    category: v.category.index(),
                    size: v.size_class,
                }
            })
            .collect()
    }

    #[test]
    fn newgen_replacement_preserves_precision_and_accepts_added_removed_and_edited_rows() {
        let vanilla = vanilla_templates();
        let mut live = native_baseline(&vanilla);
        live[0].mults[ATTR_FIRST] += 0.0004;
        let mut desired = vec![vanilla[0].clone(), vanilla[1].clone()];
        desired[0].weight = 500;
        desired[0].mults[1] = 2.0;
        desired[1].id = 9999;
        let records = build_records(&vanilla, &live, &desired).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].weight, 500);
        assert_eq!(records[0].mults[ATTR_FIRST], live[0].mults[ATTR_FIRST]);
        assert_eq!(records[0].mults[ATTR_FIRST + 1], 2.0);
        assert_eq!(records[1].role, live[1].role);
    }

    #[test]
    fn newgen_split_uses_one_side_per_category_with_native_ids_and_precision() {
        let vanilla = vanilla_templates();
        let mut live = native_baseline(&vanilla);
        let split = split_templates(vanilla.clone());
        assert!(matches_baseline(&vanilla, &vanilla));
        assert!(matches_baseline(&split, &vanilla));
        let mut desired = Vec::new();
        for (i, cat) in [PosCategory::FullBack, PosCategory::Wing, PosCategory::WingBack]
            .into_iter()
            .enumerate()
        {
            let row = vanilla.iter().find(|t| t.category == cat).unwrap();
            live[row.id as usize].mults[ATTR_FIRST] += 0.0004;
            for (j, mut t) in split_templates(vec![row.clone()]).into_iter().enumerate() {
                t.weight = (2 * i + j + 1) as u32;
                desired.push(t);
            }
        }
        let records = build_records(&vanilla, &live, &desired).unwrap();
        for pair in records.chunks_exact(2) {
            assert_eq!(pair[0].mults, pair[1].mults);
        }
        let table = Table::new(records, &desired);
        let mut positions = [0; ATTR_FIRST];
        positions[2] = 15;
        positions[9] = 19;
        positions[11] = 20;
        positions[14] = 17;
        let selected = |pos: &[u8; ATTR_FIRST]| {
            table
                .entries(pos)
                .unwrap()
                .into_iter()
                .map(|r| unsafe { ((*r).category, (*r).weight) })
                .collect::<Vec<_>>()
        };
        assert_eq!(selected(&positions), [(1, 1), (7, 4), (9, 6)]);
        positions.swap(2, 4);
        positions.swap(9, 11);
        positions.swap(13, 14);
        assert_eq!(selected(&positions), [(1, 2), (7, 3), (9, 5)]);
        positions[11] = 20;
        assert!(table.entries(&positions).is_err());
    }

    #[test]
    fn newgen_rejects_unrecognized_live_tables() {
        let vanilla = vanilla_templates();
        let mut live = native_baseline(&vanilla);
        live[100].weight += 1;
        assert!(
            build_records(&vanilla, &live, &vanilla)
                .unwrap_err()
                .contains("#100")
        );
    }

    #[test]
    fn newgen_wrapper_receives_only_positive_weight_rows_in_original_order() {
        unsafe extern "system" fn inspect(
            receiver: *const c_void,
            group: u8,
            _: *mut c_void,
            _: *mut f32,
            _: *mut u8,
            output: *mut u64,
        ) -> u8 {
            let input = unsafe { &*receiver.cast::<SelectorInput>() };
            let len = unsafe { input.end.offset_from(input.begin) } as usize;
            let entries = unsafe { std::slice::from_raw_parts(input.begin, len) };
            let weights = entries
                .iter()
                .fold(0, |acc, &ptr| acc * 10 + u64::from(unsafe { (*ptr).weight }));
            unsafe { output.write(weights) };
            group
        }
        let vanilla = vanilla_templates();
        let mut records = native_baseline(&vanilla[..4]);
        for (record, weight) in records.iter_mut().zip([0, 2, 0, 5]) {
            record.weight = weight;
        }
        let table = Table::new(records.into_boxed_slice(), &vanilla[..4]);
        let mut output = 0;
        let result = unsafe {
            table.generate(
                inspect,
                0,
                7,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut output,
            )
        };
        assert_eq!((result.unwrap(), output), (7, 25));
    }
}
