//! BepInEx settings for the separately installed ANSUiT plugins. No game code is loaded here.
use crate::i18n::{Lang, pick};
use crate::packager::{bepinex_root, write_sibling_cfg};
use anyhow::{Context, Result, bail, ensure};
use fm27_sandbox::patch::compute_file_sha256;
use fm27_tuner_core::newgen::PosCategory;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const MAIN: &str = "com.ansuit.realisticroles.cfg";
const NINE: &str = "com.ansuit.false9ballmagnet.cfg";
const SHOTS: &str = "com.ansuit.realisticlongshots.cfg";

pub const LINES: &[(PosCategory, &[&str])] = &[
    (PosCategory::Gk, &["Goalkeeper", "BallPlayingGoalkeeper", "NoNonsenseGoalkeeper"]),
    (
        PosCategory::CentreBack,
        &[
            "CentreBack",
            "AdvancedCentreBack",
            "BallPlayingCentreBack",
            "NoNonsenseCentreBack",
            "WideCentreBack",
            "OverlappingCentreBack",
        ],
    ),
    (PosCategory::FullBack, &["FullBack", "InsideFullBack"]),
    (PosCategory::WingBack, &["WingBack", "InsideWingBack", "PlaymakingWingBack", "AdvancedWingBack"]),
    (PosCategory::DefMid, &["DefensiveMidfielder", "DeepLyingPlaymaker", "HalfBack"]),
    (
        PosCategory::CentralMid,
        &[
            "BoxToBoxMidfielder",
            "BoxToBoxPlaymaker",
            "CentralMidfielder",
            "WideCentralMidfielder",
            "ChannelMidfielder",
            "MidfieldPlaymaker",
        ],
    ),
    (PosCategory::AttMid, &["AttackingMidfielder", "AdvancedPlaymaker", "FreeRole", "SecondStriker"]),
    (PosCategory::WideMid, &["WideMidfielder"]),
    (PosCategory::Wing, &["Winger", "PlaymakingWinger", "InsideWinger", "InsideForward", "WideForward"]),
    (PosCategory::Striker, &["DeepLyingForward", "CentreForward", "TargetForward", "Poacher", "ChannelForward"]),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum File {
    Roles,
    Nine,
    Shots,
}

impl File {
    pub fn name(self) -> &'static str {
        match self {
            Self::Roles => MAIN,
            Self::Nine => NINE,
            Self::Shots => SHOTS,
        }
    }

    fn defaults(self) -> Vec<Field> {
        let flag = |section, key, on| Field::new(section, key, Value::Flag(on));
        let pct = |section, key, min, max| Field::new(section, key, Value::Percent(100., min, max));
        let metres = |section, key, n, min, max| Field::new(section, key, Value::Metres(n, min, max));
        match self {
            Self::Roles => {
                let mut fields = vec![
                    flag("General", "Enabled", true),
                    pct("General", "RunningSpeed", 50., 150.),
                    pct("General", "KeepMoving", 0., 150.),
                    pct("General", "WingSupport", 0., 150.),
                    pct("General", "Spacing", 0., 150.),
                    pct("General", "CalmPace", 0., 130.),
                    pct("General", "WalkingByPlayer", 0., 100.),
                    pct("General", "ForwardRuns", 0., 200.),
                    pct("General", "RealPlaces", 0., 150.),
                    pct("General", "TimedRuns", 0., 100.),
                    pct("General", "UpWithTheAttack", 0., 150.),
                    flag("General", "StrikersOwnRuns", true),
                    pct("General", "Traits", 0., 200.),
                    pct("Passing", "LookForPlaymakers", 0., 300.),
                    pct("Passing", "LookForFreeRole", 0., 200.),
                    pct("Passing", "LastThirdPatience", 0., 150.),
                    pct("Passing", "PassingStyles", 0., 200.),
                    pct("Passing", "CalmGoalkeeper", 0., 130.),
                ];
                for &(_, keys) in LINES {
                    fields.extend(keys.iter().map(|key| pct("Roles", key, 0., 100.)));
                }
                fields
            }
            Self::Nine => vec![
                flag("General", "Enabled", true),
                flag("General", "OldMovement", false),
                pct("Position", "Strength", 0., 100.),
                metres("Position", "PassLength", 12., 5., 25.),
                pct("Position", "RunningSpeed", 50., 150.),
                pct("Roaming", "Freedom", 0., 100.),
                metres("Roaming", "Width", 30., 5., 34.),
                metres("Roaming", "DropIntoOwnHalf", 15., 0., 40.),
                metres("Roaming", "SideBias", 0., -20., 20.),
                flag("Runs", "LateRunsIntoBox", true),
                pct("Runs", "RunsInBehind", 0., 300.),
                Field::new("TeamMates", "PassPreference", Value::Percent(70., 0., 300.)),
            ],
            Self::Shots => vec![flag("General", "Enabled", true), metres("General", "LongestShot", 35., 20., 100.)],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Value {
    Flag(bool),
    Percent(f32, f32, f32),
    Metres(f32, f32, f32),
}

impl Value {
    fn parse(self, text: &str) -> Result<Self> {
        let mut parsed = self;
        match &mut parsed {
            Self::Flag(b) => *b = text.to_ascii_lowercase().parse()?,
            Self::Percent(n, lo, hi) | Self::Metres(n, lo, hi) => {
                *n = text.parse()?;
                ensure!(*n >= *lo && *n <= *hi, "{text} ∉ [{lo}, {hi}]");
            }
        }
        Ok(parsed)
    }

    fn encode(self) -> String {
        match self {
            Self::Flag(b) => b.to_string(),
            Self::Percent(n, ..) | Self::Metres(n, ..) => n.to_string(),
        }
    }

    pub fn step(&mut self, up: bool) {
        let delta = if up { 1. } else { -1. };
        match self {
            Self::Flag(b) => *b = !*b,
            Self::Percent(n, lo, hi) => *n = (*n + delta * 5.).clamp(*lo, *hi),
            Self::Metres(n, lo, hi) => *n = (*n + delta).clamp(*lo, *hi),
        }
    }
}

pub struct Field {
    pub section: &'static str,
    pub key: &'static str,
    pub value: Value,
    default: Value,
    saved: Value,
    line: Option<usize>,
}

impl Field {
    fn new(section: &'static str, key: &'static str, default: Value) -> Self {
        Self { section, key, value: default, default, saved: default, line: None }
    }

    pub fn dirty(&self) -> bool {
        self.value != self.saved
    }
}

pub struct Document {
    pub fields: Vec<Field>,
    source: Option<String>,
}

fn header(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']')
}

impl Document {
    fn defaults(file: File) -> Self {
        Self { fields: file.defaults(), source: None }
    }

    fn parse(file: File, source: Option<String>) -> Result<Self> {
        let mut doc = Self::defaults(file);
        let mut section = "";
        for (i, line) in source.as_deref().unwrap_or("").trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with(['#', ';']) {
                continue;
            }
            if let Some(s) = header(line) {
                section = s;
                continue;
            }
            let (key, text) = line.split_once('=').with_context(|| format!("{}:{}: key = value", file.name(), i + 1))?;
            if let Some(field) = doc.fields.iter_mut().find(|f| f.section == section && f.key == key.trim()) {
                ensure!(field.line.is_none(), "{}:{}: [{section}] {} × 2", file.name(), i + 1, field.key);
                field.value =
                    field.default.parse(text.trim()).with_context(|| format!("{}:{}: [{section}] {line}", file.name(), i + 1))?;
                field.saved = field.value;
                field.line = Some(i);
            }
        }
        doc.source = source;
        Ok(doc)
    }

    // Update only managed values. BepInEx comments, diagnostics and other keys stay in place.
    fn serialize(&self) -> String {
        let raw = self.source.as_deref().unwrap_or("");
        let nl = if raw.contains("\r\n") { "\r\n" } else { "\n" };
        let mut lines: Vec<_> = raw.trim_start_matches('\u{feff}').lines().map(str::to_owned).collect();
        for f in &self.fields {
            if let Some(i) = f.line
                && f.dirty()
            {
                lines[i] = format!("{} = {}", f.key, f.value.encode());
            }
        }
        for group in self.fields.chunk_by(|a, b| a.section == b.section) {
            let section = group[0].section;
            let mut missing = group.iter().filter(|f| f.line.is_none() && (raw.is_empty() || f.dirty())).peekable();
            if missing.peek().is_none() {
                continue;
            }
            let start = lines.iter().position(|line| header(line) == Some(section)).unwrap_or_else(|| {
                if !lines.is_empty() {
                    lines.push(String::new());
                }
                lines.push(format!("[{section}]"));
                lines.len() - 1
            });
            let at = start + 1;
            lines.splice(at..at, missing.map(|f| format!("{} = {}", f.key, f.value.encode())));
        }
        let bom = if raw.starts_with('\u{feff}') { "\u{feff}" } else { "" };
        format!("{bom}{}{nl}", lines.join(nl))
    }

    pub fn field(&self, key: &str) -> &Field {
        self.fields.iter().find(|f| f.key == key).expect("known plugin key")
    }

    pub fn field_mut(&mut self, key: &str) -> &mut Field {
        self.fields.iter_mut().find(|f| f.key == key).expect("known plugin key")
    }

    pub fn enabled(&self) -> bool {
        self.field("Enabled").value == Value::Flag(true)
    }

    pub fn dirty(&self) -> bool {
        self.fields.iter().any(Field::dirty)
    }

    pub fn is_default(&self) -> bool {
        self.fields.iter().all(|f| f.value == f.default)
    }

    pub fn reset(&mut self) {
        for f in &mut self.fields {
            f.value = f.default;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Plugin {
    Roles,
    Shots,
}

impl Plugin {
    fn files(self) -> &'static [File] {
        match self {
            Self::Roles => &[File::Roles, File::Nine],
            Self::Shots => &[File::Shots],
        }
    }

    fn verify(self, root: &Path, lang: Lang) -> Result<()> {
        let (name, hash) = match self {
            Self::Roles => ("RealisticRoles", "8a9af158152ce5551a37ffae1d681858a17662a90972d3b7420ead305ae33696"),
            Self::Shots => ("RealisticLongShots", "dc182f4cdc07318aa209193ece4cd3b1ababe7a1ecb930cdf0e3ccda791831b3"),
        };
        let plugins = root.join("plugins");
        let dll = format!("{name}.dll");
        let nested = plugins.join(name).join(&dll);
        let flat = plugins.join(&dll);
        let path = match (nested.try_exists()?, flat.try_exists()?) {
            (true, false) => nested,
            (false, true) => flat,
            (false, false) => bail!("{}: {dll}", pick(lang, "未安裝", "未安装", "Not installed", "미설치", "未導入")),
            (true, true) => {
                bail!("{}: {dll}", pick(lang, "重複安裝", "重复安装", "Duplicate plugin", "중복 설치", "重複しています"))
            }
        };
        ensure!(
            compute_file_sha256(&path)? == hash,
            "{}: {dll}",
            pick(lang, "不支援此版本", "不支持此版本", "Unsupported version", "지원하지 않는 버전", "未対応のバージョン")
        );
        Ok(())
    }
}

fn read(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| path.display().to_string()),
    }
}

pub struct RolesDesk {
    docs: [Document; 3],
    pub show_nine: bool,
    pub errors: [Option<String>; 2],
    root: Option<PathBuf>,
}

impl Default for RolesDesk {
    fn default() -> Self {
        Self {
            docs: [File::Roles, File::Nine, File::Shots].map(Document::defaults),
            show_nine: false,
            errors: [None, None],
            root: None,
        }
    }
}

impl RolesDesk {
    pub fn doc(&self, file: File) -> &Document {
        &self.docs[file as usize]
    }

    pub fn doc_mut(&mut self, file: File) -> &mut Document {
        &mut self.docs[file as usize]
    }

    pub fn dirty(&self, plugin: Plugin) -> bool {
        plugin.files().iter().any(|&file| self.doc(file).dirty())
    }

    pub fn preset(&mut self, plugin: Plugin) {
        for &file in plugin.files() {
            self.doc_mut(file).reset();
        }
    }

    pub fn can_save(&self, plugin: Plugin) -> bool {
        cfg!(all(windows, target_arch = "x86_64"))
            && self.root.is_some()
            && self.errors[plugin as usize].is_none()
            && plugin.files().iter().any(|&file| self.doc(file).source.is_none() || self.doc(file).dirty())
    }

    pub fn load(&mut self, game: &Path, discard: bool, lang: Lang) {
        let root = bepinex_root(game);
        if discard || self.root.as_ref() != Some(&root) {
            *self = Self { root: Some(root.clone()), show_nine: self.show_nine, ..Self::default() };
        }
        for plugin in [Plugin::Roles, Plugin::Shots] {
            let result = plugin.verify(&root, lang).and_then(|()| {
                let keep_draft = self.dirty(plugin);
                let mut loaded = Vec::new();
                for &file in plugin.files() {
                    let text = read(&root.join("config").join(file.name()))?;
                    if keep_draft {
                        self.check_snapshot(file, &text, lang)?;
                    } else {
                        loaded.push((file, Document::parse(file, text)?));
                    }
                }
                for (file, doc) in loaded {
                    self.docs[file as usize] = doc;
                }
                Ok(())
            });
            self.errors[plugin as usize] = result.err().map(|e| format!("{e:#}"));
        }
    }

    pub fn save(&mut self, plugin: Plugin, game: &Path, lang: Lang) -> Result<PathBuf> {
        let root = bepinex_root(game);
        ensure!(
            self.root.as_ref() == Some(&root) && self.can_save(plugin),
            "{}",
            pick(
                lang,
                "請重新載入設定",
                "请重新加载设置",
                "Reload the settings first",
                "설정을 다시 불러오세요",
                "設定を再読み込みしてください"
            )
        );
        plugin.verify(&root, lang)?;
        let dir = root.join("config");
        self.publish(plugin, &dir, lang)?;
        Ok(dir)
    }

    fn check_snapshot(&self, file: File, text: &Option<String>, lang: Lang) -> Result<()> {
        ensure!(
            text == &self.doc(file).source,
            "{}: {}",
            file.name(),
            pick(
                lang,
                "檔案已變更，請重新載入",
                "文件已更改，请重新加载",
                "File changed on disk. Reload before saving.",
                "파일이 변경되었습니다. 다시 불러오세요.",
                "ファイルが変更されました。再読み込みしてください。"
            )
        );
        Ok(())
    }

    fn publish(&mut self, plugin: Plugin, dir: &Path, lang: Lang) -> Result<()> {
        let mut changes = Vec::new();
        for &file in plugin.files() {
            let doc = self.doc(file);
            let path = dir.join(file.name());
            self.check_snapshot(file, &read(&path)?, lang)?;
            if doc.dirty() || doc.source.is_none() {
                let next = Document::parse(file, Some(doc.serialize()))?;
                changes.push((file, path, next));
            }
        }
        fs::create_dir_all(dir)?;
        for (index, (_, path, next)) in changes.iter().enumerate() {
            if let Err(e) = write_sibling_cfg(path, next.source.as_deref().expect("serialized config")) {
                // Only Realistic Roles has a second file. Restore the first if that write failed.
                if index == 1 {
                    let (first, dst, written) = &changes[0];
                    ensure!(read(dst)? == written.source, "{e}; {}: concurrent change, not rolled back", dst.display());
                    match &self.doc(*first).source {
                        Some(old) => write_sibling_cfg(dst, old),
                        None => fs::remove_file(dst),
                    }
                    .with_context(|| format!("{e}; rollback: {}", dst.display()))?;
                }
                return Err(e).with_context(|| path.display().to_string());
            }
        }
        for (file, _, next) in changes {
            self.docs[file as usize] = next;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_resets_both_role_files_without_changing_lobs_or_unmanaged_entries() {
        let mut desk = RolesDesk::default();
        let main = "\u{feff}## custom\r\n[General]\r\nEnabled = false\r\nAllowUnverifiedBuilds = false\r\n\
                            [Roles]\r\nPoacher = 42.5\r\n[Diagnostics]\r\nDetailedLog = true\r\n[Other]\r\nPoacher = 5\r\n";
        *desk.doc_mut(File::Roles) = Document::parse(File::Roles, Some(main.into())).unwrap();
        *desk.doc_mut(File::Nine) = Document::parse(
            File::Nine,
            Some("[General]\nEnabled = false\n[Position]\nPassLength = 20\n[Roaming]\nSideBias = -10\n".into()),
        )
        .unwrap();
        desk.doc_mut(File::Shots).field_mut("Enabled").value = Value::Flag(false);
        desk.doc_mut(File::Shots).field_mut("LongestShot").value.step(true);
        desk.preset(Plugin::Roles);
        let rendered = desk.doc(File::Roles).serialize();
        assert_eq!(rendered, main.replace("Enabled = false", "Enabled = true").replace("42.5", "100"));
        let nine = desk.doc(File::Nine).serialize();
        assert!(nine.contains("Enabled = true") && nine.contains("PassLength = 12") && nine.contains("SideBias = 0"));
        let shots = desk.doc(File::Shots).serialize();
        assert!(shots.contains("Enabled = false") && shots.contains("LongestShot = 36"));
    }

    #[test]
    fn edited_partial_configs_round_trip_and_invalid_values_are_rejected() {
        let mut doc = Document::parse(File::Roles, Some("[General]\nTraits = 157.5\n".into())).unwrap();
        doc.field_mut("RunningSpeed").value.step(false);
        doc.field_mut("LookForFreeRole").value.step(true);
        doc.field_mut("FreeRole").value.step(false);
        let text = doc.serialize();
        assert_eq!(text.matches("[General]").count(), 1);
        assert!(text.contains("[Passing]\nLookForFreeRole = 105") && text.contains("[Roles]\nFreeRole = 95"));
        let loaded = Document::parse(File::Roles, Some(text)).unwrap();
        assert!(!loaded.dirty());
        for f in &doc.fields {
            assert_eq!(loaded.field(f.key).value, f.value);
        }
        for bad in [
            "[Roles]\nPoacher = 5\nPoacher = 6",
            "[General]\nRunningSpeed = 49",
            "[General]\nTraits = NaN",
            "[General]\nEnabled = yes",
            "[Passing]\nLookForPlaymakers = 301",
        ] {
            assert!(Document::parse(File::Roles, Some(bad.into())).is_err(), "{bad}");
        }
        assert!(Document::parse(File::Shots, Some("[General]\nLongestShot = 19".into())).is_err());
        assert!(Document::parse(File::Nine, Some("[Roaming]\nSideBias = -21".into())).is_err());
    }

    #[test]
    fn saving_roles_checks_both_snapshots_and_rolls_back_a_failed_second_write() {
        let dir = std::env::temp_dir().join(format!("fm27-role-conflict-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut desk = RolesDesk::default();
        desk.publish(Plugin::Roles, &dir, Lang::En).unwrap();
        let main = fs::read_to_string(dir.join(MAIN)).unwrap();
        let nine = fs::read_to_string(dir.join(NINE)).unwrap();
        let roles = main.split_once("[Roles]").unwrap().1;
        assert_eq!(roles.lines().filter(|line| line.ends_with(" = 100")).count(), 39);
        assert!(!roles.contains("FalseNine") && nine.contains("[TeamMates]\nPassPreference = 70"));
        assert!(!dir.join(SHOTS).exists());
        desk.doc_mut(File::Roles).field_mut("Traits").value.step(true);
        desk.doc_mut(File::Nine).field_mut("Strength").value.step(false);
        fs::write(dir.join(NINE), "# other editor").unwrap();
        assert!(desk.publish(Plugin::Roles, &dir, Lang::En).is_err());
        assert_eq!(fs::read_to_string(dir.join(MAIN)).unwrap(), main);
        assert_eq!(fs::read_to_string(dir.join(NINE)).unwrap(), "# other editor");
        fs::write(dir.join(NINE), &nine).unwrap();
        let obstacle = dir.join(NINE).with_extension("cfg.tmp");
        fs::create_dir(&obstacle).unwrap();
        assert!(desk.publish(Plugin::Roles, &dir, Lang::En).is_err());
        assert_eq!(fs::read_to_string(dir.join(MAIN)).unwrap(), main);
        assert!(desk.dirty(Plugin::Roles));
        fs::remove_dir(obstacle).unwrap();
        desk.publish(Plugin::Roles, &dir, Lang::En).unwrap();
        assert!(!desk.dirty(Plugin::Roles));
        assert_eq!(fs::read_to_string(dir.join(NINE)).unwrap(), nine.replace("Strength = 100", "Strength = 95"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    #[test]
    #[ignore = "set FM27_ROLES_ZIP to the local RealisticRoles1.0.zip"]
    fn installed_plugins_are_checked_independently_before_writing() {
        let game = std::env::temp_dir().join(format!("fm27-role-plugins-{}", std::process::id()));
        fs::create_dir(&game).unwrap();
        let root = bepinex_root(&game);
        let mut archive = zip::ZipArchive::new(fs::File::open(std::env::var_os("FM27_ROLES_ZIP").unwrap()).unwrap()).unwrap();
        let mut desk = RolesDesk::default();
        for name in ["RealisticRoles", "RealisticLongShots"] {
            let folder = root.join("plugins").join(name);
            fs::create_dir_all(&folder).unwrap();
            let mut member = archive.by_name(&format!("{name}/{name}.dll")).unwrap();
            std::io::copy(&mut member, &mut fs::File::create(folder.join(format!("{name}.dll"))).unwrap()).unwrap();
            desk.load(&game, false, Lang::En);
            assert!(desk.can_save(Plugin::Roles));
            assert_eq!(desk.can_save(Plugin::Shots), name == "RealisticLongShots");
        }
        desk.doc_mut(File::Nine).field_mut("Width").value.step(false);
        desk.load(&game, false, Lang::En);
        let dir = desk.save(Plugin::Roles, &game, Lang::En).unwrap();
        assert!(fs::read_to_string(dir.join(NINE)).unwrap().contains("Width = 29"));
        assert!(!dir.join(SHOTS).exists());
        desk.save(Plugin::Shots, &game, Lang::En).unwrap();
        assert!(fs::read_to_string(dir.join(SHOTS)).unwrap().contains("LongestShot = 35"));
        desk.preset(Plugin::Roles);
        fs::write(root.join("plugins").join("RealisticRoles").join("RealisticRoles.dll"), b"other version").unwrap();
        assert!(desk.save(Plugin::Roles, &game, Lang::En).is_err());
        assert!(fs::read_to_string(dir.join(NINE)).unwrap().contains("Width = 29"));
        fs::remove_dir_all(game).unwrap();
    }
}
