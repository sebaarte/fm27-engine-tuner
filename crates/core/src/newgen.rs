//! FM27 newgen generation data: the role template table read from `REGENERATION_MANAGER`
//! (see `docs/newgen-mechanism.fr.md`) and the probability constants of the generator.
//!
//! Everything here is pure data + math so the GUI can edit, diff, persist and preview it.

use std::collections::BTreeMap;

pub mod elite;

/// First attribute slot of the 69-byte generation block (`15..=68`).
pub const NEWGEN_ATTR_FIRST: i32 = 15;
/// Number of attribute multipliers per template (`15..=68`).
pub const NEWGEN_ATTR_COUNT: usize = 54;
/// Hard bounds accepted for a multiplier and a weight.
pub const MULT_MIN: f32 = 0.0;
pub const MULT_MAX: f32 = 3.0;
pub const WEIGHT_MAX: u32 = 100_000;

/// Vanilla FM27 27.2.1 template table exported from the running game (1 172 entries).
pub const VANILLA_TEMPLATES_CSV: &str = include_str!("../data/newgen_templates_fm27_27_2_1.csv");
pub const DEPLOYED_NEWGEN_TEMPLATES_FILE: &str = "newgen_templates.csv";
pub const MAX_DEPLOYED_NEWGEN_TEMPLATES: usize = 4096;
pub const MAX_DEPLOYED_NEWGEN_BYTES: u64 = 4 * 1024 * 1024;

/// The first ten categories are native. Sided entries must be folded with `index()`
/// before writing the category byte at template `+0x124`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PosCategory {
    Gk = 0,
    FullBack = 1,
    CentreBack = 2,
    DefMid = 3,
    CentralMid = 4,
    WideMid = 5,
    AttMid = 6,
    Wing = 7,
    Striker = 8,
    WingBack = 9,
    Dl,
    Dr,
    Aml,
    Amr,
    Wbl,
    Wbr,
    Ml,
    Mr,
}

impl PosCategory {
    pub const ALL: [Self; 10] = [
        Self::Gk,
        Self::FullBack,
        Self::CentreBack,
        Self::DefMid,
        Self::CentralMid,
        Self::WideMid,
        Self::AttMid,
        Self::Wing,
        Self::Striker,
        Self::WingBack,
    ];

    pub const EDITABLE: [Self; 13] = [
        Self::Gk, Self::Dl, Self::CentreBack, Self::Dr, Self::Wbl, Self::Wbr,
        Self::DefMid, Self::CentralMid, Self::WideMid, Self::Aml, Self::AttMid, Self::Amr, Self::Striker,
    ];

    /// Primary position slots in the 69-byte generation block. Slot 1 is unused.
    pub const POSITIONS: [(Self, usize); 14] = [
        (Self::Gk, 0), (Self::Dl, 2), (Self::CentreBack, 3), (Self::Dr, 4),
        (Self::Wbl, 13), (Self::Wbr, 14), (Self::DefMid, 5),
        (Self::Ml, 6), (Self::CentralMid, 7), (Self::Mr, 8),
        (Self::Aml, 9), (Self::AttMid, 10), (Self::Amr, 11), (Self::Striker, 12),
    ];

    pub fn native(self) -> Self {
        match self {
            Self::Dl | Self::Dr => Self::FullBack,
            Self::Aml | Self::Amr => Self::Wing,
            Self::Wbl | Self::Wbr => Self::WingBack,
            Self::Ml | Self::Mr => Self::WideMid,
            other => other,
        }
    }

    pub fn sides(self) -> Option<[Self; 2]> {
        match self {
            Self::FullBack => Some([Self::Dl, Self::Dr]),
            Self::Wing => Some([Self::Aml, Self::Amr]),
            Self::WingBack => Some([Self::Wbl, Self::Wbr]),
            _ => None,
        }
    }

    /// Position codes used by the template CSV export.
    pub fn code(self) -> &'static str {
        match self {
            Self::Gk => "GK",
            Self::FullBack => "DL/DR",
            Self::CentreBack => "DC",
            Self::DefMid => "DM",
            Self::CentralMid => "MC",
            Self::WideMid => "ML/MR",
            Self::AttMid => "AMC",
            Self::Wing => "AML/AMR",
            Self::Striker => "ST",
            Self::WingBack => "WBL/WBR",
            Self::Dl => "DL",
            Self::Dr => "DR",
            Self::Aml => "AML",
            Self::Amr => "AMR",
            Self::Wbl => "WBL",
            Self::Wbr => "WBR",
            Self::Ml => "ML",
            Self::Mr => "MR",
        }
    }

    pub fn index(self) -> u8 {
        self.native() as u8
    }

    pub fn from_index(i: u8) -> Option<Self> {
        Self::ALL.get(i as usize).copied()
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let t = raw.trim();
        if let Ok(i) = t.parse::<u8>() {
            return Self::from_index(i);
        }
        Self::ALL.into_iter().chain(Self::EDITABLE).find(|c| c.code().eq_ignore_ascii_case(t))
    }
}

/// Height class byte at template `+0x125` (men's thresholds 176 / 185 cm by default).
pub const SIZE_CLASSES: [u8; 3] = [0, 1, 2];

/// Dominant attribute group ids used by the youth-recruitment filter.
pub const DOMINANT_GROUPS: [u8; 8] = [1, 3, 4, 5, 6, 7, 8, 9];

/// Zone ids observed in the vanilla table (nations, then internal continents).
pub const KNOWN_REGIONS: [i32; 15] = [765, 769, 771, 776, 796, 133, 379, 2_000_169_621, 2_000_169_627, -1, -2, -3, -4, -5, -6];

/// One weighted role template of the newgen generator.
#[derive(Debug, Clone, PartialEq)]
pub struct NewgenTemplate {
    /// Stable id: the vanilla row index `n`, or a fresh id for user-added rows.
    pub id: u32,
    /// Role key as in the FM27 tactics catalog (`Winger`, `InsideForward`, ...).
    pub role: String,
    pub category: PosCategory,
    /// Nation id, or internal continent id `-1..=-6`.
    pub region: i32,
    pub size_class: u8,
    pub weight: u32,
    pub dominant_group: u8,
    /// Multiplier for attribute slot `15 + i`.
    pub mults: [f32; NEWGEN_ATTR_COUNT],
    /// User-chosen display name; `None` uses the generated archetype name.
    pub custom_name: Option<String>,
}

impl NewgenTemplate {
    pub fn mult(&self, attr_id: i32) -> Option<f32> {
        attr_slot(attr_id).map(|i| self.mults[i])
    }

    /// `true` when the game-relevant fields equal `other` (ignores id and name).
    pub fn same_data(&self, other: &Self) -> bool {
        self.role == other.role
            && self.category == other.category
            && self.region == other.region
            && self.size_class == other.size_class
            && self.weight == other.weight
            && self.dominant_group == other.dominant_group
            && self.mults.iter().zip(other.mults.iter()).all(|(a, b)| (a - b).abs() < 5e-4)
    }
}

/// Multiplier array index of an attribute id (`15..=68`).
pub fn attr_slot(attr_id: i32) -> Option<usize> {
    (NEWGEN_ATTR_FIRST..NEWGEN_ATTR_FIRST + NEWGEN_ATTR_COUNT as i32)
        .contains(&attr_id)
        .then(|| (attr_id - NEWGEN_ATTR_FIRST) as usize)
}

fn parse_num(raw: &str) -> Option<f64> {
    let t = raw.trim().replace(',', ".");
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Parses a `;`-separated template table (vanilla export or a tuner export).
///
/// Columns are matched by header name, so order is free; decimals may use `,` or `.`.
pub fn parse_templates_csv(text: &str) -> Result<Vec<NewgenTemplate>, String> {
    parse_templates(deployment_parts(text)?.1, false)
}

pub type FootRules = BTreeMap<PosCategory, u8>;

/// Only these generation settings, not the simulation constants, travel to FM.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewgenRules {
    pub left_foot_pct: FootRules,
    pub elite_weak_foot: bool,
    pub elite_both_wings: bool,
    pub elite_atypical: bool,
}

impl NewgenRules {
    pub fn is_empty(&self) -> bool {
        !self.elite_atypical && !self.has_finalizer_rules()
    }

    pub fn has_finalizer_rules(&self) -> bool {
        !self.left_foot_pct.is_empty() || self.elite_weak_foot || self.elite_both_wings
    }

    fn serialize(&self, prefix: &str) -> String {
        let mut out = String::new();
        if self.elite_weak_foot {
            out.push_str(&format!("{prefix}elite_weak_foot = 1\n"));
        }
        if self.elite_both_wings {
            out.push_str(&format!("{prefix}elite_both_wings = 1\n"));
        }
        if self.elite_atypical {
            out.push_str(&format!("{prefix}elite_atypical = 1\n"));
        }
        for (pos, pct) in &self.left_foot_pct {
            out.push_str(&format!("{prefix}left_foot_pct.{} = {pct}\n", pos.code()));
        }
        out
    }
}

fn foot_rule(key: &str, value: &str) -> Result<(PosCategory, u8), String> {
    let position = key.strip_prefix("left_foot_pct.")
        .and_then(|code| PosCategory::POSITIONS.iter().find(|(p, _)| p.code() == code))
        .map(|&(p, _)| p)
        .ok_or_else(|| format!("invalid preferred-foot position: {key}"))?;
    let pct = value.parse::<u8>().ok().filter(|&v| v <= 100)
        .ok_or_else(|| format!("invalid percentage for {key}: {value}"))?;
    Ok((position, pct))
}

/// Keep deployment atomic, including when a rule is removed or the table is empty.
pub fn serialize_deployment(templates: &[NewgenTemplate], rules: &NewgenRules, lang: crate::Lang) -> String {
    rules.serialize("# ") + &serialize_templates_csv(templates, lang)
}

fn deployment_parts(text: &str) -> Result<(NewgenRules, &str), String> {
    let mut csv = text.trim_start_matches('\u{feff}');
    let mut rules = NewgenRules::default();
    while let Some(rest) = csv.strip_prefix("# ") {
        let (line, next) = rest.split_once('\n').ok_or("missing Newgens template table")?;
        let (k, v) = line.split_once('=').ok_or("malformed Newgens rule")?;
        match (k.trim(), v.trim()) {
            ("elite_weak_foot", "1") if !rules.elite_weak_foot => rules.elite_weak_foot = true,
            ("elite_both_wings", "1") if !rules.elite_both_wings => rules.elite_both_wings = true,
            ("elite_atypical", "1") if !rules.elite_atypical => rules.elite_atypical = true,
            ("elite_weak_foot" | "elite_both_wings" | "elite_atypical", _) => return Err(format!("invalid or duplicate Newgens rule: {line}")),
            (key, value) => {
                let (pos, pct) = foot_rule(key, value)?;
                if rules.left_foot_pct.insert(pos, pct).is_some() {
                    return Err(format!("duplicate preferred-foot rule for {}", pos.code()));
                }
            }
        }
        csv = next;
    }
    Ok((rules, csv))
}

/// Rejects malformed deployment data instead of repairing IDs or clamping values.
pub fn parse_deployed_templates_csv(text: &str) -> Result<Vec<NewgenTemplate>, String> {
    parse_deployment(text).map(|(templates, _)| templates)
}

pub fn parse_deployment(text: &str) -> Result<(Vec<NewgenTemplate>, NewgenRules), String> {
    if text.len() as u64 > MAX_DEPLOYED_NEWGEN_BYTES {
        return Err("Newgens deployment exceeds the file size limit".into());
    }
    let (rules, csv) = deployment_parts(text)?;
    let templates = parse_templates(csv, true)?;
    let vanilla = vanilla_templates();
    for t in &templates {
        if !vanilla.iter().any(|v| v.category == t.category.native() && v.role == t.role) {
            return Err(format!("template #{}: unsupported role {} for {}", t.id, t.role, t.category.code()));
        }
    }
    Ok((templates, rules))
}

fn parse_templates(text: &str, strict: bool) -> Result<Vec<NewgenTemplate>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header: Vec<String> = lines
        .next()
        .ok_or_else(|| "empty file".to_owned())?
        .split(';')
        .map(|h| h.trim().to_owned())
        .collect();
    let col = |name: &str| header.iter().position(|h| h.eq_ignore_ascii_case(name));
    let need = |name: &str| col(name).ok_or_else(|| format!("missing column `{name}`"));
    let (c_role, c_cat, c_region, c_size, c_weight) =
        (need("role")?, need("categorie")?, need("region")?, need("classe_taille")?, need("poids")?);
    let c_group = col("groupe_dominant");
    let c_id = col("n");
    if strict && c_id.is_none() {
        return Err("missing column `n`".into());
    }
    let c_name = col("nom");
    let mut attr_cols = [usize::MAX; NEWGEN_ATTR_COUNT];
    for (idx, h) in header.iter().enumerate() {
        let Some((num, _)) = h.split_once('_') else { continue };
        if let Some(slot) = num.trim().parse::<i32>().ok().and_then(attr_slot) {
            if strict && attr_cols[slot] != usize::MAX {
                return Err(format!("duplicate multiplier column #{num}"));
            }
            attr_cols[slot] = idx;
        }
    }
    if let Some(missing) = attr_cols.iter().position(|&c| c == usize::MAX) {
        return Err(format!("missing multiplier column for attribute #{}", missing as i32 + NEWGEN_ATTR_FIRST));
    }
    let mut out = Vec::new();
    let mut next_id = 0u32;
    for (line_no, line) in lines.enumerate() {
        if strict && line_no >= MAX_DEPLOYED_NEWGEN_TEMPLATES {
            return Err(format!("Newgens deployment exceeds {MAX_DEPLOYED_NEWGEN_TEMPLATES} templates"));
        }
        let cells: Vec<&str> = line.split(';').collect();
        let row = line_no + 2;
        let cell = |i: usize| cells.get(i).copied().unwrap_or("").trim();
        let category = PosCategory::parse(cell(c_cat)).ok_or_else(|| format!("line {row}: unknown category `{}`", cell(c_cat)))?;
        let region = cell(c_region).parse::<i32>().map_err(|_| format!("line {row}: invalid region `{}`", cell(c_region)))?;
        let size_class = cell(c_size).parse::<u8>().ok().filter(|s| *s <= 2).ok_or_else(|| format!("line {row}: invalid size class"))?;
        let weight = parse_num(cell(c_weight)).filter(|w| *w >= 0.0).ok_or_else(|| format!("line {row}: invalid weight"))?;
        if strict && (weight > f64::from(WEIGHT_MAX) || weight.fract() != 0.0) {
            return Err(format!("line {row}: weight is not an integer in 0..={WEIGHT_MAX}"));
        }
        let role = cell(c_role);
        if role.is_empty() {
            return Err(format!("line {row}: empty role"));
        }
        let mut mults = [0f32; NEWGEN_ATTR_COUNT];
        for (slot, &c) in attr_cols.iter().enumerate() {
            let v = parse_num(cell(c)).ok_or_else(|| format!("line {row}: invalid multiplier #{}", slot as i32 + NEWGEN_ATTR_FIRST))?;
            if strict && !(f64::from(MULT_MIN)..=f64::from(MULT_MAX)).contains(&v) {
                return Err(format!("line {row}: multiplier #{} out of range", slot as i32 + NEWGEN_ATTR_FIRST));
            }
            mults[slot] = (v as f32).clamp(MULT_MIN, MULT_MAX);
        }
        let parsed_id = c_id.and_then(|c| cell(c).parse::<u32>().ok());
        if strict && parsed_id.is_none() {
            return Err(format!("line {row}: invalid template ID"));
        }
        let id = parsed_id.unwrap_or(next_id);
        next_id = next_id.max(id.saturating_add(1));
        out.push(NewgenTemplate {
            id,
            role: role.to_owned(),
            category,
            region,
            size_class,
            weight: (weight.round() as u64).min(WEIGHT_MAX as u64) as u32,
            dominant_group: c_group.and_then(|c| cell(c).parse::<u8>().ok()).unwrap_or(1),
            mults,
            custom_name: c_name.map(cell).filter(|n| !n.is_empty()).map(str::to_owned),
        });
    }
    let mut seen = std::collections::HashSet::new();
    let out_ids: std::collections::HashSet<_> = out.iter().map(|t| t.id).collect();
    let mut fresh = out.iter().map(|t| t.id).max().map_or(0, |m| m.wrapping_add(1));
    for t in &mut out {
        if !seen.insert(t.id) {
            if strict {
                return Err(format!("duplicate template ID #{}", t.id));
            }
            while out_ids.contains(&fresh) || seen.contains(&fresh) {
                fresh = fresh.wrapping_add(1);
            }
            t.id = fresh;
            seen.insert(fresh);
            fresh = fresh.wrapping_add(1);
        }
    }
    Ok(out)
}

/// Serializes templates with the vanilla column layout plus `nom` (custom names) and `nom_auto`.
pub fn serialize_templates_csv(templates: &[NewgenTemplate], lang: crate::Lang) -> String {
    let names = crate::newgen_names::archetype_names(templates, lang);
    let mut out = String::from("n;nom;nom_auto;role;categorie;region;region_nom;classe_taille;poids;groupe_dominant");
    for slot in 0..NEWGEN_ATTR_COUNT {
        let id = slot as i32 + NEWGEN_ATTR_FIRST;
        out.push_str(&format!(";{id}_{}", crate::attrs::attr_en(id)));
    }
    out.push('\n');
    let clean = |s: &str| s.replace([';', '\n', '\r'], " ");
    for (t, auto) in templates.iter().zip(names) {
        out.push_str(&format!(
            "{};{};{};{};{};{};{};{};{};{}",
            t.id,
            clean(t.custom_name.as_deref().unwrap_or("")),
            clean(&auto),
            clean(&t.role),
            t.category.code(),
            t.region,
            clean(&crate::newgen_names::region_name(t.region, crate::Lang::En)),
            t.size_class,
            t.weight,
            t.dominant_group
        ));
        for m in t.mults {
            out.push_str(&format!(";{m:.3}"));
        }
        out.push('\n');
    }
    out
}

/// Parses the embedded vanilla table.
pub fn vanilla_templates() -> Vec<NewgenTemplate> {
    parse_templates_csv(VANILLA_TEMPLATES_CSV).expect("embedded vanilla newgen table must parse")
}

/// Reserve a stable partner ID for each vanilla row, below the editor's 10,000+ IDs.
pub fn right_template_id(id: u32) -> u32 {
    id.wrapping_add(MAX_DEPLOYED_NEWGEN_TEMPLATES as u32)
}

/// Expand legacy shared pools once. Keep both copies in the same draw order and
/// never reuse an ID already assigned by an imported CSV.
pub fn split_templates(templates: Vec<NewgenTemplate>) -> Vec<NewgenTemplate> {
    let mut ids: std::collections::HashSet<_> = templates.iter().map(|t| t.id).collect();
    let mut fresh = 10_000;
    let mut out = Vec::with_capacity(templates.len());
    for mut t in templates {
        if let Some([left, right]) = t.category.sides() {
            t.category = left;
            let mut id = right_template_id(t.id);
            if !ids.insert(id) {
                while !ids.insert(fresh) {
                    fresh += 1;
                }
                id = fresh;
            }
            let other = NewgenTemplate { id, category: right, ..t.clone() };
            out.push(t);
            out.push(other);
        } else {
            out.push(t);
        }
    }
    out
}

/// Role keys in first-seen order for one category (vanilla roles are the canonical set).
pub fn roles_in_category(templates: &[NewgenTemplate], cat: PosCategory) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in templates.iter().filter(|t| t.category.native() == cat.native()) {
        if !out.contains(&t.role) {
            out.push(t.role.clone());
        }
    }
    out
}

/// Filter used by the native selector (`0x031FA460`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionQuery<'a> {
    pub categories: &'a [PosCategory],
    pub region: Option<i32>,
    pub size_class: Option<u8>,
    pub group: Option<u8>,
}

/// One role's share of a weighted draw.
#[derive(Debug, Clone, PartialEq)]
pub struct RoleShare {
    pub role: String,
    pub weight: u64,
    pub share: f64,
}

/// Result of one simulated selection: the role shares and whether the zone fallback was used.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RoleDraw {
    pub roles: Vec<RoleShare>,
    pub total_weight: u64,
    pub zone_fallback: bool,
}

impl RoleDraw {
    pub fn share_of(&self, role: &str) -> f64 {
        self.roles.iter().find(|r| r.role == role).map_or(0.0, |r| r.share)
    }
}

/// Weighted role distribution, re-running without the zone filter when no template matches.
pub fn role_draw(templates: &[NewgenTemplate], q: SelectionQuery<'_>) -> RoleDraw {
    let base = |t: &&NewgenTemplate| {
        q.categories.iter().any(|c| *c == t.category || c.native() == t.category)
            && q.size_class.is_none_or(|s| t.size_class == s)
            && q.group.is_none_or(|g| t.dominant_group == g)
            && t.weight > 0
    };
    let mut pool: Vec<&NewgenTemplate> = templates.iter().filter(base).filter(|t| q.region.is_none_or(|r| t.region == r)).collect();
    let mut zone_fallback = false;
    if pool.is_empty() && q.region.is_some() {
        pool = templates.iter().filter(base).collect();
        zone_fallback = !pool.is_empty();
    }
    let mut by_role: Vec<(String, u64)> = Vec::new();
    for t in pool {
        match by_role.iter_mut().find(|(r, _)| *r == t.role) {
            Some((_, w)) => *w += u64::from(t.weight),
            None => by_role.push((t.role.clone(), u64::from(t.weight))),
        }
    }
    let total: u64 = by_role.iter().map(|(_, w)| w).sum();
    by_role.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    RoleDraw {
        roles: by_role
            .into_iter()
            .map(|(role, weight)| RoleShare { share: if total > 0 { weight as f64 / total as f64 } else { 0.0 }, role, weight })
            .collect(),
        total_weight: total,
        zone_fallback,
    }
}

/// Probability that one template is drawn among its own `(category, region, size)` pool.
pub fn template_share(templates: &[NewgenTemplate], t: &NewgenTemplate) -> f64 {
    let total: u64 = templates
        .iter()
        .filter(|o| o.category == t.category && o.region == t.region && o.size_class == t.size_class)
        .map(|o| u64::from(o.weight))
        .sum();
    if total == 0 { 0.0 } else { f64::from(t.weight) / total as f64 }
}

// ---------------------------------------------------------------------------------------------
// Generator constants
// ---------------------------------------------------------------------------------------------

/// Unit used to display and step a generator constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamUnit {
    Percent,
    Rating,
    Cm,
    Factor,
    Ability,
    Divisor,
}

/// Logical section of a generator constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamGroup {
    AmrCascade,
    AmlCascade,
    Secondary,
    Foot,
    WeakFoot,
    Height,
    Retouch,
}

macro_rules! params {
    ($($key:ident => $cfg:literal, $group:ident, $unit:ident, $default:expr, $min:expr, $max:expr, $step:expr;)*) => {
        /// Editable constant of the newgen generator.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum ParamKey { $($key),* }

        impl ParamKey {
            pub const ALL: &'static [ParamKey] = &[$(ParamKey::$key),*];

            pub fn spec(self) -> ParamSpec {
                match self {
                    $(ParamKey::$key => ParamSpec {
                        key: self, cfg_name: $cfg, group: ParamGroup::$group, unit: ParamUnit::$unit,
                        default: $default, min: $min, max: $max, step: $step,
                    },)*
                }
            }
        }
    };
}

params! {
    AmrToAml => "amr_secondary_aml_pct", AmrCascade, Percent, 100.0 / 7.0, 0.0, 100.0, 0.5;
    AmrToMr => "amr_secondary_mr_pct", AmrCascade, Percent, 200.0 / 7.0, 0.0, 100.0, 0.5;
    AmrToWbr => "amr_secondary_wbr_pct", AmrCascade, Percent, 100.0 / 21.0, 0.0, 100.0, 0.5;
    AmrToAmc => "amr_secondary_amc_pct", AmrCascade, Percent, 1100.0 / 105.0, 0.0, 100.0, 0.5;
    AmlToAmr => "aml_secondary_amr_pct", AmlCascade, Percent, 100.0 / 6.0, 0.0, 100.0, 0.5;
    AmlToMl => "aml_secondary_ml_pct", AmlCascade, Percent, 2500.0 / 90.0, 0.0, 100.0, 0.5;
    AmlToWbl => "aml_secondary_wbl_pct", AmlCascade, Percent, 500.0 / 108.0, 0.0, 100.0, 0.5;
    AmlToAmc => "aml_secondary_amc_pct", AmlCascade, Percent, 1100.0 / 108.0, 0.0, 100.0, 0.5;
    SecondaryMin => "secondary_rating_min", Secondary, Rating, 15.0, 1.0, 20.0, 1.0;
    SecondaryMax => "secondary_rating_max", Secondary, Rating, 19.0, 1.0, 20.0, 1.0;
    LeftFootRightSide => "left_foot_right_side_pct", Foot, Percent, 100.0 / 35.0, 0.0, 100.0, 0.5;
    LeftFootLeftSide => "left_foot_left_side_pct", Foot, Percent, 100.0 * (2.0 / 3.0 + 1.0 / 105.0), 0.0, 100.0, 0.5;
    LeftFootLeftSideAlt => "left_foot_left_side_alt_pct", Foot, Percent, 100.0 * (0.5 + 1.0 / 70.0), 0.0, 100.0, 0.5;
    WeakBase1 => "weak_foot_k_elite", WeakFoot, Divisor, 25.0, 1.0, 200.0, 1.0;
    WeakBase2 => "weak_foot_k_good", WeakFoot, Divisor, 4.0, 1.0, 200.0, 1.0;
    WeakBase3 => "weak_foot_k_fair", WeakFoot, Divisor, 3.0, 1.0, 200.0, 1.0;
    WeakBase4 => "weak_foot_k_poor", WeakFoot, Divisor, 20.0, 1.0, 200.0, 1.0;
    WeakPaTier1 => "weak_foot_pa_tier1", WeakFoot, Ability, 120.0, 1.0, 200.0, 1.0;
    WeakPaDiv1 => "weak_foot_pa_tier1_divisor", WeakFoot, Factor, 1.25, 0.1, 10.0, 0.05;
    WeakPaTier2 => "weak_foot_pa_tier2", WeakFoot, Ability, 140.0, 1.0, 200.0, 1.0;
    WeakPaDiv2 => "weak_foot_pa_tier2_divisor", WeakFoot, Factor, 2.15, 0.1, 10.0, 0.05;
    WeakRescueRight => "weak_foot_rescue_right_footed_pct", WeakFoot, Percent, 100.0 / 15.0, 0.0, 100.0, 0.5;
    WeakRescueLeft => "weak_foot_rescue_left_footed_pct", WeakFoot, Percent, 1.0, 0.0, 100.0, 0.5;
    HeightShortMax => "height_short_max_cm", Height, Cm, 176.0, 140.0, 210.0, 1.0;
    HeightMediumMax => "height_medium_max_cm", Height, Cm, 185.0, 140.0, 210.0, 1.0;
    HeightShortMaxW => "height_short_max_cm_women", Height, Cm, 163.0, 130.0, 200.0, 1.0;
    HeightMediumMaxW => "height_medium_max_cm_women", Height, Cm, 171.0, 130.0, 200.0, 1.0;
    Retouch10 => "wide_retouch_10_pct", Retouch, Percent, 25.0, 0.0, 100.0, 1.0;
    Retouch11 => "wide_retouch_11_pct", Retouch, Percent, 25.0, 0.0, 100.0, 1.0;
    Retouch12 => "wide_retouch_12_pct", Retouch, Percent, 50.0, 0.0, 100.0, 1.0;
    DefensiveCap => "attacking_cap_when_defender", Retouch, Rating, 12.0, 1.0, 20.0, 1.0;
}

/// Static description of a generator constant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamSpec {
    pub key: ParamKey,
    pub cfg_name: &'static str,
    pub group: ParamGroup,
    pub unit: ParamUnit,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl ParamSpec {
    pub fn decimals(&self) -> usize {
        match self.unit {
            ParamUnit::Percent => 2,
            ParamUnit::Factor => 2,
            _ => 0,
        }
    }

    pub fn clamp(&self, v: f64) -> f64 {
        let v = v.clamp(self.min, self.max);
        if self.decimals() == 0 { v.round() } else { v }
    }

    pub fn format(&self, v: f64) -> String {
        format!("{v:.*}", self.decimals())
    }
}

pub const DEFAULT_WING_SWAP_ROLES: [&str; 2] = ["InsideForward", "InsideWinger"];
pub const DEFAULT_FULLBACK_SWAP_ROLES: [&str; 1] = ["InsideWingBack"];

/// Editable generator constants (secondary positions, feet, height classes, retouches).
#[derive(Debug, Clone, PartialEq)]
pub struct NewgenParams {
    values: BTreeMap<&'static str, f64>,
    pub rules: NewgenRules,
    /// Roles that swap the feet of a winger whose strong foot is on the wing side (inverted winger).
    pub wing_swap_roles: Vec<String>,
    /// Roles that swap the feet of a full-back whose strong foot is on its side (inverted full-back).
    pub fullback_swap_roles: Vec<String>,
}

impl Default for NewgenParams {
    fn default() -> Self {
        Self {
            values: ParamKey::ALL.iter().map(|k| (k.spec().cfg_name, k.spec().default)).collect(),
            rules: NewgenRules::default(),
            wing_swap_roles: DEFAULT_WING_SWAP_ROLES.map(str::to_owned).to_vec(),
            fullback_swap_roles: DEFAULT_FULLBACK_SWAP_ROLES.map(str::to_owned).to_vec(),
        }
    }
}

impl NewgenParams {
    pub fn get(&self, key: ParamKey) -> f64 {
        let spec = key.spec();
        self.values.get(spec.cfg_name).copied().unwrap_or(spec.default)
    }

    /// Stores `v` clamped to the constant's bounds; returns `true` when the value changed.
    pub fn set(&mut self, key: ParamKey, v: f64) -> bool {
        let spec = key.spec();
        let v = spec.clamp(v);
        let prev = self.get(key);
        self.values.insert(spec.cfg_name, v);
        (prev - v).abs() > 1e-9
    }

    pub fn is_default(&self, key: ParamKey) -> bool {
        (self.get(key) - key.spec().default).abs() < 1e-6
    }

    pub fn same_as(&self, other: &Self, key: ParamKey) -> bool {
        (self.get(key) - other.get(key)).abs() < 1e-6
    }

    /// Number of constants and role lists that differ from `other`.
    pub fn diff_count(&self, other: &Self) -> usize {
        ParamKey::ALL.iter().filter(|k| !self.same_as(other, **k)).count()
            + PosCategory::POSITIONS.iter().filter(|(pos, _)| self.rules.left_foot_pct.get(pos) != other.rules.left_foot_pct.get(pos)).count()
            + usize::from(self.rules.elite_weak_foot != other.rules.elite_weak_foot)
            + usize::from(self.rules.elite_both_wings != other.rules.elite_both_wings)
            + usize::from(self.rules.elite_atypical != other.rules.elite_atypical)
            + usize::from(!same_role_set(&self.wing_swap_roles, &other.wing_swap_roles))
            + usize::from(!same_role_set(&self.fullback_swap_roles, &other.fullback_swap_roles))
    }

    pub fn toggle_swap_role(list: &mut Vec<String>, role: &str) {
        if let Some(i) = list.iter().position(|r| r == role) {
            list.remove(i);
        } else {
            list.push(role.to_owned());
        }
    }

    /// Probability (%) that a cascade ends without a secondary position.
    pub fn cascade_none_pct(&self, group: ParamGroup) -> f64 {
        100.0 - ParamKey::ALL.iter().filter(|k| k.spec().group == group).map(|k| self.get(*k)).sum::<f64>()
    }

    pub fn issues(&self) -> Vec<ParamIssue> {
        let mut out = Vec::new();
        for g in [ParamGroup::AmrCascade, ParamGroup::AmlCascade] {
            if self.cascade_none_pct(g) < -1e-6 {
                out.push(ParamIssue::CascadeOver100(g));
            }
        }
        if self.get(ParamKey::SecondaryMin) > self.get(ParamKey::SecondaryMax) {
            out.push(ParamIssue::SecondaryRange);
        }
        if self.get(ParamKey::SecondaryMin) < 15.0 {
            out.push(ParamIssue::SecondaryBelowEligibility);
        }
        if self.get(ParamKey::HeightShortMax) >= self.get(ParamKey::HeightMediumMax)
            || self.get(ParamKey::HeightShortMaxW) >= self.get(ParamKey::HeightMediumMaxW)
        {
            out.push(ParamIssue::HeightOrder);
        }
        if self.get(ParamKey::WeakPaTier1) >= self.get(ParamKey::WeakPaTier2) {
            out.push(ParamIssue::PaTierOrder);
        }
        let retouch: f64 = [ParamKey::Retouch10, ParamKey::Retouch11, ParamKey::Retouch12].iter().map(|k| self.get(*k)).sum();
        if (retouch - 100.0).abs() > 0.01 {
            out.push(ParamIssue::RetouchSum);
        }
        out
    }

    /// `key = value` text persisted next to the template table.
    pub fn serialize(&self) -> String {
        let mut out = String::from("# FM27 Engine Tuner - newgen generator constants\n");
        for k in ParamKey::ALL {
            let spec = k.spec();
            out.push_str(&format!("{} = {}\n", spec.cfg_name, trim_float(self.get(*k))));
        }
        out.push_str(&format!("wing_swap_roles = {}\n", self.wing_swap_roles.join(",")));
        out.push_str(&format!("fullback_swap_roles = {}\n", self.fullback_swap_roles.join(",")));
        out.push_str(&self.rules.serialize(""));
        out
    }

    /// Lenient parser: unknown keys and invalid numbers keep their defaults.
    pub fn parse(text: &str) -> Self {
        let mut p = Self::default();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let roles = || v.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
            match k {
                "wing_swap_roles" => p.wing_swap_roles = roles(),
                "fullback_swap_roles" => p.fullback_swap_roles = roles(),
                "elite_weak_foot" => p.rules.elite_weak_foot = v == "1",
                "elite_both_wings" => p.rules.elite_both_wings = v == "1",
                "elite_atypical" => p.rules.elite_atypical = v == "1",
                _ if k.starts_with("left_foot_pct.") => {
                    if let Ok((pos, pct)) = foot_rule(k, v) {
                        p.rules.left_foot_pct.insert(pos, pct);
                    }
                }
                _ => {
                    if let (Some(key), Some(val)) = (ParamKey::ALL.iter().find(|x| x.spec().cfg_name == k), parse_num(v)) {
                        p.set(*key, val);
                    }
                }
            }
        }
        p
    }
}

fn same_role_set(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().all(|r| b.contains(r))
}

fn trim_float(v: f64) -> String {
    format!("{v}")
}

/// Consistency problem in [`NewgenParams`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamIssue {
    CascadeOver100(ParamGroup),
    SecondaryRange,
    SecondaryBelowEligibility,
    HeightOrder,
    PaTierOrder,
    RetouchSum,
}

// ---------------------------------------------------------------------------------------------
// Derived distributions
// ---------------------------------------------------------------------------------------------

/// Role mix of a primary right winger (AMR), including the secondary-position cascade (§3).
pub fn amr_role_draw(templates: &[NewgenTemplate], params: &NewgenParams, region: Option<i32>, size_class: Option<u8>) -> RoleDraw {
    use PosCategory::*;
    let outcomes: [(f64, &[PosCategory]); 5] = [
        (params.get(ParamKey::AmrToAml), &[Amr]),
        (params.get(ParamKey::AmrToMr), &[Amr, WideMid]),
        (params.get(ParamKey::AmrToWbr), &[Amr, Wbr]),
        (params.get(ParamKey::AmrToAmc), &[Amr, AttMid]),
        (params.cascade_none_pct(ParamGroup::AmrCascade).max(0.0), &[Amr]),
    ];
    let total_p: f64 = outcomes.iter().map(|o| o.0).sum();
    let mut mix: Vec<(String, f64)> = Vec::new();
    let mut fallback = false;
    for (p, cats) in outcomes {
        if p <= 0.0 || total_p <= 0.0 {
            continue;
        }
        let draw = role_draw(templates, SelectionQuery { categories: cats, region, size_class, group: None });
        fallback |= draw.zone_fallback;
        for r in draw.roles {
            let add = p / total_p * r.share;
            match mix.iter_mut().find(|(role, _)| *role == r.role) {
                Some((_, s)) => *s += add,
                None => mix.push((r.role, add)),
            }
        }
    }
    mix.sort_by(|a, b| b.1.total_cmp(&a.1));
    RoleDraw {
        roles: mix.into_iter().map(|(role, share)| RoleShare { role, weight: 0, share }).collect(),
        total_weight: 0,
        zone_fallback: fallback,
    }
}

/// Final probability that a primary AMR newgen ends up left-footed (§1.1).
pub fn amr_left_foot_probability(templates: &[NewgenTemplate], params: &NewgenParams, region: Option<i32>, size_class: Option<u8>) -> f64 {
    if let Some(&pct) = params.rules.left_foot_pct.get(&PosCategory::Amr) {
        return f64::from(pct) / 100.0;
    }
    let p0 = params.get(ParamKey::LeftFootRightSide) / 100.0;
    let draw = amr_role_draw(templates, params, region, size_class);
    let swap: f64 = params.wing_swap_roles.iter().map(|r| draw.share_of(r)).sum();
    p0 + (1.0 - p0) * swap.min(1.0)
}

/// Exact distribution of the weak-foot rating (`index = rating 0..=20`) for a newgen (§4.2).
///
/// `weak_left` is the weak foot of a right-footed player (the more generous branch).
pub fn weak_foot_distribution(params: &NewgenParams, ca: i32, pa: i32, weak_left: bool) -> [f64; 21] {
    let mut m = 1.0f64;
    if f64::from(pa) >= params.get(ParamKey::WeakPaTier2) {
        m /= params.get(ParamKey::WeakPaDiv2);
    } else if f64::from(pa) >= params.get(ParamKey::WeakPaTier1) {
        m /= params.get(ParamKey::WeakPaDiv1);
    }
    let chance = |base: ParamKey| {
        let k = (params.get(base) * m) as i64;
        if k <= 1 { 1.0 } else { 1.0 / k as f64 }
    };
    let mut dist = [0f64; 21];
    let mut add_pair = |p: f64, n: i32, map: &dyn Fn(i32) -> i32| {
        let total = f64::from((n + 1) * (n + 1));
        for a in 0..=n {
            for b in 0..=n {
                let v = map(a + b).clamp(0, 20) as usize;
                dist[v] += p / total;
            }
        }
    };
    let mut rest = 1.0;
    let p1 = rest * chance(ParamKey::WeakBase1);
    add_pair(p1, 3, &|s| 16 + s / 2);
    rest -= p1;
    let p2 = rest * chance(ParamKey::WeakBase2);
    if weak_left { add_pair(p2, 9, &|s| 8 + s / 2) } else { add_pair(p2, 7, &|s| 8 | (s / 2)) }
    rest -= p2;
    let p3 = rest * chance(ParamKey::WeakBase3);
    if weak_left { add_pair(p3, 5, &|s| 8 | (s / 2)) } else { add_pair(p3, 3, &|s| 8 | (s / 2)) }
    rest -= p3;
    let p4 = rest * chance(ParamKey::WeakBase4);
    if weak_left { add_pair(p4, 13, &|s| 1 + s / 2) } else { add_pair(p4, 10, &|s| 1 + s / 2) }
    rest -= p4;
    let base = (ca + pa).max(0) / 40 + 5;
    for u in 0..=4 {
        dist[(base + u).clamp(0, 20) as usize] += rest / 5.0;
    }
    let rescue = params.get(if weak_left { ParamKey::WeakRescueRight } else { ParamKey::WeakRescueLeft }) / 100.0;
    let low: f64 = dist[..=7].iter().sum();
    for v in dist.iter_mut().take(8) {
        *v *= 1.0 - rescue;
    }
    for v in dist.iter_mut().skip(8).take(5) {
        *v += low * rescue / 5.0;
    }
    dist
}

/// Summary of a weak-foot distribution: mean, `P(<=7)`, `P(>=15)`.
pub fn weak_foot_summary(dist: &[f64; 21]) -> (f64, f64, f64) {
    let mean = dist.iter().enumerate().map(|(v, p)| v as f64 * p).sum();
    (mean, dist[..=7].iter().sum(), dist[15..].iter().sum())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn newgen_deploy_rejects_bad_ids_weights_and_roles_without_repairing() {
        let mut vanilla = vanilla_templates();
        vanilla.truncate(2);
        let csv = |rows: &[NewgenTemplate]| serialize_templates_csv(rows, crate::Lang::En);
        assert_eq!(parse_deployed_templates_csv(&csv(&vanilla)).unwrap(), vanilla);
        vanilla[1].id = vanilla[0].id;
        assert!(parse_deployed_templates_csv(&csv(&vanilla)).unwrap_err().contains("duplicate template ID"));
        vanilla[1].id = 1;
        vanilla[1].weight = WEIGHT_MAX + 1;
        assert!(parse_deployed_templates_csv(&csv(&vanilla)).unwrap_err().contains("weight"));
        vanilla[1].weight = 1;
        vanilla[1].role = "UnknownRole".into();
        assert!(parse_deployed_templates_csv(&csv(&vanilla)).unwrap_err().contains("unsupported role"));
    }

    #[test]
    fn vanilla_table_parses_all_rows_with_ids_and_multipliers() {
        let t = vanilla_templates();
        assert_eq!(t.len(), 1172);
        assert_eq!(t[0].role, "Goalkeeper");
        assert_eq!(t[0].region, -6);
        assert_eq!(t[0].weight, 193);
        assert!(close(f64::from(t[0].mult(36).unwrap()), 1.25, 1e-6));
        assert_eq!(t.last().unwrap().id, 1171);
        let total_wing: u64 = t.iter().filter(|x| x.category == PosCategory::Wing && x.role == "Winger").map(|x| u64::from(x.weight)).sum();
        assert_eq!(total_wing, 8001, "doc §5.2 total Winger weight in category 7");
    }

    #[test]
    fn selection_matches_documented_england_winger_split_and_zone_fallback() {
        let t = vanilla_templates();
        let q = SelectionQuery { categories: &[PosCategory::Wing], region: Some(765), size_class: Some(1), group: None };
        let d = role_draw(&t, q);
        assert!(close(d.share_of("Winger"), 0.606, 0.001));
        assert!(close(d.share_of("InsideWinger"), 0.168, 0.001));
        assert!(!d.zone_fallback);
        let attack = role_draw(&t, SelectionQuery { group: Some(4), ..q });
        assert!(attack.zone_fallback);
        assert!(close(attack.share_of("InsideForward"), 0.618, 0.001));
    }

    #[test]
    fn amr_cascade_and_left_foot_match_documented_tables() {
        let t = vanilla_templates();
        let p = NewgenParams::default();
        assert!(close(p.cascade_none_pct(ParamGroup::AmrCascade), 41.90, 0.01));
        assert!(close(p.cascade_none_pct(ParamGroup::AmlCascade), 40.74, 0.01));
        let d = amr_role_draw(&t, &p, Some(765), Some(1));
        assert!(close(d.share_of("Winger"), 0.578, 0.002), "{}", d.share_of("Winger"));
        assert!(close(d.share_of("InsideWinger"), 0.151, 0.002));
        assert!(close(amr_left_foot_probability(&t, &p, Some(765), Some(1)), 0.297, 0.002));
        assert!(close(amr_left_foot_probability(&t, &p, Some(765), Some(2)), 1.0 / 35.0, 1e-9));
        let mut no_swap = p.clone();
        no_swap.wing_swap_roles.clear();
        assert!(close(amr_left_foot_probability(&t, &no_swap, Some(765), Some(1)), 1.0 / 35.0, 1e-9));
    }

    #[test]
    fn newgen_split_preserves_draws_and_isolates_right_wing_from_left() {
        let vanilla = vanilla_templates();
        let mut t = split_templates(vanilla.clone());
        assert_eq!(split_templates(t.clone()), t);
        let params = NewgenParams::default();
        let baseline = amr_role_draw(&vanilla, &params, Some(765), Some(1));
        assert_eq!(amr_role_draw(&t, &params, Some(765), Some(1)), baseline);
        for cat in [PosCategory::FullBack, PosCategory::Wing, PosCategory::WingBack] {
            let draw = |rows: &[NewgenTemplate], c| role_draw(rows, SelectionQuery {
                categories: &[c], region: None, size_class: None, group: None,
            });
            let [left, right] = cat.sides().unwrap();
            assert_eq!(draw(&t, left), draw(&vanilla, cat));
            assert_eq!(draw(&t, right), draw(&vanilla, cat));
            for row in t.iter_mut().filter(|row| row.category == left) {
                row.weight = 0;
            }
            assert!(draw(&t, left).roles.is_empty());
            assert_eq!(draw(&t, right), draw(&vanilla, cat));
        }
        assert_eq!(amr_role_draw(&t, &params, Some(765), Some(1)), baseline);
    }

    #[test]
    fn newgen_deployment_round_trips_only_supported_rules_and_rejects_ambiguous_input() {
        let mut params = NewgenParams::default();
        params.rules.left_foot_pct.extend([(PosCategory::Aml, 0), (PosCategory::Amr, 100), (PosCategory::Wbl, 37)]);
        params.rules.elite_weak_foot = true;
        params.rules.elite_both_wings = true;
        params.rules.elite_atypical = true;
        params.set(ParamKey::WeakBase1, 7.0);
        let t = split_templates(vanilla_templates());
        let csv = serialize_deployment(&t, &params.rules, crate::Lang::En);
        assert!(!csv.contains("weak_foot_k_elite"));
        assert_eq!(parse_deployment(&csv).unwrap(), (t.clone(), params.rules.clone()));
        assert_eq!(parse_templates_csv(&csv).unwrap(), t);
        assert_eq!(amr_left_foot_probability(&t, &params, Some(765), Some(2)), 1.0);
        assert_eq!(NewgenParams::parse(&params.serialize()), params);
        for bad in ["AMR = 25", "AML/AMR = 20", "DC = 101", "GK = -1", "ST = 2.5"] {
            assert!(parse_deployment(&format!("# left_foot_pct.{bad}\n{csv}")).is_err());
        }
        for bad in ["elite_weak_foot = 1", "elite_both_wings = 1", "elite_atypical = 1", "elite_weak_foot = 2", "elite_both_wings = yes", "elite_atypical = 0"] {
            assert!(parse_deployment(&format!("# {bad}\n{csv}")).is_err());
        }
        assert!(parse_deployment(VANILLA_TEMPLATES_CSV).unwrap().1.is_empty());
    }

    #[test]
    fn weak_foot_distribution_reproduces_documented_profiles() {
        let p = NewgenParams::default();
        for (ca, pa, mean, low, two_footed) in [(50, 100, 10.8, 0.012, 0.076), (60, 130, 11.4, 0.010, 0.098), (80, 160, 12.7, 0.0, 0.227)] {
            let d = weak_foot_distribution(&p, ca, pa, true);
            assert!(close(d.iter().sum(), 1.0, 1e-9));
            let (m, l, t) = weak_foot_summary(&d);
            assert!(close(m, mean, 0.06), "{ca}/{pa} mean {m}");
            assert!(close(l, low, 0.0015), "{ca}/{pa} low {l}");
            assert!(close(t, two_footed, 0.0015), "{ca}/{pa} two-footed {t}");
        }
    }

    #[test]
    fn csv_and_params_round_trip_with_custom_names() {
        let mut t = vanilla_templates();
        t[3].custom_name = Some("Mon gardien; préféré".into());
        t[3].weight = 999;
        t[3].mults[0] = 1.5;
        let text = serialize_templates_csv(&t, crate::Lang::En);
        let back = parse_templates_csv(&text).unwrap();
        assert_eq!(back.len(), t.len());
        assert_eq!(back[3].custom_name.as_deref(), Some("Mon gardien  préféré"));
        assert!(back.iter().zip(&t).all(|(a, b)| a.same_data(b) && a.id == b.id));

        let mut p = NewgenParams::default();
        p.set(ParamKey::AmrToAml, 20.0);
        p.wing_swap_roles.push("WideForward".into());
        let q = NewgenParams::parse(&p.serialize());
        assert_eq!(q, p);
        assert_eq!(q.diff_count(&NewgenParams::default()), 2);
        assert!(NewgenParams::default().issues().is_empty());
        p.set(ParamKey::AmrToMr, 90.0);
        assert!(p.issues().contains(&ParamIssue::CascadeOver100(ParamGroup::AmrCascade)));
        assert!(parse_templates_csv("role;categorie\nWinger;AMR").is_err());
    }
}
