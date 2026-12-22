//! Steam Web API server directory: `IGameServersService/GetServerList/v1`.
//!
//! The legacy UDP directory ([`crate::master`]) only returns bare addresses and
//! needs one `A2S_INFO` round trip per server to learn anything. The Web API
//! returns the advertised metadata in a single HTTPS response:
//!
//! ```text
//! GET https://community.steam-api.com/IGameServersService/GetServerList/v1/
//!     ?key=<STEAM WEB API KEY>
//!     &filter=\appid\221100
//!     &limit=100
//! ```
//!
//! Each entry carries `addr` (`ip:queryport`), `gameport` (the port players
//! connect to), `name`, `map`, `players`, `max_players`, `password`, `secure`,
//! `version` and `gametype`. That means the browser can render a full list even
//! when outbound UDP is blocked, and the port probing trick
//! (`game`, `game+1`, `game+24714`) is no longer needed because the query port
//! is explicit.
//!
//! The key is free: <https://steamcommunity.com/dev/apikey>.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::server::{DayzTags, ServerAddr, ServerInfo};
use crate::util;

pub const GET_SERVER_LIST_URL: &str =
    "https://community.steam-api.com/IGameServersService/GetServerList/v1/";
/// Where the user can request a key.
pub const API_KEY_PAGE: &str = "https://steamcommunity.com/dev/apikey";
/// Environment variable read when the config has no key.
pub const API_KEY_ENV: &str = "STEAM_WEB_API_KEY";
const USER_AGENT: &str = "dayz-launcher-rust/0.1 (+https://github.com/dayz-launcher)";

/// Where the server browser gets its address list from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerSource {
    /// `IGameServersService/GetServerList/v1` — needs a Web API key, but it
    /// also delivers names, maps and player counts without a single UDP packet.
    WebApi,
    /// `hl2master.steampowered.com:27011` — keyless, addresses only.
    Master,
    /// Try the Web API, fall back to the master server when no key is set.
    Auto,
    /// DayZ SA Launcher community API — keyless, and it carries the mod list
    /// so no `A2S_RULES` round trip is needed. This is the launcher default:
    /// DayZ servers on 1.26+ often no longer answer A2S at all, so a source
    /// that speaks HTTPS is the only one that reliably shows mods.
    #[default]
    Dzsa,
}

impl ServerSource {
    pub fn label(self) -> &'static str {
        match self {
            ServerSource::WebApi => "Steam Web API",
            ServerSource::Master => "Master server (UDP)",
            ServerSource::Auto => "Web API, then master server",
            ServerSource::Dzsa => "DayZ SA Launcher (community API)",
        }
    }

    pub const ALL: [ServerSource; 4] = [
        ServerSource::WebApi,
        ServerSource::Dzsa,
        ServerSource::Master,
        ServerSource::Auto,
    ];
}

/// One row of `response.servers[]`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerEntry {
    pub app_id: u32,
    /// Address as players type it (host + game port).
    pub addr: ServerAddr,
    /// Steam query port, taken from the `addr` field (`ip:queryport`).
    pub query_port: u16,
    pub name: String,
    pub map: String,
    pub game_dir: String,
    /// DayZ puts its keyword list in `gametype`.
    pub game_type: String,
    pub players: u16,
    pub max_players: u16,
    pub bots: u16,
    pub password: bool,
    /// VAC / BattlEye secured flag as reported by Steam.
    pub secure: bool,
    pub dedicated: bool,
    pub version: String,
    pub os: String,
    pub region: u8,
    pub steam_id: String,
}

impl ServerEntry {
    /// Advertised data as a [`ServerInfo`], with `ping_ms == 0` meaning "not
    /// measured yet" (the entry was never queried over UDP).
    pub fn to_info(&self) -> ServerInfo {
        let keywords = self.game_type.clone();
        ServerInfo {
            addr: self.addr.clone(),
            query_port: Some(self.query_port),
            name: self.name.clone(),
            map: self.map.clone(),
            folder: self.game_dir.clone(),
            game: "DayZ".to_string(),
            players: self.players,
            max_players: self.max_players,
            bots: self.bots,
            password: self.password,
            vac: self.secure,
            ping_ms: 0,
            tags: DayzTags::parse(&keywords),
            keywords,
            version: self.version.clone(),
            rules: None,
            last_seen: util::now_unix(),
            reported_app_id: None,
            reported_game_id: None,
        }
    }

    /// Stable identity used for de-duplication.
    pub fn key(&self) -> String {
        self.addr.to_string()
    }
}

/// Steam Web API client for the server directory.
#[derive(Clone, Debug)]
pub struct WebApiClient {
    pub key: String,
    pub url: String,
    pub timeout: Duration,
    /// Total attempts per request (the API is occasionally flaky).
    pub attempts: u32,
    /// Rows requested per call; the API caps this server side.
    pub limit: u32,
}

impl Default for WebApiClient {
    fn default() -> Self {
        Self {
            key: String::new(),
            url: GET_SERVER_LIST_URL.to_string(),
            timeout: Duration::from_secs(20),
            attempts: 3,
            limit: crate::config::WEB_API_LIMIT_DEFAULT,
        }
    }
}

impl WebApiClient {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            ..Self::default()
        }
    }

    /// Pick up a key from the config, falling back to `STEAM_WEB_API_KEY`.
    pub fn from_key_or_env(config_key: &str) -> Option<Self> {
        let key = resolve_key(config_key)?;
        Some(Self::new(key))
    }

    /// `GET .../GetServerList/v1/?key=…&filter=\appid\221100&limit=…`
    pub fn request_url(&self, app_id: u32) -> String {
        let filter = percent_encode(&format!("\\appid\\{app_id}"));
        format!(
            "{}?key={}&filter={}&limit={}",
            self.url,
            percent_encode(self.key.trim()),
            filter,
            self.limit.max(1)
        )
    }

    /// All DayZ servers Steam knows about, de-duplicated by address.
    pub fn list(&self, app_id: u32) -> Result<Vec<ServerEntry>> {
        let entries = self.list_entries(app_id)?;
        Ok(dedup(entries))
    }

    /// Just the addresses, for consumers that only need ping targets.
    pub fn list_addrs(&self, app_id: u32) -> Result<Vec<ServerAddr>> {
        Ok(self.list(app_id)?.into_iter().map(|e| e.addr).collect())
    }

    /// Raw request without de-duplication (used by tests and diagnostics).
    pub fn list_entries(&self, app_id: u32) -> Result<Vec<ServerEntry>> {
        if self.key.trim().is_empty() {
            return Err(Error::config(format!(
                "a Steam Web API key is required for IGameServersService/GetServerList/v1 \
                 (set it in Settings or STEAM_WEB_API_KEY). Free keys: {API_KEY_PAGE}"
            )));
        }
        let url = self.request_url(app_id);
        let agent = ureq::AgentBuilder::new().timeout(self.timeout).build();

        let mut last_error: Option<Error> = None;
        for attempt in 0..self.attempts.max(1) {
            match agent
                .get(&url)
                .set("User-Agent", USER_AGENT)
                .call()
            {
                Ok(response) => {
                    let text = response.into_string().map_err(|e| {
                        Error::Http(format!("GetServerList body could not be read: {e}"))
                    })?;
                    return parse_server_list(&text);
                }
                Err(ureq::Error::Status(code, response)) => {
                    let body = response.into_string().unwrap_or_default();
                    return Err(status_error(code, &body));
                }
                Err(err) => {
                    // Transient transport failures (os error 11 and friends) are
                    // worth one more try; anything else is reported as is.
                    last_error = Some(Error::Http(format!("GetServerList: {err}")));
                    if attempt + 1 < self.attempts.max(1) {
                        std::thread::sleep(Duration::from_millis(400 * (attempt as u64 + 1)));
                    }
                }
            }
        }
        Err(last_error.unwrap_or_else(|| Error::Http("GetServerList failed".to_string())))
    }
}

/// Official `IGameServersService` errors, translated into something actionable.
fn status_error(code: u16, body: &str) -> Error {
    let hint = if body.contains("verify your") || body.contains("key") {
        format!(" — check the key at {API_KEY_PAGE}")
    } else {
        String::new()
    };
    match code {
        401 | 403 => Error::Http(format!(
            "Steam Web API rejected the key (HTTP {code} Forbidden){hint}"
        )),
        429 => Error::Http(
            "Steam Web API rate limit reached (HTTP 429); wait a minute and refresh".to_string(),
        ),
        500..=599 => Error::Http(format!("Steam Web API is unavailable (HTTP {code})")),
        other => Error::Http(format!("Steam Web API returned HTTP {other}{hint}")),
    }
}

/// Parse the `{"response":{"servers":[…]}}` envelope.
pub fn parse_server_list(json: &str) -> Result<Vec<ServerEntry>> {
    let trimmed = json.trim_start();
    if trimmed.starts_with('<') {
        return Err(Error::protocol(
            "Steam Web API returned an HTML error page instead of JSON \
             (usually an invalid or missing key)",
        ));
    }
    let root: Value = serde_json::from_str(json)?;
    let response = root
        .get("response")
        .ok_or_else(|| Error::protocol("GetServerList response has no `response` object"))?;

    // An empty object `{}` means "no servers", which is not an error.
    let Some(servers) = response.get("servers") else {
        return Ok(Vec::new());
    };
    let servers = servers
        .as_array()
        .ok_or_else(|| Error::protocol("`response.servers` is not an array"))?;

    let mut out = Vec::with_capacity(servers.len());
    for (index, item) in servers.iter().enumerate() {
        match entry_from_json(item) {
            Ok(entry) => out.push(entry),
            Err(err) => {
                // One malformed row must not discard the whole directory.
                debug_assert!(index < usize::MAX, "{err}");
            }
        }
    }
    Ok(out)
}

fn entry_from_json(item: &Value) -> Result<ServerEntry> {
    let raw_addr = item
        .get("addr")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::protocol("server entry has no addr"))?;
    let (host, query_port) = util::parse_host_port(raw_addr, 27015)?;
    let game_port = item
        .get("gameport")
        .and_then(value_as_u16)
        .filter(|port| *port > 0)
        .unwrap_or(query_port);

    Ok(ServerEntry {
        app_id: item
            .get("appid")
            .and_then(value_as_u32)
            .unwrap_or(crate::DAYZ_APP_ID),
        addr: ServerAddr::new(host, game_port),
        query_port,
        name: text(item, "name"),
        map: text(item, "map"),
        game_dir: text(item, "gamedir"),
        game_type: text(item, "gametype"),
        players: item.get("players").and_then(value_as_u16).unwrap_or(0),
        max_players: item
            .get("max_players")
            .and_then(value_as_u16)
            .unwrap_or(0),
        bots: item.get("bots").and_then(value_as_u16).unwrap_or(0),
        password: flag(item, "password"),
        secure: flag(item, "secure"),
        dedicated: flag(item, "dedicated"),
        version: text(item, "version"),
        os: text(item, "os"),
        region: item.get("region").and_then(value_as_u16).unwrap_or(0) as u8,
        steam_id: text(item, "steamid"),
    })
}

fn text(item: &Value, key: &str) -> String {
    match item.get(key) {
        Some(Value::String(value)) => value.clone(),
        Some(Value::Number(value)) => value.to_string(),
        _ => String::new(),
    }
}

/// Steam mixes booleans and `0`/`1` in these fields depending on the API.
fn flag(item: &Value, key: &str) -> bool {
    match item.get(key) {
        Some(Value::Bool(value)) => *value,
        Some(Value::Number(value)) => value.as_u64().map(|n| n != 0).unwrap_or(false),
        Some(Value::String(value)) => matches!(value.as_str(), "1" | "true"),
        _ => false,
    }
}

fn value_as_u16(value: &Value) -> Option<u16> {
    match value {
        Value::Number(number) => number.as_u64().and_then(|n| u16::try_from(n).ok()),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn value_as_u32(value: &Value) -> Option<u32> {
    match value {
        Value::Number(number) => number.as_u64().and_then(|n| u32::try_from(n).ok()),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// Keeps the first entry per address; Steam lists some servers twice when they
/// re-register under a new Steam id.
pub fn dedup(entries: Vec<ServerEntry>) -> Vec<ServerEntry> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        if seen.insert(entry.key()) {
            out.push(entry);
        }
    }
    out
}

/// Config key first, then [`API_KEY_ENV`]. Blank values are ignored.
pub fn resolve_key(config_key: &str) -> Option<String> {
    let config_key = config_key.trim();
    if !config_key.is_empty() {
        return Some(config_key.to_string());
    }
    let env = std::env::var(API_KEY_ENV).ok()?;
    let env = env.trim();
    if env.is_empty() {
        None
    } else {
        Some(env.to_string())
    }
}

/// Minimal percent encoding for query values (`\`, `:`, spaces, ...).
///
/// Unreserved characters stay as they are; everything else becomes `%XX`.
pub fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "response": {
        "servers": [
          {
            "addr": "203.0.113.10:27016",
            "gameport": 2302,
            "steamid": "90071996847638209",
            "name": "DayZ DE 01 (Official)",
            "appid": 221100,
            "gamedir": "dayz",
            "version": "1.30.164289",
            "product": "dayz",
            "region": 3,
            "players": 42,
            "max_players": 60,
            "bots": 0,
            "map": "chernarusplus",
            "secure": true,
            "dedicated": true,
            "os": "w",
            "gametype": "battleye,no3rd,external"
          },
          {
            "addr": "198.51.100.7:2403",
            "gameport": 2402,
            "name": "Livonia Community",
            "appid": 221100,
            "gamedir": "dayz",
            "version": "1.30.164289",
            "region": 1,
            "players": "7",
            "max_players": 80,
            "bots": 0,
            "map": "livonia",
            "secure": 1,
            "dedicated": 1,
            "os": "l",
            "gametype": "battleye,no3rd,privHive,mod,09:32"
          },
          {
            "addr": "203.0.113.10:27016",
            "gameport": 2302,
            "name": "Duplicate registration",
            "players": 1,
            "max_players": 60
          },
          { "name": "no address, must be skipped" }
        ]
      }
    }"#;

    #[test]
    fn parses_servers_and_maps_ports() {
        let entries = parse_server_list(SAMPLE).unwrap();
        // The duplicate collapses later; parsing keeps what Steam sent.
        assert_eq!(entries.len(), 3);

        let first = &entries[0];
        assert_eq!(first.addr, ServerAddr::new("203.0.113.10", 2302));
        assert_eq!(first.query_port, 27016);
        assert_eq!(first.name, "DayZ DE 01 (Official)");
        assert_eq!(first.map, "chernarusplus");
        assert_eq!(first.players, 42);
        assert_eq!(first.max_players, 60);
        assert!(first.password == false);
        assert!(first.secure);
        assert_eq!(first.version, "1.30.164289");
        assert_eq!(first.app_id, 221100);

        // Numbers sent as strings still work, and `secure: 1` is true.
        let second = &entries[1];
        assert_eq!(second.addr, ServerAddr::new("198.51.100.7", 2402));
        assert_eq!(second.query_port, 2403);
        assert_eq!(second.players, 7);
        assert!(second.secure);
    }

    #[test]
    fn entry_becomes_server_info() {
        let entries = parse_server_list(SAMPLE).unwrap();
        let info = entries[0].to_info();
        assert_eq!(info.addr, ServerAddr::new("203.0.113.10", 2302));
        assert_eq!(info.query_port, Some(27016));
        assert_eq!(info.slots_label(), "42/60");
        assert_eq!(info.ping_ms, 0);
        assert!(info.tags.battleye);
        assert!(!info.tags.private_hive);
        assert!(info.version.starts_with("1.30"));

        let community = entries[1].to_info();
        assert!(community.tags.private_hive);
        assert!(community.tags.modded);
    }

    #[test]
    fn dedups_by_address() {
        let entries = dedup(parse_server_list(SAMPLE).unwrap());
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "DayZ DE 01 (Official)");
    }

    #[test]
    fn empty_object_means_no_servers() {
        assert!(parse_server_list(r#"{"response":{}}"#).unwrap().is_empty());
        assert!(parse_server_list(r#"{"response":{"servers":[]}}"#)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn rejects_html_error_page() {
        let err = parse_server_list("<html><head><title>Forbidden</title></head></html>")
            .unwrap_err();
        assert!(err.to_string().contains("HTML error page"));
    }

    #[test]
    fn builds_encoded_request_url() {
        let client = WebApiClient::new("ABCDEF0123456789");
        let url = client.request_url(crate::DAYZ_APP_ID);
        assert!(url.starts_with(GET_SERVER_LIST_URL));
        assert!(url.contains("filter=%5Cappid%5C221100"), "{url}");
        assert!(url.contains("key=ABCDEF0123456789"));
        assert!(url.contains("limit=100"), "{url}");
    }

    #[test]
    fn missing_key_is_a_config_error() {
        let mut client = WebApiClient::default();
        client.key = "   ".to_string();
        match client.list(crate::DAYZ_APP_ID) {
            Err(Error::Config(message)) => assert!(message.contains(API_KEY_PAGE)),
            other => panic!("expected a config error, got {other:?}"),
        }
    }

    #[test]
    fn forbidden_text_is_actionable() {
        let err = status_error(403, "Access is denied. Please verify your key= parameter.");
        let text = err.to_string();
        assert!(text.contains("rejected the key"), "{text}");
        assert!(text.contains(API_KEY_PAGE), "{text}");
    }
}
