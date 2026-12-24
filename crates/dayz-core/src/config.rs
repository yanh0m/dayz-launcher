//! Launcher configuration: settings, favourites, history and mod order.
//!
//! Stored as pretty printed JSON in [`crate::util::app_dir`]. Saves are atomic
//! (write temp file, then rename) so a crash cannot truncate the config.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::launch::{LaunchFlags, LaunchMethod};
use crate::mods::ModSettings;
use crate::server::{ServerAddr, ServerFilter, SortKey};
use crate::steamcmd;
use crate::util;
use crate::webapi::{self, ServerSource};

pub const CONFIG_VERSION: u32 = 1;

/// Allowed range of `web_api_limit` (servers prefetched from the Web API).
pub const WEB_API_LIMIT_MIN: u32 = 10;
pub const WEB_API_LIMIT_MAX: u32 = 200;
/// Default for `web_api_limit`; inside the allowed range.
pub const WEB_API_LIMIT_DEFAULT: u32 = 100;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct HistoryEntry {
    pub addr: ServerAddr,
    pub name: String,
    pub last_played: u64,
    pub joins: u32,
}

impl Default for HistoryEntry {
    fn default() -> Self {
        Self {
            addr: ServerAddr::new("127.0.0.1", crate::DAYZ_DEFAULT_PORT),
            name: String::new(),
            last_played: 0,
            joins: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub player_name: String,
    pub steam_root: Option<PathBuf>,
    pub dayz_root: Option<PathBuf>,
    /// 221100 = DayZ, 1024020 = DayZ Experimental.
    pub app_id: u32,
    pub launch_method: LaunchMethod,
    pub flags: LaunchFlags,
    pub mods: ModSettings,
    pub favorites: Vec<ServerAddr>,
    pub history: Vec<HistoryEntry>,
    pub filter: ServerFilter,
    pub sort: SortKey,
    pub sort_desc: bool,
    pub query_timeout_ms: u64,
    pub query_workers: usize,
    /// Where the server browser gets its list from.
    pub server_source: ServerSource,
    /// Steam Web API key (`IGameServersService`). Free from
    /// <https://steamcommunity.com/dev/apikey>; `STEAM_WEB_API_KEY` is used when
    /// this is empty.
    pub web_api_key: String,
    /// Upper bound of servers to prefetch from the Web API (clamped to
    /// [`WEB_API_LIMIT_MIN`]..=[`WEB_API_LIMIT_MAX`]).
    pub web_api_limit: u32,
    pub news_enabled: bool,
    pub close_on_launch: bool,
    /// Path to `steamcmd` / `steamcmd.exe`; empty = auto detect
    /// (`STEAMCMD_PATH`, `PATH`, common install dirs).
    pub steamcmd_path: String,
    /// SteamCMD login used for Workshop downloads. Empty = `anonymous`.
    pub steamcmd_login: String,
    /// SteamCMD password for a named login. DayZ Workshop items normally
    /// require an account that owns the game, so anonymous downloads often
    /// fail. Stored in plain text like the Web API key; never shown in logs.
    pub steamcmd_password: String,
    /// When enabled, selecting a server that misses mods starts a SteamCMD
    /// download automatically (once per server per session). Off by default so
    /// the launcher never writes to the Workshop cache unasked.
    pub auto_fetch_mods: bool,
    /// Show Workshop metadata (size, update time) in the mod list.
    pub mod_metadata_enabled: bool,
    pub last_server: Option<ServerAddr>,
    pub last_server_name: String,
    pub window_width: f32,
    pub window_height: f32,
    pub ui_scale: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            player_name: "Survivor".to_string(),
            steam_root: None,
            dayz_root: None,
            app_id: crate::DAYZ_APP_ID,
            launch_method: LaunchMethod::Steam,
            flags: LaunchFlags::default(),
            mods: ModSettings::default(),
            favorites: Vec::new(),
            history: Vec::new(),
            filter: ServerFilter::default(),
            sort: SortKey::Players,
            sort_desc: true,
            query_timeout_ms: 1200,
            query_workers: 16,
            // Keyless, and the only source that carries the mod list while
            // staying on HTTPS (most DayZ servers no longer answer A2S).
            server_source: ServerSource::Dzsa,
            web_api_key: String::new(),
            web_api_limit: WEB_API_LIMIT_DEFAULT,
            news_enabled: true,
            close_on_launch: false,
            steamcmd_path: String::new(),
            steamcmd_login: String::new(),
            steamcmd_password: String::new(),
            auto_fetch_mods: false,
            mod_metadata_enabled: true,
            last_server: None,
            last_server_name: String::new(),
            window_width: 1280.0,
            window_height: 820.0,
            ui_scale: 1.0,
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        util::app_dir().join("config.json")
    }

    pub fn load() -> (Self, Option<String>) {
        Self::load_from(&Self::path())
    }

    pub fn load_from(path: &Path) -> (Self, Option<String>) {
        match fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(mut config) => {
                    config.normalize();
                    (config, None)
                }
                Err(err) => {
                    let backup = path.with_extension("json.corrupt");
                    let _ = fs::copy(path, &backup);
                    (
                        Config::default(),
                        Some(format!(
                            "config.json is not valid JSON ({err}). A copy was kept at {}.",
                            backup.display()
                        )),
                    )
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => (Config::default(), None),
            Err(err) => (
                Config::default(),
                Some(format!("cannot read {}: {err}", path.display())),
            ),
        }
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&Self::path())
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            util::ensure_dir(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        match fs::rename(&tmp, path) {
            Ok(()) => Ok(()),
            Err(_) => {
                // Windows does not replace existing files with rename.
                let _ = fs::remove_file(path);
                fs::rename(&tmp, path).map_err(|e| {
                    Error::Config(format!("cannot save {}: {e}", path.display()))
                })
            }
        }
    }

    pub fn normalize(&mut self) {
        self.version = CONFIG_VERSION;
        if self.app_id != crate::DAYZ_APP_ID && self.app_id != crate::DAYZ_EXPERIMENTAL_APP_ID {
            self.app_id = crate::DAYZ_APP_ID;
        }
        if self.player_name.trim().is_empty() {
            self.player_name = "Survivor".to_string();
        }
        self.player_name = self.player_name.trim().to_string();
        self.query_timeout_ms = self.query_timeout_ms.clamp(200, 10_000);
        self.query_workers = self.query_workers.clamp(1, 64);
        self.web_api_key = self.web_api_key.trim().to_string();
        self.web_api_limit = self
            .web_api_limit
            .clamp(WEB_API_LIMIT_MIN, WEB_API_LIMIT_MAX);
        self.steamcmd_path = steamcmd::clean_configured_path(&self.steamcmd_path)
            .to_string_lossy()
            .to_string();
        self.steamcmd_login = self.steamcmd_login.trim().to_string();
        // The password is intentionally not trimmed: leading/trailing spaces
        // can be part of a real password.
        self.window_width = self.window_width.clamp(900.0, 3840.0);
        self.window_height = self.window_height.clamp(600.0, 2160.0);
        self.ui_scale = if self.ui_scale.is_finite() {
            self.ui_scale.clamp(0.8, 2.0)
        } else {
            1.0
        };
        self.favorites.sort_by_key(|addr| addr.to_string());
        self.favorites.dedup();
        self.history
            .sort_by_key(|a| std::cmp::Reverse(a.last_played));
        self.history.truncate(100);
    }

    /// The key actually used: config field, else `STEAM_WEB_API_KEY`.
    pub fn effective_web_api_key(&self) -> Option<String> {
        webapi::resolve_key(&self.web_api_key)
    }

    pub fn has_web_api_key(&self) -> bool {
        self.effective_web_api_key().is_some()
    }

    /// A client for the configured source, if a key is available.
    pub fn web_api_client(&self) -> Option<webapi::WebApiClient> {
        let key = self.effective_web_api_key()?;
        let mut client = webapi::WebApiClient::new(key);
        client.limit = self.web_api_limit.max(1);
        client.timeout = std::time::Duration::from_millis(
            (self.query_timeout_ms * 4).clamp(4_000, 30_000),
        );
        Some(client)
    }

    /// Configured SteamCMD path, cleaned up (trimmed, quotes removed, `~`
    /// expanded); `None` when the user left it empty.
    pub fn steamcmd_configured_path(&self) -> Option<PathBuf> {
        let text = self.steamcmd_path.trim();
        if text.is_empty() {
            return None;
        }
        let cleaned = steamcmd::clean_configured_path(text);
        (!cleaned.as_os_str().is_empty()).then_some(cleaned)
    }

    /// SteamCMD downloader for the current settings (needs a game install).
    pub fn steamcmd(&self, workshop_dir: Option<PathBuf>) -> Result<steamcmd::SteamCmd> {
        let configured = self.steamcmd_configured_path();
        let cmd = steamcmd::SteamCmd::detect(configured.as_deref(), workshop_dir)?;
        Ok(cmd
            .with_login(self.steamcmd_login.clone())
            .with_password(self.steamcmd_password.clone()))
    }

    pub fn is_favorite(&self, addr: &ServerAddr) -> bool {
        self.favorites.iter().any(|f| f == addr)
    }

    pub fn toggle_favorite(&mut self, addr: &ServerAddr) -> bool {
        if self.is_favorite(addr) {
            self.favorites.retain(|f| f != addr);
            false
        } else {
            self.favorites.push(addr.clone());
            true
        }
    }

    pub fn record_join(&mut self, addr: &ServerAddr, name: &str) {
        self.last_server = Some(addr.clone());
        self.last_server_name = name.to_string();
        if let Some(entry) = self.history.iter_mut().find(|e| &e.addr == addr) {
            entry.last_played = util::now_unix();
            entry.joins = entry.joins.saturating_add(1);
            entry.name = name.to_string();
        } else {
            self.history.push(HistoryEntry {
                addr: addr.clone(),
                name: name.to_string(),
                last_played: util::now_unix(),
                joins: 1,
            });
        }
        self.normalize();
    }
}

/// Config + path + dirty flag, used by the GUI.
#[derive(Debug)]
pub struct ConfigStore {
    pub path: PathBuf,
    pub config: Config,
    pub dirty: bool,
    pub warning: Option<String>,
}

impl ConfigStore {
    pub fn load() -> Self {
        let path = Config::path();
        let (config, warning) = Config::load_from(&path);
        Self {
            path,
            config,
            dirty: false,
            warning,
        }
    }

    pub fn save(&mut self) -> Result<()> {
        self.config.save_to(&self.path)?;
        self.dirty = false;
        Ok(())
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "dayz-config-{name}-{}-{}.json",
            std::process::id(),
            util::now_unix()
        ))
    }

    #[test]
    fn roundtrips_config() {
        let path = temp_file("roundtrip");
        let mut config = Config::default();
        config.player_name = "  Wolf  ".into();
        config.flags.nosplash = true;
        config.favorites.push(ServerAddr::new("1.2.3.4", 2302));
        config.favorites.push(ServerAddr::new("1.2.3.4", 2302));
        config.save_to(&path).unwrap();

        let (loaded, warning) = Config::load_from(&path);
        assert!(warning.is_none());
        assert_eq!(loaded.player_name, "Wolf");
        assert!(loaded.flags.nosplash);
        assert_eq!(loaded.favorites.len(), 1);
        fs::remove_file(&path).ok();
    }

    #[test]
    fn recovers_from_corrupt_file() {
        let path = temp_file("corrupt");
        fs::write(&path, "{ not json").unwrap();
        let (config, warning) = Config::load_from(&path);
        assert!(warning.is_some());
        assert_eq!(config.player_name, "Survivor");
        assert!(path.with_extension("json.corrupt").exists());
        fs::remove_file(&path).ok();
        fs::remove_file(path.with_extension("json.corrupt")).ok();
    }

    #[test]
    fn history_is_deduplicated_and_capped() {
        let mut config = Config::default();
        let addr = ServerAddr::new("203.0.113.10", 2302);
        config.record_join(&addr, "Server A");
        config.record_join(&addr, "Server A");
        assert_eq!(config.history.len(), 1);
        assert_eq!(config.history[0].joins, 2);
        for i in 0..150u16 {
            config.record_join(&ServerAddr::new("198.51.100.1", 2302 + i), "X");
        }
        assert!(config.history.len() <= 100);
    }

    #[test]
    fn toggles_favorites() {
        let mut config = Config::default();
        let addr = ServerAddr::new("1.2.3.4", 2302);
        assert!(config.toggle_favorite(&addr));
        assert!(config.is_favorite(&addr));
        assert!(!config.toggle_favorite(&addr));
        assert!(!config.is_favorite(&addr));
    }
}
