use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use fm27_tuner_core::newgen::{
    DEPLOYED_NEWGEN_TEMPLATES_FILE, MAX_DEPLOYED_NEWGEN_BYTES, NEWGEN_ATTR_FIRST, NewgenTemplate,
    parse_deployed_templates_csv, vanilla_templates,
};
use sha2::{Digest, Sha256};

use crate::{hook, logger, memory};

const VTABLE: usize = 0x050A81D8;
const LOCATOR: usize = 0x050A8320;
const WRAPPER: usize = 0x03204750;
const DLL_SHA: &str = "56f41570fc37ef339e31fa95646b5247c1c3d7fe2aea69f701a43d17783eb0e5";
const ATTR_FIRST: usize = NEWGEN_ATTR_FIRST as usize;

type Generate =
    unsafe extern "system" fn(*const c_void, u8, *mut c_void, *mut f32, *mut u8, *mut u64) -> u8;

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
    vanilla: Vec<NewgenTemplate>,
    desired: Vec<NewgenTemplate>,
    cached: Mutex<Option<(Source, Option<Arc<Table>>)>>,
}

struct Table {
    records: Box<[Record]>,
    active: usize,
}

impl Table {
    fn new(mut records: Box<[Record]>) -> Self {
        // Preserve draw order while removing zero-weight entries from the selector's range.
        let mut active = 0;
        for i in 0..records.len() {
            if records[i].weight != 0 {
                records.swap(active, i);
                active += 1;
            }
        }
        Self { records, active }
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
    ) -> u8 {
        let entries: Vec<_> = self.records[..self.active]
            .iter()
            .map(std::ptr::from_ref)
            .collect();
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
        unsafe {
            wrapper(
                std::ptr::from_ref(&input).cast(),
                group,
                player,
                mults,
                matched,
                role,
            )
        }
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
    let desired = parse_deployed_templates_csv(&text)?;
    let vanilla = vanilla_templates();
    if desired.len() == vanilla.len()
        && desired.iter().zip(&vanilla).all(|(d, v)| {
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
    {
        logger::info("Newgens: deployed templates match vanilla; no hook installed");
        return Ok(());
    }
    let dll = memory::module_path_for_address(base)
        .ok_or("cannot identify the loaded game_plugin.dll")?;
    let mut dll = File::open(dll).map_err(|e| format!("cannot open game_plugin.dll: {e}"))?;
    let mut hash = Sha256::new();
    std::io::copy(&mut dll, &mut hash).map_err(|e| format!("cannot hash game_plugin.dll: {e}"))?;
    if format!("{:x}", hash.finalize()) != DLL_SHA {
        return Err("unsupported game_plugin.dll; expected FM27 27.2.1 Windows x64".into());
    }
    for (rva, len, expected) in [
        (
            WRAPPER,
            714,
            "ce0785df8c0ff042b7f2267f417fb125559ec897f6d59236e9ba467ab0aa99d0",
        ),
        (
            0x031FA460,
            2441,
            "b5b377a760fd72b055b1e9b2ab343ce30b4aa7d2f2edacab0fd47050a53d2a19",
        ),
    ] {
        let addr = base + rva;
        if !memory::is_range_readable(addr, len) || !memory::is_address_executable(addr) {
            return Err(format!(
                "Newgens code at RVA {rva:#x} is not readable/executable"
            ));
        }
        let bytes = unsafe { std::slice::from_raw_parts(addr as *const u8, len) };
        if format!("{:x}", Sha256::digest(bytes)) != expected {
            return Err(format!(
                "Newgens code at RVA {rva:#x} differs from the verified build"
            ));
        }
    }
    let vtable = base + VTABLE;
    let slot = vtable + 4 * size_of::<usize>();
    if !memory::is_range_readable(vtable - 8, 48)
        || unsafe { ((vtable - 8) as *const usize).read() } != base + LOCATOR
    {
        return Err("Newgens secondary vtable does not match the verified build".into());
    }
    let original = base + WRAPPER;
    CONFIG
        .set(Config {
            original: unsafe { std::mem::transmute::<usize, Generate>(original) },
            vtable,
            vanilla,
            desired,
            cached: Mutex::new(None),
        })
        .map_err(|_| "Newgens hook already initialized")?;
    unsafe {
        hook::patch::install_exclusive_vtable_slot(
            slot,
            original,
            generate as *const () as usize,
            &ENABLED,
        )
    }?;
    logger::info("Newgens: hook loaded; waiting for a verified generation call");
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
            || r.category != v.category as u8
            || r.size != v.size_class
            || !r.mults[..ATTR_FIRST].iter().all(|&x| x == 0.0)
            || !r.mults[ATTR_FIRST..]
                .iter()
                .zip(v.mults)
                .all(|(&a, b)| (a - b).abs() <= 0.0005001)
            || roles
                .insert(v.role.as_str(), r.role)
                .is_some_and(|m| m != r.role)
            || names
                .insert(r.role, v.role.as_str())
                .is_some_and(|n| n != v.role)
        {
            return Err(format!(
                "live vanilla template #{} does not match reference data",
                v.id
            ));
        }
        by_id.insert(v.id, (v, r));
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
                category: d.category as u8,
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
    if end.checked_sub(begin) != Some(count * 8)
        || cap < end
        || !memory::is_range_readable(begin, count * 8)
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
        let mut cached = self
            .cached
            .lock()
            .map_err(|_| "Newgens cache lock poisoned")?;
        if let Some((previous, records)) = &*cached
            && *previous == source
        {
            return Ok(records.clone());
        }
        let result = unsafe { read_vanilla(source, count) }
            .and_then(|live| build_records(&self.vanilla, &live, &self.desired))
            .map(|records| Arc::new(Table::new(records)));
        *cached = Some((source, result.as_ref().ok().cloned()));
        if let Ok(records) = &result {
            logger::info(&format!(
                "Newgens: applying {} deployed templates",
                records.active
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
                return unsafe {
                    records.generate(
                        cfg.original,
                        cfg.vtable,
                        group,
                        player,
                        mults,
                        matched,
                        role,
                    )
                };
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
                    category: v.category as u8,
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
            let weights = entries.iter().fold(0, |acc, &ptr| {
                acc * 10 + u64::from(unsafe { (*ptr).weight })
            });
            unsafe { output.write(weights) };
            group
        }
        let vanilla = vanilla_templates();
        let mut records = native_baseline(&vanilla[..4]);
        for (record, weight) in records.iter_mut().zip([0, 2, 0, 5]) {
            record.weight = weight;
        }
        let table = Table::new(records.into_boxed_slice());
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
        assert_eq!((result, output), (7, 25));
    }
}
