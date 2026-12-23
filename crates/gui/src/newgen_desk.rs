//! State of the "Newgens" workspace: the editable template table and generator constants,
//! their saved/vanilla baselines, filters, selection and a local undo history.

use crate::settings::{default_newgen_params_path, default_newgen_templates_path};
use fm27_tuner_core::Lang;
use fm27_tuner_core::newgen::{
    MULT_MAX, MULT_MIN, NewgenParams, NewgenTemplate, ParamKey, PosCategory, WEIGHT_MAX, parse_templates_csv,
    serialize_templates_csv, vanilla_templates,
};
use fm27_tuner_core::newgen_names::archetype_names;
use std::fs;
use std::path::{Path, PathBuf};

const UNDO_LIMIT: usize = 100;
/// Maximum characters in a custom template name.
pub const MAX_TEMPLATE_NAME_CHARS: usize = 60;
/// Rows rendered at once in the template table.
pub const MAX_VISIBLE_ROWS: usize = 400;

/// Main pane of the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NewgenView {
    #[default]
    Templates,
    Distributions,
}

/// Numeric field editable from a stepper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewgenField {
    Weight(u32),
    Mult(u32, u8),
    Param(ParamKey),
    PreviewCa,
    PreviewPa,
}

#[derive(Debug, Clone)]
struct Snapshot {
    templates: Vec<NewgenTemplate>,
    params: NewgenParams,
}

pub struct NewgenDesk {
    pub vanilla: Vec<NewgenTemplate>,
    pub templates: Vec<NewgenTemplate>,
    pub params: NewgenParams,
    saved: Snapshot,
    pub view: NewgenView,
    pub cat_filter: Option<PosCategory>,
    pub region_filter: Option<i32>,
    pub size_filter: Option<u8>,
    pub selected: Option<u32>,
    pub preview_ca: i32,
    pub preview_pa: i32,
    pub armed_delete: Option<u32>,
    pub armed_reset: bool,
    pub load_warning: Option<String>,
    templates_path: PathBuf,
    params_path: PathBuf,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    names: Vec<String>,
    names_key: Option<(Lang, u64)>,
    revision: u64,
}

impl Default for NewgenDesk {
    fn default() -> Self {
        Self::with_paths(PathBuf::new(), PathBuf::new())
    }
}

impl NewgenDesk {
    fn with_paths(templates_path: PathBuf, params_path: PathBuf) -> Self {
        let vanilla = vanilla_templates();
        let params = NewgenParams::default();
        Self {
            saved: Snapshot { templates: vanilla.clone(), params: params.clone() },
            templates: vanilla.clone(),
            vanilla,
            params,
            view: NewgenView::Templates,
            cat_filter: Some(PosCategory::Wing),
            region_filter: None,
            size_filter: None,
            selected: None,
            preview_ca: 60,
            preview_pa: 130,
            armed_delete: None,
            armed_reset: false,
            load_warning: None,
            templates_path,
            params_path,
            undo: Vec::new(),
            redo: Vec::new(),
            names: Vec::new(),
            names_key: None,
            revision: 0,
        }
    }

    /// Loads the user's saved table and constants (`%APPDATA%\FM27EngineTuner\newgen_*`).
    pub fn load_default() -> Self {
        Self::load_from(default_newgen_templates_path(), default_newgen_params_path())
    }

    pub fn load_from(templates_path: PathBuf, params_path: PathBuf) -> Self {
        let mut desk = Self::with_paths(templates_path, params_path);
        if let Ok(text) = fs::read_to_string(&desk.templates_path) {
            match parse_templates_csv(&text) {
                Ok(t) => desk.templates = t,
                Err(e) => desk.load_warning = Some(format!("{}: {e}", desk.templates_path.display())),
            }
        }
        if let Ok(text) = fs::read_to_string(&desk.params_path) {
            desk.params = NewgenParams::parse(&text);
        }
        desk.saved = desk.snapshot();
        desk
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { templates: self.templates.clone(), params: self.params.clone() }
    }

    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.armed_delete = None;
        self.armed_reset = false;
    }

    /// Records an undo step, then applies `f`; drops the step when nothing changed.
    pub fn edit(&mut self, f: impl FnOnce(&mut Vec<NewgenTemplate>, &mut NewgenParams)) -> bool {
        let before = self.snapshot();
        f(&mut self.templates, &mut self.params);
        let changed = before.templates != self.templates || before.params != self.params;
        if changed {
            self.undo.push(before);
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.touch();
        }
        changed
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop() else { return false };
        self.redo.push(self.snapshot());
        self.restore(prev);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else { return false };
        self.undo.push(self.snapshot());
        self.restore(next);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    fn restore(&mut self, s: Snapshot) {
        self.templates = s.templates;
        self.params = s.params;
        if self.selected.is_some_and(|id| self.template(id).is_none()) {
            self.selected = None;
        }
        self.touch();
    }

    pub fn template(&self, id: u32) -> Option<&NewgenTemplate> {
        self.templates.iter().find(|t| t.id == id)
    }

    pub fn vanilla_of(&self, id: u32) -> Option<&NewgenTemplate> {
        self.vanilla.iter().find(|t| t.id == id)
    }

    /// Change state of one template against the vanilla table.
    pub fn template_state(&self, t: &NewgenTemplate) -> TemplateState {
        match self.vanilla_of(t.id) {
            None => TemplateState::Added,
            Some(v) if !v.same_data(t) => TemplateState::Modified,
            Some(v) if v.custom_name != t.custom_name => TemplateState::Renamed,
            Some(_) => TemplateState::Vanilla,
        }
    }

    /// `(modified, added, removed, constants)` differences against vanilla.
    pub fn vanilla_diff(&self) -> (usize, usize, usize, usize) {
        let mut modified = 0;
        let mut added = 0;
        for t in &self.templates {
            match self.template_state(t) {
                TemplateState::Added => added += 1,
                TemplateState::Modified => modified += 1,
                _ => {}
            }
        }
        let removed = self.vanilla.iter().filter(|v| self.template(v.id).is_none()).count();
        (modified, added, removed, self.params.diff_count(&NewgenParams::default()))
    }

    pub fn change_count(&self) -> usize {
        let (m, a, r, p) = self.vanilla_diff();
        m + a + r + p
    }

    pub fn is_dirty(&self) -> bool {
        self.saved.templates != self.templates || self.saved.params != self.params
    }

    /// Archetype names parallel to `templates`, cached per language and revision.
    pub fn names(&mut self, lang: Lang) -> &[String] {
        if self.names_key != Some((lang, self.revision)) || self.names.len() != self.templates.len() {
            self.names = archetype_names(&self.templates, lang);
            self.names_key = Some((lang, self.revision));
        }
        &self.names
    }

    /// Cached names without recomputation (empty until [`Self::names`] ran this frame).
    pub fn cached_name(&self, idx: usize) -> &str {
        self.names.get(idx).map_or("", String::as_str)
    }

    pub fn display_name(&self, idx: usize) -> String {
        let t = &self.templates[idx];
        t.custom_name.clone().unwrap_or_else(|| self.cached_name(idx).to_owned())
    }

    /// Indices of templates matching the rail filters.
    pub fn visible(&self) -> Vec<usize> {
        self.templates
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                self.cat_filter.is_none_or(|c| t.category == c)
                    && self.region_filter.is_none_or(|r| t.region == r)
                    && self.size_filter.is_none_or(|s| t.size_class == s)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Zones present in the table or vanilla, in known order then custom.
    pub fn regions(&self) -> Vec<i32> {
        let mut out: Vec<i32> = fm27_tuner_core::newgen::KNOWN_REGIONS.to_vec();
        for t in &self.templates {
            if !out.contains(&t.region) {
                out.push(t.region);
            }
        }
        out
    }

    fn next_id(&self) -> u32 {
        let ids: std::collections::HashSet<_> = self.templates.iter().chain(&self.vanilla).map(|t| t.id).collect();
        ids.iter().copied().max().and_then(|id| id.checked_add(1))
            .map(|id| id.max(10_000))
            .unwrap_or_else(|| (10_000..).find(|id| !ids.contains(id)).expect("available template ID"))
    }

    /// Duplicates `id` (or a template matching the filters) into a new row and selects it.
    pub fn add_template(&mut self, from: Option<u32>) -> Option<u32> {
        let src = from
            .and_then(|id| self.template(id))
            .or_else(|| self.visible().first().map(|&i| &self.templates[i]))
            .or_else(|| self.templates.first())
            .or_else(|| self.vanilla.first())?
            .clone();
        let id = self.next_id();
        let mut t = NewgenTemplate { id, custom_name: None, ..src };
        if from.is_none() {
            if let Some(c) = self.cat_filter.filter(|c| *c != t.category) {
                t.category = c;
                if let Some(v) = self.vanilla.iter().find(|v| v.category == c) {
                    t.role = v.role.clone();
                    t.mults = v.mults;
                }
            }
            if let Some(r) = self.region_filter {
                t.region = r;
            }
            if let Some(s) = self.size_filter {
                t.size_class = s;
            }
        }
        let pos = from.and_then(|f| self.templates.iter().position(|x| x.id == f)).map_or(self.templates.len(), |p| p + 1);
        self.edit(|ts, _| ts.insert(pos, t));
        self.selected = Some(id);
        Some(id)
    }

    pub fn delete_template(&mut self, id: u32) -> bool {
        let changed = self.edit(|ts, _| ts.retain(|t| t.id != id));
        if changed && self.selected == Some(id) {
            self.selected = None;
        }
        changed
    }

    /// Reverts one template to its vanilla data (keeps nothing custom).
    pub fn revert_template(&mut self, id: u32) -> bool {
        let Some(v) = self.vanilla_of(id).cloned() else { return false };
        self.edit(|ts, _| {
            if let Some(t) = ts.iter_mut().find(|t| t.id == id) {
                *t = v;
            }
        })
    }

    pub fn reset_to_vanilla(&mut self) -> bool {
        let (v, p) = (self.vanilla.clone(), NewgenParams::default());
        self.edit(|ts, ps| {
            *ts = v;
            *ps = p;
        })
    }

    pub fn update_template(&mut self, id: u32, f: impl FnOnce(&mut NewgenTemplate)) -> bool {
        self.edit(|ts, _| {
            if let Some(t) = ts.iter_mut().find(|t| t.id == id) {
                f(t);
            }
        })
    }

    pub fn set_name(&mut self, id: u32, raw: &str) -> bool {
        let name: String = raw.trim().chars().take(MAX_TEMPLATE_NAME_CHARS).collect();
        self.update_template(id, |t| t.custom_name = (!name.is_empty()).then_some(name))
    }

    /// Current numeric value of a field.
    pub fn field_value(&self, f: NewgenField) -> Option<f64> {
        match f {
            NewgenField::Weight(id) => self.template(id).map(|t| f64::from(t.weight)),
            NewgenField::Mult(id, slot) => self.template(id).and_then(|t| t.mults.get(slot as usize)).map(|m| f64::from(*m)),
            NewgenField::Param(k) => Some(self.params.get(k)),
            NewgenField::PreviewCa => Some(f64::from(self.preview_ca)),
            NewgenField::PreviewPa => Some(f64::from(self.preview_pa)),
        }
    }

    pub fn format_field(&self, f: NewgenField) -> String {
        let v = self.field_value(f).unwrap_or_default();
        match f {
            NewgenField::Mult(..) => format!("{v:.2}"),
            NewgenField::Param(k) => k.spec().format(v),
            _ => format!("{v:.0}"),
        }
    }

    /// Writes a value (clamped); returns `true` when it changed.
    pub fn set_field(&mut self, f: NewgenField, v: f64) -> bool {
        if !v.is_finite() {
            return false;
        }
        match f {
            NewgenField::Weight(id) => {
                let w = v.round().clamp(0.0, f64::from(WEIGHT_MAX)) as u32;
                self.update_template(id, |t| t.weight = w)
            }
            NewgenField::Mult(id, slot) => {
                let m = ((v as f32).clamp(MULT_MIN, MULT_MAX) * 1000.0).round() / 1000.0;
                self.update_template(id, |t| {
                    if let Some(x) = t.mults.get_mut(slot as usize) {
                        *x = m;
                    }
                })
            }
            NewgenField::Param(k) => self.edit(|_, p| {
                p.set(k, v);
            }),
            NewgenField::PreviewCa => {
                let prev = self.preview_ca;
                self.preview_ca = (v.round() as i32).clamp(1, 200).min(self.preview_pa);
                prev != self.preview_ca
            }
            NewgenField::PreviewPa => {
                let prev = self.preview_pa;
                self.preview_pa = (v.round() as i32).clamp(1, 200).max(self.preview_ca);
                prev != self.preview_pa
            }
        }
    }

    pub fn step_size(&self, f: NewgenField) -> f64 {
        match f {
            NewgenField::Weight(id) => self.template(id).map_or(1.0, |t| (f64::from(t.weight) * 0.05).round().max(1.0)),
            NewgenField::Mult(..) => 0.05,
            NewgenField::Param(k) => k.spec().step,
            NewgenField::PreviewCa | NewgenField::PreviewPa => 5.0,
        }
    }

    pub fn step_field(&mut self, f: NewgenField, up: bool) -> bool {
        let Some(v) = self.field_value(f) else { return false };
        let s = self.step_size(f);
        self.set_field(f, if up { v + s } else { v - s })
    }

    /// Parses typed text (`,` or `.` decimals, optional `%`) into the field.
    pub fn commit_text(&mut self, f: NewgenField, raw: &str) -> bool {
        let t = raw.trim().trim_end_matches('%').trim().replace(',', ".");
        t.parse::<f64>().is_ok_and(|v| self.set_field(f, v))
    }

    /// Writes the table and constants to the app-data files.
    pub fn save(&mut self, lang: Lang) -> Result<PathBuf, String> {
        write_atomic(&self.templates_path, &serialize_templates_csv(&self.templates, lang))?;
        write_atomic(&self.params_path, &self.params.serialize())?;
        self.saved = self.snapshot();
        Ok(self.templates_path.clone())
    }

    pub fn export_csv(&self, path: &Path, lang: Lang) -> Result<(), String> {
        write_atomic(path, &serialize_templates_csv(&self.templates, lang))
    }

    pub fn deploy_templates(&self, plugin_dir: &Path, lang: Lang) -> Result<PathBuf, String> {
        use fm27_tuner_core::newgen::{DEPLOYED_NEWGEN_TEMPLATES_FILE, parse_deployed_templates_csv};
        let hook_path = plugin_dir.join(crate::packager::FILE_NATIVE_DLL);
        let hook = fs::read(&hook_path).map_err(|e| format!("{}: {e}", hook_path.display()))?;
        let exports = crate::pe_exports::hook_export_names(&hook)
            .map_err(|e| format!("{}: {e}", hook_path.display()))?;
        if !exports.iter().any(|n| n == "fm27_hook_newgen_templates_version") {
            return Err("Update the installed FM27 Engine Tuner plugin before deploying Newgens templates.".into());
        }
        let text = serialize_templates_csv(&self.templates, lang);
        parse_deployed_templates_csv(&text)?;
        let path = plugin_dir.join(DEPLOYED_NEWGEN_TEMPLATES_FILE);
        write_atomic(&path, &text)?;
        Ok(path)
    }

    /// Replaces the table with a CSV file (undoable).
    pub fn import_csv(&mut self, path: &Path) -> Result<usize, String> {
        let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let parsed = parse_templates_csv(&text)?;
        let n = parsed.len();
        self.edit(|ts, _| *ts = parsed);
        if self.selected.is_some_and(|id| self.template(id).is_none()) {
            self.selected = None;
        }
        Ok(n)
    }
}

/// Change state of a template against vanilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateState {
    Vanilla,
    Renamed,
    Modified,
    Added,
}

fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text.as_bytes()).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fm27-newgen-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn edits_track_diffs_undo_and_dirty_state() {
        let mut d = NewgenDesk::default();
        assert_eq!(d.change_count(), 0);
        assert!(!d.is_dirty());
        let id = d.templates[652].id;
        assert!(d.step_field(NewgenField::Weight(id), true));
        assert_eq!(d.template(id).unwrap().weight, 184 + 9);
        assert!(d.commit_text(NewgenField::Mult(id, 0), "1,5"));
        assert!(!d.commit_text(NewgenField::Mult(id, 0), "abc"));
        assert_eq!(d.template_state(d.template(id).unwrap()), TemplateState::Modified);
        let new_id = d.add_template(Some(id)).unwrap();
        assert!(new_id >= 10_000);
        assert!(d.delete_template(0));
        assert_eq!(d.vanilla_diff(), (1, 1, 1, 0));
        assert!(d.set_field(NewgenField::Param(ParamKey::AmrToAml), 20.0));
        assert_eq!(d.change_count(), 4);
        assert!(d.is_dirty());
        for _ in 0..5 {
            d.undo();
        }
        assert_eq!(d.change_count(), 0);
        assert!(d.redo());
        assert!(d.reset_to_vanilla());
        assert_eq!(d.change_count(), 0);
        assert!(!d.set_name(id, "   "), "blank name keeps the generated one");
        assert!(d.set_name(id, "Ailier anglais rapide"));
        assert_eq!(d.template_state(d.template(id).unwrap()), TemplateState::Renamed);
    }

    #[test]
    fn save_and_reload_round_trip_through_app_data_files() {
        let dir = temp_dir("save");
        let (tp, pp) = (dir.join("newgen_templates.csv"), dir.join("newgen_params.cfg"));
        let mut d = NewgenDesk::load_from(tp.clone(), pp.clone());
        let id = d.templates[10].id;
        d.set_name(id, "Mon gardien");
        d.set_field(NewgenField::Weight(id), 7.0);
        d.set_field(NewgenField::Param(ParamKey::LeftFootRightSide), 10.0);
        d.save(Lang::En).unwrap();
        assert!(!d.is_dirty());
        let back = NewgenDesk::load_from(tp.clone(), pp);
        assert_eq!(back.templates, d.templates);
        assert_eq!(back.params, d.params);
        assert!(back.load_warning.is_none());
        fs::write(&tp, "garbage").unwrap();
        let broken = NewgenDesk::load_from(tp, dir.join("missing.cfg"));
        assert!(broken.load_warning.is_some());
        assert_eq!(broken.templates.len(), 1172, "invalid file falls back to vanilla");
        let _ = fs::remove_dir_all(dir);
    }
}
