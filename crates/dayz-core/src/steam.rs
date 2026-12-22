//! Steam and DayZ installation discovery.
//!
//! Resolution order: explicit override, registry (`SteamPath`), environment,
//! then the usual install locations. Library folders come from
//! `steamapps/libraryfolders.vdf` and app metadata from
//! `steamapps/appmanifest_<appid>.acf`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
#[cfg(any(not(windows), test))]
use crate::util;
use crate::vdf;

pub const DAYZ_APP_ID: u32 = 221100;
pub const DAYZ_EXPERIMENTAL_APP_ID: u32 = 1024020;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    pub path: PathBuf,
    pub apps: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct SteamInstall {
    pub root: PathBuf,
    pub libraries: Vec<Library>,
}

#[derive(Debug, Clone, Default)]
pub struct GameInstall {
    pub app_id: u32,
    pub name: String,
    pub root: PathBuf,
    pub library: PathBuf,
    pub build_id: String,
    pub size_on_disk: u64,
    pub last_updated: u64,
    pub state_flags: u32,
    pub experimental: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppManifest {
    pub app_id: u32,
    pub name: String,
    pub install_dir: String,
    pub build_id: String,
    pub size_on_disk: u64,
    pub last_updated: u64,
    pub state_flags: u32,
}

impl GameInstall {
    /// DayZ ships `DayZ_x64.exe`; the diagnostic build is called `DayZDiag_x64.exe`.
    pub fn executable(&self) -> PathBuf {
        for name in ["DayZ_x64.exe", "DayZDiag_x64.exe", "DayZ_x64"] {
            let candidate = self.root.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
        self.root.join("DayZ_x64.exe")
    }

    /// BattlEye aware launcher shim, used for direct (non Steam) starts.
    pub fn battleye_launcher(&self) -> Option<PathBuf> {
        let candidate = self.root.join("DayZ_BE.exe");
        candidate.is_file().then_some(candidate)
    }

    pub fn is_installed(&self) -> bool {
        self.root.is_dir()
    }

    pub fn workshop_dir(&self) -> PathBuf {
        self.library
            .join("steamapps")
            .join("workshop")
            .join("content")
            .join(DAYZ_APP_ID.to_string())
    }

    /// Mods can also live next to the game in `!Workshop` or `@Mod` folders.
    pub fn local_workshop_dir(&self) -> PathBuf {
        self.root.join("!Workshop")
    }

    pub fn app_manifest_path(&self) -> PathBuf {
        self.library
            .join("steamapps")
            .join(format!("appmanifest_{}.acf", self.app_id))
    }

    pub fn display_name(&self) -> String {
        if self.name.is_empty() {
            if self.experimental {
                "DayZ Experimental".to_string()
            } else {
                "DayZ".to_string()
            }
        } else {
            self.name.clone()
        }
    }
}

impl SteamInstall {
    pub fn load(root: &Path) -> Option<Self> {
        let root = normalize_root(root);
        let steamapps = find_child(&root, "steamapps")?;
        if !steamapps.is_dir() {
            return None;
        }
        let mut libraries = Vec::new();
        let mut seen = Vec::new();
        libraries.push(Library {
            path: root.clone(),
            apps: scan_library_apps(&root),
        });
        seen.push(root.clone());

        let library_file = steamapps.join("libraryfolders.vdf");
        if let Ok(text) = fs::read_to_string(&library_file) {
            for path in parse_library_folders(&text, &root) {
                let normalized = normalize_root(&path);
                if seen.iter().any(|p| p == &normalized) {
                    continue;
                }
                seen.push(normalized.clone());
                libraries.push(Library {
                    path: normalized.clone(),
                    apps: scan_library_apps(&normalized),
                });
            }
        }
        Some(SteamInstall { root, libraries })
    }

    pub fn steam_executable(&self) -> PathBuf {
        #[cfg(windows)]
        let candidates = ["steam.exe", "Steam.exe"];
        #[cfg(not(windows))]
        let candidates = ["steam.sh", "steam"];

        for name in candidates {
            let candidate = self.root.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
        self.root.join(candidates[0])
    }

    pub fn find_app(&self, app_id: u32) -> Option<GameInstall> {
        for library in &self.libraries {
            let manifest_path = library
                .path
                .join("steamapps")
                .join(format!("appmanifest_{app_id}.acf"));
            let Ok(text) = fs::read_to_string(&manifest_path) else {
                continue;
            };
            let Some(manifest) = parse_app_manifest(&text) else {
                continue;
            };
            let root = library
                .path
                .join("steamapps")
                .join("common")
                .join(&manifest.install_dir);
            return Some(GameInstall {
                app_id: manifest.app_id.max(app_id),
                name: manifest.name,
                root,
                library: library.path.clone(),
                build_id: manifest.build_id,
                size_on_disk: manifest.size_on_disk,
                last_updated: manifest.last_updated,
                state_flags: manifest.state_flags,
                experimental: app_id == DAYZ_EXPERIMENTAL_APP_ID,
            });
        }
        // Fall back to known folder names when the manifest is missing/corrupt.
        for library in &self.libraries {
            for (dir, experimental) in [("DayZ", false), ("DayZ Exp", true)] {
                if experimental != (app_id == DAYZ_EXPERIMENTAL_APP_ID) {
                    continue;
                }
                let candidate = library.path.join("steamapps").join("common").join(dir);
                if candidate.is_dir() {
                    return Some(GameInstall {
                        app_id,
                        name: if experimental { "DayZ Experimental" } else { "DayZ" }.to_string(),
                        root: candidate,
                        library: library.path.clone(),
                        ..Default::default()
                    });
                }
            }
        }
        None
    }

    pub fn find_dayz(&self) -> Option<GameInstall> {
        self.find_app(DAYZ_APP_ID)
    }

    pub fn find_dayz_experimental(&self) -> Option<GameInstall> {
        self.find_app(DAYZ_EXPERIMENTAL_APP_ID)
    }

    pub fn all_dayz(&self) -> Vec<GameInstall> {
        [DAYZ_APP_ID, DAYZ_EXPERIMENTAL_APP_ID]
            .iter()
            .filter_map(|id| self.find_app(*id))
            .filter(|install| install.is_installed())
            .collect()
    }

    /// Where Steam keeps Workshop content for DayZ (any library).
    pub fn workshop_content_dir(&self) -> Option<PathBuf> {
        for library in &self.libraries {
            let dir = library
                .path
                .join("steamapps")
                .join("workshop")
                .join("content")
                .join(DAYZ_APP_ID.to_string());
            if dir.is_dir() {
                return Some(dir);
            }
        }
        None
    }
}

/// Locate Steam without a user supplied path.
pub fn detect() -> Option<SteamInstall> {
    detect_with(None)
}

pub fn detect_with(override_root: Option<&Path>) -> Option<SteamInstall> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(root) = override_root {
        candidates.push(root.to_path_buf());
    }
    if let Ok(root) = std::env::var("STEAM_ROOT") {
        if !root.trim().is_empty() {
            candidates.push(PathBuf::from(root));
        }
    }
    if let Some(root) = platform_steam_path() {
        candidates.push(root);
    }
    candidates.extend(default_steam_paths());

    for candidate in candidates {
        if let Some(steam) = SteamInstall::load(&candidate) {
            return Some(steam);
        }
    }
    None
}

fn normalize_root(root: &Path) -> PathBuf {
    let text = root.to_string_lossy();
    let trimmed = text.trim_end_matches(['/', '\\']);
    let mut path = PathBuf::from(trimmed);
    if path
        .file_name()
        .map(|name| name.to_string_lossy().eq_ignore_ascii_case("steamapps"))
        .unwrap_or(false)
    {
        if let Some(parent) = path.parent() {
            path = parent.to_path_buf();
        }
    }
    path
}

fn find_child(dir: &Path, name: &str) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.exists() {
        return Some(direct);
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_string_lossy()
            .eq_ignore_ascii_case(name)
        {
            return Some(entry.path());
        }
    }
    None
}

fn scan_library_apps(library: &Path) -> Vec<u32> {
    let mut apps = Vec::new();
    let Some(steamapps) = find_child(library, "steamapps") else {
        return apps;
    };
    let Ok(entries) = fs::read_dir(steamapps) else {
        return apps;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(rest) = name.strip_prefix("appmanifest_") {
            if let Some(id) = rest.strip_suffix(".acf") {
                if let Ok(id) = id.parse::<u32>() {
                    apps.push(id);
                }
            }
        }
    }
    apps.sort_unstable();
    apps
}

pub fn parse_library_folders(text: &str, _steam_root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(root) = vdf::parse(text) else {
        return out;
    };
    let Some(map) = root.get_map("libraryfolders") else {
        return out;
    };
    for (key, value) in map {
        let path = match value {
            // Modern format: "0" { "path" "D:\\SteamLibrary" ... }
            vdf::Vdf::Map(_) => value.get_str("path").map(|p| p.to_string()),
            // Legacy format: "1" "D:\\SteamLibrary" (numbers only, the same
            // block also holds "TimeNextStatsReport" and friends).
            vdf::Vdf::Str(path) => {
                if key.chars().all(|c| c.is_ascii_digit()) {
                    Some(path.clone())
                } else {
                    None
                }
            }
        };
        if let Some(path) = path {
            if !path.trim().is_empty() {
                out.push(PathBuf::from(path));
            }
        }
    }
    out
}

pub fn parse_app_manifest(text: &str) -> Option<AppManifest> {
    let root = vdf::parse(text).ok()?;
    let state = root.get("AppState")?;
    let get = |key: &str| state.get_str(key).unwrap_or_default().to_string();
    Some(AppManifest {
        app_id: get("appid").parse().unwrap_or(DAYZ_APP_ID),
        name: get("name"),
        install_dir: get("installdir"),
        build_id: get("buildid"),
        size_on_disk: get("SizeOnDisk").parse().unwrap_or(0),
        last_updated: get("LastUpdated").parse().unwrap_or(0),
        state_flags: get("StateFlags").parse().unwrap_or(0),
    })
}

#[cfg(windows)]
fn platform_steam_path() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    for (key, value) in [
        (r"HKCU\Software\Valve\Steam", "SteamPath"),
        (r"HKLM\SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
    ] {
        let output = Command::new("reg")
            .args(["query", key, "/v", value])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let Ok(output) = output else { continue };
        if !output.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if let Some(pos) = line.find("REG_SZ") {
                let path = line[pos + "REG_SZ".len()..].trim();
                if !path.is_empty() {
                    return Some(PathBuf::from(path.replace('/', "\\")));
                }
            }
        }
    }
    None
}

#[cfg(not(windows))]
fn platform_steam_path() -> Option<PathBuf> {
    None
}

fn default_steam_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        for env in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Ok(base) = std::env::var(env) {
                out.push(PathBuf::from(base).join("Steam"));
            }
        }
        out.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
        out.push(PathBuf::from(r"C:\Program Files\Steam"));
        out.push(PathBuf::from(r"D:\Steam"));
        out.push(PathBuf::from(r"D:\SteamLibrary"));
    }
    #[cfg(not(windows))]
    {
        if let Some(home) = util::home_dir() {
            out.push(home.join(".steam").join("steam"));
            out.push(home.join(".local").join("share").join("Steam"));
            out.push(home.join(".steam").join("root"));
            out.push(
                home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = util::home_dir() {
            out.push(home.join("Library/Application Support/Steam"));
        }
    }
    out
}

/// Best effort install check used by diagnostics.
pub fn validate_install(install: &GameInstall) -> Result<()> {
    if !install.root.is_dir() {
        return Err(Error::not_found(format!(
            "DayZ folder does not exist: {}",
            install.root.display()
        )));
    }
    if !install.executable().is_file() {
        return Err(Error::not_found(format!(
            "DayZ_x64.exe not found in {}",
            install.root.display()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dayz-launcher-test-{name}-{}-{}",
            std::process::id(),
            util::now_unix()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn finds_game_in_fake_library() {
        let base = temp_dir("steam");
        let steamapps = base.join("steamapps");
        fs::create_dir_all(steamapps.join("common/DayZ")).unwrap();
        fs::write(
            steamapps.join("appmanifest_221100.acf"),
            r#"
"AppState"
{
    "appid" "221100"
    "name" "DayZ"
    "StateFlags" "4"
    "installdir" "DayZ"
    "LastUpdated" "1700000000"
    "SizeOnDisk" "52345678901"
    "buildid" "16442330"
}
"#,
        )
        .unwrap();
        // Steam escapes backslashes in its VDF files; on Windows the temp path
        // needs the same treatment or the parser would eat the separators.
        let escaped = base.display().to_string().replace('\\', "\\\\");
        fs::write(
            steamapps.join("libraryfolders.vdf"),
            format!(
                "\"libraryfolders\"\n{{\n    \"0\" {{ \"path\" \"{}\" }}\n    \"1\" {{ \"path\" \"\" }}\n}}\n",
                escaped
            ),
        )
        .unwrap();

        let steam = SteamInstall::load(&base).expect("steam install");
        assert_eq!(steam.libraries.len(), 1);
        let game = steam.find_dayz().expect("dayz");
        assert_eq!(game.name, "DayZ");
        assert_eq!(game.build_id, "16442330");
        assert!(game.root.ends_with("common/DayZ"));
        assert_eq!(game.workshop_dir(), base.join("steamapps/workshop/content/221100"));

        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn parses_old_style_library_folders() {
        let text = r#"
"LibraryFolders"
{
    "TimeNextStatsReport" "123456"
    "1" "D:\\Games\\Steam"
    "2" "E:/SteamLibrary"
}
"#;
        let paths = parse_library_folders(text, Path::new("C:/Steam"));
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[0], PathBuf::from(r"D:\Games\Steam"));
        assert_eq!(paths[1], PathBuf::from("E:/SteamLibrary"));
    }

    #[test]
    fn parses_manifest_defaults() {
        let manifest = parse_app_manifest(
            r#""AppState" { "appid" "221100" "installdir" "DayZ" "buildid" "1" }"#,
        )
        .unwrap();
        assert_eq!(manifest.app_id, 221100);
        assert_eq!(manifest.install_dir, "DayZ");
        assert_eq!(manifest.size_on_disk, 0);
    }

    #[test]
    fn detects_even_when_manifest_missing() {
        let base = temp_dir("steam-fallback");
        fs::create_dir_all(base.join("steamapps/common/DayZ")).unwrap();
        let steam = SteamInstall::load(&base).unwrap();
        let game = steam.find_dayz().unwrap();
        assert!(game.experimental == false);
        fs::remove_dir_all(&base).ok();
    }
}
