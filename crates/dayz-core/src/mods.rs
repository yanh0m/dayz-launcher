//! Installed mods: Steam Workshop content only.
//!
//! The launcher never moves or patches mod files. It reads the Workshop cache
//! (`steamapps/workshop/content/221100/<id>`), keeps a persistent
//! enable/load-order list and passes absolute mod paths to DayZ via `-mod=`.
//! `!Workshop` copies and loose `@mod` folders are not listed: the mod list
//! shows Workshop items only.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::rules::ServerRules;
use crate::steam::GameInstall;
use crate::util;

/// Steam Workshop file id (a.k.a. `publishedid`).
pub type ModId = u64;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum ModSource {
    /// `steamapps/workshop/content/221100/<id>`
    Workshop,
    /// `DayZ/!Workshop/<name>` (what the official launcher links)
    GameFolder,
    /// `<DayZ>/@Name`
    Local,
}

impl ModSource {
    /// English label for the CLI. `!Workshop` copies are deliberately blank:
    /// the launcher no longer advertises a "game folder" source, the mod list
    /// just shows installed mods. Callers print `-` when this is empty.
    pub fn label(self) -> &'static str {
        match self {
            ModSource::Workshop => "Workshop",
            ModSource::GameFolder => "",
            ModSource::Local => "Local",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledMod {
    pub id: u64,
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub updated: u64,
    pub source: ModSource,
    pub enabled: bool,
    pub order: usize,
}

impl InstalledMod {
    pub fn key(&self) -> String {
        path_key(&self.path)
    }
}

pub fn path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModSetting {
    pub key: String,
    pub id: u64,
    pub name: String,
    pub enabled: bool,
    pub order: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModSettings {
    pub entries: Vec<ModSetting>,
}

impl ModSettings {
    pub fn entry(&self, key: &str) -> Option<&ModSetting> {
        self.entries.iter().find(|e| e.key == key)
    }

    pub fn is_enabled(&self, key: &str) -> bool {
        self.entry(key).map(|e| e.enabled).unwrap_or(true)
    }

    pub fn order_of(&self, key: &str) -> usize {
        self.entry(key).map(|e| e.order).unwrap_or(usize::MAX)
    }

    pub fn set_enabled(&mut self, key: &str, enabled: bool) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) {
            entry.enabled = enabled;
        }
    }

    /// Add newly discovered mods and renumber the order deterministically.
    pub fn sync(&mut self, mods: &[InstalledMod]) {
        for module in mods {
            let key = module.key();
            if !self.entries.iter().any(|e| e.key == key) {
                self.entries.push(ModSetting {
                    key,
                    id: module.id,
                    name: module.name.clone(),
                    enabled: true,
                    order: self.entries.len(),
                });
            }
        }
        self.entries
            .retain(|entry| mods.iter().any(|m| m.key() == entry.key));
        self.normalize(mods);
    }

    fn normalize(&mut self, mods: &[InstalledMod]) {
        // Keep the user's order, but make it a dense 0..n sequence.
        let mut sorted: Vec<ModSetting> = std::mem::take(&mut self.entries);
        sorted.sort_by_key(|e| e.order);
        for (index, entry) in sorted.iter_mut().enumerate() {
            entry.order = index;
            if let Some(module) = mods.iter().find(|m| m.key() == entry.key) {
                entry.name = module.name.clone();
                entry.id = module.id;
            }
        }
        self.entries = sorted;
    }

    pub fn move_entry(&mut self, key: &str, delta: i32) -> bool {
        let Some(index) = self.entries.iter().position(|e| e.key == key) else {
            return false;
        };
        let target = index as i32 + delta;
        if target < 0 || target as usize >= self.entries.len() {
            return false;
        }
        let target = target as usize;
        self.entries.swap(index, target);
        for (i, entry) in self.entries.iter_mut().enumerate() {
            entry.order = i;
        }
        true
    }

    pub fn enabled_keys(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| e.enabled)
            .map(|e| e.key.clone())
            .collect()
    }
}

#[derive(Clone, Debug, Default)]
pub struct ModLibrary {
    pub mods: Vec<InstalledMod>,
    pub workshop_dir: Option<PathBuf>,
    pub scanned_at: u64,
}

impl ModLibrary {
    pub fn scan(install: &GameInstall, settings: &ModSettings) -> Self {
        let workshop_dir = install.workshop_dir();
        let mut mods = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        // Steam records the downloaded Workshop revision per item; it is the
        // most reliable \"what version do I have\" marker, so prefer it over the
        // folder mtime (which SteamCMD only bumps when files are added).
        let manifest_times = workshop_manifest_times(&workshop_dir);

        if workshop_dir.is_dir() {
            for entry in read_dirs(&workshop_dir) {
                let Some(id) = entry
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .and_then(|n| n.parse::<u64>().ok())
                else {
                    continue;
                };
                let meta = read_mod_meta(&entry);
                let name = meta
                    .name
                    .clone()
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| format!("Workshop {id}"));
                push_mod(
                    &mut mods,
                    &mut seen,
                    InstalledMod {
                        id,
                        name,
                        size: dir_size(&entry),
                        updated: manifest_times
                            .get(&id)
                            .copied()
                            .filter(|t| *t > 0)
                            .unwrap_or_else(|| modified_unix(&entry)),
                        path: entry,
                        source: ModSource::Workshop,
                        enabled: true,
                        order: 0,
                    },
                );
            }
        }

        // Only Steam Workshop content (`steamapps/workshop/content/221100/<id>`)
        // is listed. `!Workshop` copies and dropped-in `@mods` folders are
        // ignored: the mod list shows Workshop subscriptions only.

        for module in mods.iter_mut() {
            module.enabled = settings.is_enabled(&module.key());
        }
        mods.sort_by(|a, b| {
            settings
                .order_of(&a.key())
                .cmp(&settings.order_of(&b.key()))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        for (index, module) in mods.iter_mut().enumerate() {
            module.order = index;
        }

        Self {
            mods,
            workshop_dir: workshop_dir.is_dir().then_some(workshop_dir),
            scanned_at: util::now_unix(),
        }
    }

    pub fn total_size(&self) -> u64 {
        self.mods.iter().map(|m| m.size).sum()
    }

    pub fn enabled(&self) -> Vec<&InstalledMod> {
        self.mods.iter().filter(|m| m.enabled).collect()
    }

    pub fn mod_paths(&self) -> Vec<PathBuf> {
        self.mods
            .iter()
            .filter(|m| m.enabled)
            .map(|m| m.path.clone())
            .collect()
    }

    pub fn find(&self, id: u64) -> Option<&InstalledMod> {
        self.mods.iter().find(|m| m.id == id && id != 0)
    }

    pub fn by_key(&self, key: &str) -> Option<&InstalledMod> {
        self.mods.iter().find(|m| m.key() == key)
    }
}

fn push_mod(mods: &mut Vec<InstalledMod>, seen: &mut HashSet<String>, module: InstalledMod) {
    let key = module.key();
    if seen.insert(key) {
        mods.push(module);
    }
}

fn read_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

#[derive(Clone, Debug, Default)]
pub struct ModMeta {
    pub name: Option<String>,
    pub published_id: Option<u64>,
}

/// Reads `meta.cpp` / `mod.cpp` written by the DayZ modules.
/// Example: `name = "Community Framework"; publishedid = 1559212036;`
pub fn read_mod_meta(dir: &Path) -> ModMeta {
    for file in ["meta.cpp", "mod.cpp", "Meta.cpp", "Mod.cpp"] {
        let path = dir.join(file);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let meta = parse_meta(&text);
        if meta.name.is_some() || meta.published_id.is_some() {
            return meta;
        }
    }
    ModMeta::default()
}

pub fn parse_meta(text: &str) -> ModMeta {
    let mut meta = ModMeta::default();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("//") || line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim().trim_end_matches(';').trim();
        let value = value.trim_matches('"');
        match key.as_str() {
            "name" => meta.name = Some(value.to_string()),
            "publishedid" | "published_id" | "workshopid" => {
                meta.published_id = value.parse().ok();
            }
            _ => {}
        }
    }
    meta
}

/// `timeupdated` stamps Steam recorded in `appworkshop_<app>.acf`.
///
/// The file lives in `steamapps/workshop/`, next to the `content/<app>` folder
/// the scans walk. When Steam (or SteamCMD) writes an item it stores the
/// Workshop `time_updated` it downloaded, which is exactly what the server
/// browser needs to tell an outdated copy from an up-to-date one.
pub fn workshop_manifest_times(workshop_dir: &Path) -> HashMap<u64, u64> {
    let Some(workshop) = workshop_dir.parent().and_then(|p| p.parent()) else {
        return HashMap::new();
    };
    let path = workshop.join(format!(
        "appworkshop_{}.acf",
        crate::DAYZ_WORKSHOP_APP_ID
    ));
    match fs::read_to_string(&path) {
        Ok(text) => parse_workshop_manifest(&text),
        Err(_) => HashMap::new(),
    }
}

/// Parse the `WorkshopItemsInstalled` block of an `appworkshop_*.acf`.
pub fn parse_workshop_manifest(text: &str) -> HashMap<u64, u64> {
    let mut out = HashMap::new();
    let Ok(root) = crate::vdf::parse(text) else {
        return out;
    };
    let Some(installed) = root
        .get("AppWorkshop")
        .and_then(|w| w.get_map("WorkshopItemsInstalled"))
    else {
        return out;
    };
    for (key, value) in installed {
        let Ok(id) = key.trim().parse::<u64>() else {
            continue;
        };
        let stamp = value
            .get_str("timeupdated")
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        if stamp > 0 {
            out.insert(id, stamp);
        }
    }
    out
}

fn modified_unix(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Recursive size, following no symlinks and capped to keep the UI responsive.
pub fn dir_size(path: &Path) -> u64 {
    fn walk(path: &Path, budget: &mut u32) -> u64 {
        if *budget == 0 {
            return 0;
        }
        *budget -= 1;
        let Ok(meta) = fs::symlink_metadata(path) else {
            return 0;
        };
        if meta.file_type().is_symlink() {
            return 0;
        }
        if meta.is_file() {
            return meta.len();
        }
        if !meta.is_dir() {
            return 0;
        }
        let Ok(entries) = fs::read_dir(path) else {
            return 0;
        };
        let mut total = 0;
        for entry in entries.flatten() {
            total += walk(&entry.path(), budget);
            if *budget == 0 {
                break;
            }
        }
        total
    }
    let mut budget = 50_000;
    walk(path, &mut budget)
}

/// Required/installed/missing mods for one server.
#[derive(Clone, Debug, Default)]
pub struct ModPlan {
    pub required: Vec<(u64, String)>,
    pub installed: Vec<u64>,
    pub missing: Vec<(u64, String)>,
    pub disabled: Vec<u64>,
    /// True when the server did not publish its mod list.
    pub unknown: bool,
}

impl ModPlan {
    pub fn is_ready(&self) -> bool {
        self.unknown || (self.missing.is_empty() && self.disabled.is_empty())
    }

    pub fn summary(&self) -> String {
        if self.unknown {
            return "Mod list not published by the server".to_string();
        }
        if self.required.is_empty() {
            return "Vanilla server".to_string();
        }
        format!(
            "{} required · {} installed · {} missing · {} disabled",
            self.required.len(),
            self.installed.len(),
            self.missing.len(),
            self.disabled.len()
        )
    }
}

pub fn plan_for_server(rules: Option<&ServerRules>, library: &ModLibrary) -> ModPlan {
    let Some(rules) = rules else {
        return ModPlan {
            unknown: true,
            ..Default::default()
        };
    };
    let required: Vec<(u64, String)> = rules
        .mods
        .iter()
        .filter(|m| m.workshop_id > 0)
        .map(|m| (m.workshop_id, m.name.clone()))
        .collect();
    if required.is_empty() {
        return ModPlan::default();
    }
    let mut plan = ModPlan {
        required: required.clone(),
        ..Default::default()
    };
    for (id, name) in required {
        match library.mods.iter().find(|m| m.id == id) {
            Some(module) if module.enabled => plan.installed.push(id),
            Some(_) => {
                plan.installed.push(id);
                plan.disabled.push(id);
            }
            None => plan.missing.push((id, name)),
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dayz-mods-{name}-{}-{}",
            std::process::id(),
            util::now_unix()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_install(base: &Path) -> GameInstall {
        let root = base.join("steamapps/common/DayZ");
        fs::create_dir_all(&root).unwrap();
        GameInstall {
            app_id: 221100,
            name: "DayZ".into(),
            root,
            library: base.to_path_buf(),
            ..Default::default()
        }
    }

    #[test]
    fn scans_workshop_mods_only() {
        let base = temp_base("scan");
        let install = fake_install(&base);

        let cf = install.workshop_dir().join("1559212036");
        fs::create_dir_all(cf.join("addons")).unwrap();
        fs::write(cf.join("meta.cpp"), "name = \"Community Framework\";\npublishedid = 1559212036;").unwrap();
        fs::write(cf.join("addons/thing.pbo"), vec![0u8; 2048]).unwrap();

        let local = install.root.join("@MyLocalMod");
        fs::create_dir_all(&local).unwrap();
        fs::write(local.join("config.cpp"), "class CfgPatches {};").unwrap();
        // A `!Workshop` copy is not Steam Workshop content either.
        let loose = install.local_workshop_dir().join("LooseCopy");
        fs::create_dir_all(&loose).unwrap();
        fs::write(loose.join("config.cpp"), "class CfgPatches {};").unwrap();

        let settings = ModSettings::default();
        let library = ModLibrary::scan(&install, &settings);
        assert_eq!(library.mods.len(), 1);
        let cf = library.find(1559212036).unwrap();
        assert_eq!(cf.name, "Community Framework");
        assert!(cf.size >= 2048, "size was {}", cf.size);
        assert_eq!(cf.source, ModSource::Workshop);
        assert!(!library.mods.iter().any(|m| m.name == "MyLocalMod"));
        assert!(library.mods.iter().all(|m| m.source == ModSource::Workshop));

        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn respects_order_and_enabled_flags() {
        let base = temp_base("order");
        let install = fake_install(&base);
        for id in [111u64, 222] {
            let dir = install.workshop_dir().join(id.to_string());
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("meta.cpp"), format!("name = \"Mod {id}\";")).unwrap();
        }
        let mut settings = ModSettings::default();
        let library = ModLibrary::scan(&install, &settings);
        settings.sync(&library.mods);
        let key222 = library.find(222).unwrap().key();
        assert!(settings.move_entry(&key222, -1));
        settings.set_enabled(&key222, false);

        let library = ModLibrary::scan(&install, &settings);
        assert_eq!(library.mods[0].id, 222);
        assert!(!library.mods[0].enabled);
        assert_eq!(library.mod_paths().len(), 1);

        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn parses_meta_files() {
        let meta = parse_meta("// comment\nname = \"DayZ-Expansion-Core\";\npublishedid = 1564026768;");
        assert_eq!(meta.name.as_deref(), Some("DayZ-Expansion-Core"));
        assert_eq!(meta.published_id, Some(1564026768));
    }

    #[test]
    fn plans_required_mods() {
        let mut rules = ServerRules::default();
        rules.mods = vec![
            crate::rules::DayzMod {
                hash: 1,
                workshop_id: 111,
                name: "CF".into(),
            },
            crate::rules::DayzMod {
                hash: 2,
                workshop_id: 222,
                name: "Expansion".into(),
            },
        ];
        let library = ModLibrary {
            mods: vec![InstalledMod {
                id: 111,
                name: "CF".into(),
                path: PathBuf::from("C:/mods/111"),
                size: 0,
                updated: 0,
                source: ModSource::Workshop,
                enabled: true,
                order: 0,
            }],
            ..Default::default()
        };
        let plan = plan_for_server(Some(&rules), &library);
        assert_eq!(plan.installed, vec![111]);
        assert_eq!(plan.missing.len(), 1);
        assert_eq!(plan.missing[0].0, 222);
        assert!(!plan.is_ready());

        let unknown = plan_for_server(None, &library);
        assert!(unknown.unknown);
        assert!(unknown.is_ready());
    }

    #[test]
    fn parses_workshop_manifest_times() {
        let text = "\"AppWorkshop\"\n{\n\t\"appid\"\t\t\"221100\"\n\t\"WorkshopItemsInstalled\"\n\t{\n\t\t\"1559212036\"\n\t\t{\n\t\t\t\"size\"\t\t\"538560\"\n\t\t\t\"timeupdated\"\t\t\"1700000000\"\n\t\t\t\"manifest\"\t\t\"123\"\n\t\t}\n\t\t\"42\"\n\t\t{\n\t\t\t\"size\"\t\t\"1\"\n\t\t\t\"timeupdated\"\t\t\"0\"\n\t\t}\n\t}\n\t\"WorkshopItemDetails\"\n\t{\n\t}\n}\n";
        let times = parse_workshop_manifest(text);
        assert_eq!(times.get(&1559212036), Some(&1_700_000_000));
        assert_eq!(times.get(&42), None, "a zero stamp means unknown");
        assert_eq!(times.len(), 1);
    }

    #[test]
    fn scan_uses_the_manifest_stamp_instead_of_the_folder_mtime() {
        let base = temp_base("manifest");
        let install = fake_install(&base);
        let item = install.workshop_dir().join("1559212036");
        fs::create_dir_all(&item).unwrap();
        let workshop = install
            .workshop_dir()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        fs::write(
            workshop.join("appworkshop_221100.acf"),
            "\"AppWorkshop\"\n{\n\t\"appid\"\t\t\"221100\"\n\t\"WorkshopItemsInstalled\"\n\t{\n\t\t\"1559212036\"\n\t\t{\n\t\t\t\"timeupdated\"\t\t\"1650000000\"\n\t\t}\n\t}\n}\n",
        )
        .unwrap();

        let library = ModLibrary::scan(&install, &ModSettings::default());
        let module = library.find(1559212036).expect("workshop item scanned");
        assert_eq!(
            module.updated, 1_650_000_000,
            "the manifest stamp beats the folder mtime"
        );
        assert_eq!(workshop_manifest_times(&install.workshop_dir()).len(), 1);
        let _ = fs::remove_dir_all(&base);
    }
}
