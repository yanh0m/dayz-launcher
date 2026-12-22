//! DayZ SA Launcher community API — the A2S replacement for server details.
//!
//! Many DayZ hosts no longer answer `A2S_INFO`/`A2S_RULES` (the UDP query port
//! is filtered or rate limited), which used to leave the launcher without a
//! name, without rules and — worst of all — without a mod list. The community
//! directory behind <https://dayzsalauncher.com> publishes the same data over
//! plain HTTPS:
//!
//! ```text
//! GET https://dayzsalauncher.com/api/v1/launcher/servers/dayz
//! ```
//!
//! The response is one big JSON document (`status: 0`, `result: [ … ]`) whose
//! entries carry the advertised name, map, player counts, version, tags and —
//! crucially — `mods[]` as `{ "name": … , "steamWorkshopId": … }`. That map is
//! exactly what [`crate::modlist`] needs, so the launcher can build a complete
//! mod list (with SteamCMD download links) without a single UDP packet.
//!
//! This is a *third party* community service: it is not run by Bohemia and it
//! only knows servers that submitted themselves to it. When an address is
//! missing the launcher falls back to the Steam Web API row it already has.

use std::collections::HashMap;
use std::io::Read;
use std::time::Duration;

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::rules::{DayzMod, ServerRules};
use crate::server::{DayzTags, ServerAddr, ServerInfo};
use crate::util;
use crate::webapi::ServerEntry;

/// Public JSON directory of DayZ servers (14 MB, one request per session).
pub const DZSA_SERVERS_URL: &str = "https://dayzsalauncher.com/api/v1/launcher/servers/dayz";
const USER_AGENT: &str = "dayz-launcher-rust/0.1 (+https://github.com/dayz-launcher)";
/// Upper bound for the directory body; the real one is ~15 MB.
const MAX_BODY_BYTES: usize = 64 * 1024 * 1024;

/// One `mods[]` element.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DzsaMod {
    pub workshop_id: u64,
    pub name: String,
}

/// One `result[]` element, normalised.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DzsaServer {
    /// Address players connect to (`endpoint.ip:gamePort`).
    pub addr: ServerAddr,
    /// Steam query port (`endpoint.port`), not always reachable.
    pub query_port: u16,
    pub name: String,
    pub map: String,
    pub players: u16,
    pub max_players: u16,
    pub password: bool,
    pub vac: bool,
    pub battleye: bool,
    pub first_person: bool,
    pub version: String,
    /// `True` when the community launcher verified the server.
    pub verified: bool,
    pub shard: String,
    pub time: String,
    pub time_acceleration: Option<i32>,
    pub mods: Vec<DzsaMod>,
}

impl DzsaServer {
    /// Keywords in the same shape `A2S_INFO` uses, so [`DayzTags`] can read
    /// them (`1pp`, `battleye`, `shard:public`, `time:12:00`).
    pub fn keywords(&self) -> String {
        let mut tokens: Vec<String> = Vec::new();
        if self.first_person {
            tokens.push("1pp".to_string());
        }
        if self.battleye {
            tokens.push("battleye".to_string());
        }
        if !self.mods.is_empty() {
            tokens.push("mods".to_string());
        }
        if !self.shard.trim().is_empty() {
            tokens.push(format!("shard:{}", self.shard.trim()));
        }
        if !self.time.trim().is_empty() {
            tokens.push(format!("time:{}", self.time.trim()));
        }
        tokens.join(",")
    }

    /// Rules assembled from the community metadata: the mod list, the island
    /// and the version the server requires. Same type `A2S_RULES` produces, so
    /// the rest of the launcher does not care where it came from.
    pub fn rules(&self) -> ServerRules {
        ServerRules {
            mods: self
                .mods
                .iter()
                .filter(|m| m.workshop_id > 0)
                .map(|m| DayzMod {
                    hash: 0,
                    workshop_id: m.workshop_id,
                    name: m.name.clone(),
                })
                .collect(),
            island: self.map.clone(),
            required_version: self.version.clone(),
            ..Default::default()
        }
    }

    /// The row the server browser shows. `ping_ms == 0` = not measured (the
    /// community API knows nothing about latency).
    pub fn to_info(&self) -> ServerInfo {
        let keywords = self.keywords();
        ServerInfo {
            addr: self.addr.clone(),
            query_port: (self.query_port > 0).then_some(self.query_port),
            name: self.name.clone(),
            map: self.map.clone(),
            folder: "dayz".to_string(),
            game: "DayZ".to_string(),
            players: self.players,
            max_players: self.max_players,
            bots: 0,
            password: self.password,
            vac: self.vac,
            ping_ms: 0,
            tags: DayzTags::parse(&keywords),
            keywords,
            version: self.version.clone(),
            rules: Some(self.rules()),
            last_seen: util::now_unix(),
            reported_app_id: None,
            reported_game_id: None,
        }
    }

    /// Same row as a [`ServerEntry`], so `Directory` can serve both sources.
    pub fn to_entry(&self) -> ServerEntry {
        ServerEntry {
            app_id: crate::DAYZ_APP_ID,
            addr: self.addr.clone(),
            query_port: self.query_port,
            name: self.name.clone(),
            map: self.map.clone(),
            game_dir: "dayz".to_string(),
            game_type: self.keywords(),
            players: self.players,
            max_players: self.max_players,
            bots: 0,
            password: self.password,
            secure: self.battleye,
            dedicated: true,
            version: self.version.clone(),
            os: "w".to_string(),
            region: 0,
            steam_id: String::new(),
        }
    }

    /// Rules are attached when the row is built, so callers that only keep the
    /// entry still get the mod list from [`DzsaDirectory::rules_for`].
    pub fn matches(&self, addr: &ServerAddr) -> bool {
        &self.addr == addr || (self.query_port > 0 && self.query_port == addr.port)
    }
}

/// A parsed directory plus an address index.
#[derive(Clone, Debug, Default)]
pub struct DzsaDirectory {
    pub servers: Vec<DzsaServer>,
    index: HashMap<String, usize>,
}

impl DzsaDirectory {
    pub fn from_servers(servers: Vec<DzsaServer>) -> Self {
        let mut index = HashMap::with_capacity(servers.len());
        for (position, server) in servers.iter().enumerate() {
            // Duplicates exist (the same host listed twice); first wins.
            index
                .entry(server.addr.to_string())
                .or_insert(position);
        }
        Self { servers, index }
    }

    pub fn len(&self) -> usize {
        self.servers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.servers.is_empty()
    }

    /// Exact lookup on `ip:gameport`, then a scan over query ports (the row the
    /// browser shows may have been built from the query port).
    pub fn resolve(&self, addr: &ServerAddr) -> Option<&DzsaServer> {
        if let Some(&position) = self.index.get(&addr.to_string()) {
            return self.servers.get(position);
        }
        self.servers.iter().find(|server| server.matches(addr))
    }

    /// Mod list for an address, in the shape `modlist::build` expects.
    pub fn rules_for(&self, addr: &ServerAddr) -> Option<ServerRules> {
        self.resolve(addr).map(DzsaServer::rules)
    }

    /// Full detail row (name, map, players, version, rules) for an address.
    pub fn info_for(&self, addr: &ServerAddr) -> Option<ServerInfo> {
        self.resolve(addr).map(DzsaServer::to_info)
    }

    /// Rows for the browser, busiest first.
    pub fn infos(&self) -> Vec<ServerInfo> {
        let mut infos: Vec<ServerInfo> = self.servers.iter().map(DzsaServer::to_info).collect();
        crate::server::sort_servers(&mut infos, crate::server::SortKey::Players, true);
        infos
    }

    pub fn entries(&self) -> Vec<ServerEntry> {
        self.servers.iter().map(DzsaServer::to_entry).collect()
    }
}

/// Client for the community directory.
#[derive(Clone, Debug)]
pub struct DzsaClient {
    pub url: String,
    /// The payload is ~14 MB, so the default is generous.
    pub timeout: Duration,
    pub attempts: u32,
}

impl Default for DzsaClient {
    fn default() -> Self {
        Self {
            url: DZSA_SERVERS_URL.to_string(),
            timeout: Duration::from_secs(90),
            attempts: 2,
        }
    }
}

impl DzsaClient {
    pub fn new() -> Self {
        Self::default()
    }

    /// Download and parse the whole directory.
    ///
    /// A dropped connection mid-body is the most common failure for a 15 MB
    /// response, so body-read errors are retried exactly like transport
    /// errors. An HTTP status error is final (the endpoint answered).
    pub fn fetch(&self) -> Result<DzsaDirectory> {
        let agent = ureq::AgentBuilder::new().timeout(self.timeout).build();
        let mut last_error: Option<Error> = None;
        for attempt in 0..self.attempts.max(1) {
            let outcome = match agent.get(&self.url).set("User-Agent", USER_AGENT).call() {
                Ok(response) => read_body(response).and_then(|text| parse_directory(&text)),
                Err(ureq::Error::Status(code, _)) => {
                    return Err(Error::Http(format!(
                        "DayZ SA Launcher community API returned HTTP {code}"
                    )));
                }
                Err(err) => Err(Error::Http(format!("DayZ SA Launcher: {err}"))),
            };
            match outcome {
                Ok(directory) => return Ok(directory),
                Err(err) => {
                    last_error = Some(err);
                    if attempt + 1 < self.attempts.max(1) {
                        std::thread::sleep(Duration::from_millis(600 * (attempt as u64 + 1)));
                    }
                }
            }
        }
        Err(last_error
            .unwrap_or_else(|| Error::Http("DayZ SA Launcher request failed".to_string())))
    }
}

/// Read the response body.
///
/// `ureq::Response::into_string()` refuses bodies over 10 MB and the directory
/// is ~15 MB, so the stream is read directly with a generous cap.
fn read_body(response: ureq::Response) -> Result<String> {
    let mut bytes: Vec<u8> = Vec::new();
    response
        .into_reader()
        .take(MAX_BODY_BYTES as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| Error::Http(format!("DayZ SA Launcher body could not be read: {e}")))?;
    if bytes.len() >= MAX_BODY_BYTES {
        return Err(Error::Http(format!(
            "DayZ SA Launcher response exceeded the {} MB limit",
            MAX_BODY_BYTES / (1024 * 1024)
        )));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Raw wire format. Every field is optional: the directory is maintained by a
/// community project and rows differ in what they publish.
#[derive(Debug, Deserialize)]
struct Envelope {
    #[serde(default)]
    status: i64,
    #[serde(default)]
    result: Vec<Row>,
}

#[derive(Debug, Default, Deserialize)]
struct Row {
    #[serde(default)]
    name: String,
    #[serde(default)]
    map: String,
    #[serde(default)]
    players: Option<u32>,
    #[serde(default, rename = "maxPlayers")]
    max_players: Option<u32>,
    #[serde(default, rename = "gamePort")]
    game_port: Option<u32>,
    #[serde(default)]
    endpoint: Endpoint,
    #[serde(default)]
    password: bool,
    #[serde(default)]
    version: String,
    #[serde(default)]
    verdict: Option<String>,
    #[serde(default)]
    vac: bool,
    #[serde(default, rename = "battlEye")]
    battleye: bool,
    #[serde(default, rename = "firstPersonOnly")]
    first_person: bool,
    #[serde(default)]
    shard: Option<String>,
    #[serde(default)]
    time: Option<String>,
    #[serde(default, rename = "timeAcceleration")]
    time_acceleration: Option<i32>,
    #[serde(default)]
    mods: Vec<ModRow>,
}

#[derive(Debug, Default, Deserialize)]
struct Endpoint {
    #[serde(default)]
    ip: String,
    #[serde(default)]
    port: Option<u32>,
}

#[derive(Debug, Default, Deserialize)]
struct ModRow {
    #[serde(default)]
    name: String,
    #[serde(default, rename = "steamWorkshopId")]
    workshop_id: Option<u64>,
}

/// Parse the `{"status":0,"result":[ … ]}` document.
pub fn parse_directory(json: &str) -> Result<DzsaDirectory> {
    let trimmed = json.trim_start();
    if trimmed.starts_with('<') {
        return Err(Error::protocol(
            "DayZ SA Launcher returned an HTML page instead of JSON",
        ));
    }
    let envelope: Envelope = serde_json::from_str(json)?;
    if envelope.status != 0 {
        return Err(Error::protocol(format!(
            "DayZ SA Launcher reported status {}",
            envelope.status
        )));
    }
    let mut servers = Vec::with_capacity(envelope.result.len());
    for row in envelope.result {
        let ip = row.endpoint.ip.trim();
        if ip.is_empty() {
            continue;
        }
        let query_port = row
            .endpoint
            .port
            .and_then(|port| u16::try_from(port).ok())
            .unwrap_or(0);
        let game_port = row
            .game_port
            .and_then(|port| u16::try_from(port).ok())
            .filter(|port| *port > 0)
            .unwrap_or(query_port.max(crate::DAYZ_DEFAULT_PORT));
        servers.push(DzsaServer {
            addr: ServerAddr::new(ip, game_port),
            query_port,
            name: row.name.trim().to_string(),
            map: row.map.trim().to_string(),
            players: row.players.unwrap_or(0).min(u16::MAX as u32) as u16,
            max_players: row.max_players.unwrap_or(0).min(u16::MAX as u32) as u16,
            password: row.password,
            vac: row.vac,
            battleye: row.battleye,
            first_person: row.first_person,
            version: row.version,
            verified: row.verdict.as_deref() == Some("verified"),
            shard: row.shard.unwrap_or_default(),
            time: row.time.unwrap_or_default(),
            time_acceleration: row.time_acceleration,
            mods: row
                .mods
                .into_iter()
                .filter_map(|module| {
                    let id = module.workshop_id?;
                    (id > 0).then_some(DzsaMod {
                        workshop_id: id,
                        name: module.name.trim().to_string(),
                    })
                })
                .collect(),
        });
    }
    Ok(DzsaDirectory::from_servers(servers))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "status": 0,
      "result": [
        {
          "name": "[US] BLOOD & BANDAGES|1.5 LOOT",
          "map": "chernarusplus",
          "players": 47,
          "maxPlayers": 60,
          "gamePort": 27295,
          "endpoint": { "ip": "45.77.195.133", "port": 27296 },
          "environment": "windows",
          "password": false,
          "version": "1.30.164484",
          "verdict": "verified",
          "vac": true,
          "battlEye": true,
          "firstPersonOnly": true,
          "shard": "private",
          "time": "12:30",
          "timeAcceleration": 4,
          "sponsor": false,
          "mods": [
            { "name": "ServerPack1", "steamWorkshopId": 3386466449 },
            { "name": "CF", "steamWorkshopId": 1559212036 }
          ]
        },
        {
          "name": "Vanilla DE 1",
          "map": "chernarusplus",
          "players": 3,
          "maxPlayers": 60,
          "gamePort": 2302,
          "endpoint": { "ip": "203.0.113.9", "port": 27016 },
          "password": true,
          "version": "1.30",
          "verdict": null,
          "vac": false,
          "battlEye": false,
          "firstPersonOnly": false,
          "mods": []
        },
        { "name": "no endpoint at all" }
      ]
    }"#;

    #[test]
    fn parses_servers_mods_and_tags() {
        let directory = parse_directory(SAMPLE).unwrap();
        assert_eq!(directory.len(), 2, "row without endpoint is skipped");

        let server = directory
            .resolve(&ServerAddr::parse("45.77.195.133:27295").unwrap())
            .expect("game port lookup");
        assert_eq!(server.players, 47);
        assert_eq!(server.query_port, 27296);
        assert!(server.first_person);
        assert!(server.battleye);
        assert!(server.verified);
        assert_eq!(server.mods.len(), 2);

        let info = server.to_info();
        assert_eq!(info.map, "chernarusplus");
        assert_eq!(info.tags.shard.as_deref(), Some("private"));
        let rules = info.rules.as_ref().expect("rules from the community API");
        assert_eq!(rules.mod_ids(), vec![3386466449, 1559212036]);
        assert_eq!(rules.mods[1].name, "CF");
    }

    #[test]
    fn resolves_by_query_port_too() {
        let directory = parse_directory(SAMPLE).unwrap();
        let by_query = directory
            .resolve(&ServerAddr::parse("45.77.195.133:27296").unwrap())
            .expect("query port lookup");
        assert_eq!(by_query.addr.port, 27295);
    }

    #[test]
    fn vanilla_server_has_empty_rules_but_is_not_unknown() {
        let directory = parse_directory(SAMPLE).unwrap();
        let rules = directory
            .rules_for(&ServerAddr::parse("203.0.113.9:2302").unwrap())
            .expect("present");
        assert!(rules.mods.is_empty());
        assert_eq!(rules.island, "chernarusplus");
    }

    #[test]
    fn unknown_address_has_no_rules() {
        let directory = parse_directory(SAMPLE).unwrap();
        assert!(directory
            .rules_for(&ServerAddr::parse("198.51.100.1:2302").unwrap())
            .is_none());
    }

    #[test]
    fn non_zero_status_is_an_error_and_html_is_detected() {
        assert!(parse_directory("{\"status\":7,\"result\":[]}").is_err());
        assert!(parse_directory("<html>nope</html>").is_err());
    }
}