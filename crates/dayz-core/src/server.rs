//! Server model, DayZ keyword interpretation and result filtering.

use std::fmt;
use std::net::{SocketAddr, ToSocketAddrs};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::rules::{DayzMod, ServerRules};
use crate::util;

/// A DayZ server address as the player types it (game port, not query port).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ServerAddr {
    pub host: String,
    pub port: u16,
}

impl ServerAddr {
    pub fn new(host: impl Into<String>, port: u16) -> Self {
        Self {
            host: host.into(),
            port,
        }
    }

    pub fn parse(input: &str) -> Result<Self> {
        let (host, port) = util::parse_host_port(input, crate::DAYZ_DEFAULT_PORT)?;
        Ok(Self { host, port })
    }

    pub fn socket_addrs(&self) -> Result<Vec<SocketAddr>> {
        let text = format!("{}:{}", self.host, self.port);
        let addrs: Vec<SocketAddr> = text
            .to_socket_addrs()
            .map_err(|e| Error::InvalidInput(format!("cannot resolve {text}: {e}")))?
            .collect();
        if addrs.is_empty() {
            return Err(Error::InvalidInput(format!("cannot resolve {text}")));
        }
        Ok(addrs)
    }

    pub fn key(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for ServerAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.host.contains(':') {
            write!(f, "[{}]:{}", self.host, self.port)
        } else {
            write!(f, "{}:{}", self.host, self.port)
        }
    }
}

impl FromStr for ServerAddr {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        Self::parse(s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Perspective {
    First,
    Third,
    #[default]
    Unknown,
}

impl Perspective {
    pub fn label(self) -> &'static str {
        match self {
            Perspective::First => "1PP",
            Perspective::Third => "3PP",
            Perspective::Unknown => "?",
        }
    }
}

/// Interpretation of the `keywords` string sent in `A2S_INFO`.
///
/// Real example (DayZ 1.30):
/// `battleye,no3rd,external,privHive,shardABC123,lqs16,etm5.000000,entm3.950000,mod,isDLC4,11:18`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DayzTags {
    pub raw: String,
    pub tokens: Vec<String>,
    pub modded: bool,
    pub battleye: bool,
    pub private_hive: bool,
    pub external: bool,
    /// `no3rd` was the historical "first person only" marker. DayZ 1.30
    /// inverted it (see BI ticket DZG-1327); we keep the raw flag and let
    /// [`DayzTags::perspective`] apply a heuristic.
    pub no_third: bool,
    pub first_person_tag: bool,
    pub dlcs: Vec<u32>,
    pub time: Option<String>,
    pub shard: Option<String>,
    pub queue: Option<u32>,
    pub etm: Option<f32>,
    pub entm: Option<f32>,
    /// Mod ids if a server (or proxy) puts them in the keywords.
    /// DayZ itself uses `A2S_RULES`; see [`crate::rules`].
    pub mods: Vec<u64>,
}

impl DayzTags {
    pub fn parse(keywords: &str) -> Self {
        let mut tags = DayzTags {
            raw: keywords.to_string(),
            ..Default::default()
        };
        if keywords.trim().is_empty() {
            return tags;
        }
        for raw_token in keywords.split(',') {
            let token = raw_token.trim();
            if token.is_empty() {
                continue;
            }
            tags.tokens.push(token.to_string());
            let lower = token.to_ascii_lowercase();
            // `timeLeft` style tokens look like `09:32` and would otherwise be
            // parsed as a `key:value` pair with key "09".
            if is_time_token(token) {
                tags.time = Some(token.to_string());
                continue;
            }
            if let Some((key, value)) = token.split_once(':') {
                let key_lower = key.to_ascii_lowercase();
                match key_lower.as_str() {
                    "mods" | "modids" | "workshop" => {
                        tags.mods = parse_mod_list(value);
                        if !tags.mods.is_empty() {
                            tags.modded = true;
                        }
                    }
                    "dlc" | "dlcs" => {
                        tags.dlcs = parse_u32_list(value);
                    }
                    "time" => tags.time = Some(value.to_string()),
                    "shard" => tags.shard = Some(value.to_string()),
                    "lqs" | "queue" => tags.queue = value.parse().ok(),
                    "etm" => tags.etm = value.parse().ok(),
                    "entm" => tags.entm = value.parse().ok(),
                    _ => {}
                }
                continue;
            }
            if let Some(rest) = lower.strip_prefix("isdlc") {
                if let Ok(id) = rest.parse::<u32>() {
                    tags.dlcs.push(id);
                }
                continue;
            }
            if let Some(rest) = lower.strip_prefix("shard") {
                tags.shard = Some(rest.to_uppercase());
                continue;
            }
            if let Some(rest) = lower.strip_prefix("lqs") {
                tags.queue = rest.parse().ok();
                continue;
            }
            if let Some(rest) = lower.strip_prefix("etm") {
                tags.etm = rest.parse().ok();
                continue;
            }
            if let Some(rest) = lower.strip_prefix("entm") {
                tags.entm = rest.parse().ok();
                continue;
            }
            match lower.as_str() {
                "mod" | "modded" => tags.modded = true,
                "battleye" | "be" => tags.battleye = true,
                "privhive" | "privatehive" => tags.private_hive = true,
                "external" => tags.external = true,
                "no3rd" | "no3rdperson" => tags.no_third = true,
                "1pp" | "firstperson" | "firstpersononly" => tags.first_person_tag = true,
                "3pp" | "thirdperson" => {}
                _ => {}
            }
        }
        tags
    }

    /// Perspective heuristic.
    ///
    /// * explicit `1pp` / `firstperson` tokens always mean first person;
    /// * `no3rd` is treated as first person (its historical meaning), which is
    ///   wrong on 1.30+ servers affected by DZG-1327. The raw flag is exposed
    ///   in the UI so players can see what the server advertises.
    pub fn perspective(&self) -> Perspective {
        if self.first_person_tag {
            return Perspective::First;
        }
        if self.no_third {
            return Perspective::First;
        }
        if self.tokens.iter().any(|t| t.eq_ignore_ascii_case("3pp")) {
            return Perspective::Third;
        }
        Perspective::Unknown
    }
}

fn is_time_token(token: &str) -> bool {
    let mut parts = token.split(':');
    let (Some(h), Some(m), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if h.len() > 2 || m.len() != 2 {
        return false;
    }
    match (h.parse::<u32>(), m.parse::<u32>()) {
        (Ok(h), Ok(m)) => h < 24 && m < 60,
        _ => false,
    }
}

fn parse_mod_list(value: &str) -> Vec<u64> {
    value
        .split([';', '+', '|', ','])
        .filter_map(|part| part.trim().parse::<u64>().ok())
        .filter(|id| *id > 0)
        .collect()
}

fn parse_u32_list(value: &str) -> Vec<u32> {
    value
        .split([';', '+', '|', ','])
        .filter_map(|part| part.trim().parse::<u32>().ok())
        .collect()
}

/// Everything the launcher knows about one server.
#[derive(Clone, Debug, Default)]
pub struct ServerInfo {
    pub addr: ServerAddr,
    pub query_port: Option<u16>,
    pub name: String,
    pub map: String,
    pub folder: String,
    pub game: String,
    pub players: u16,
    pub max_players: u16,
    pub bots: u16,
    pub password: bool,
    pub vac: bool,
    pub ping_ms: u32,
    pub keywords: String,
    pub version: String,
    pub tags: DayzTags,
    pub rules: Option<ServerRules>,
    pub last_seen: u64,
    /// App id the server itself reported inside `A2S_INFO` (a `u16`, so DayZ's
    /// 221100 shows up as 24524). Only filled in by an actual UDP query:
    /// directories (Web API / 社区 API / master server) never carry it.
    pub reported_app_id: Option<u16>,
    /// 64-bit game id from the `A2S_INFO` EDF block, when the server sent one.
    pub reported_game_id: Option<u64>,
}

impl ServerInfo {
    pub fn mods(&self) -> Vec<DayzMod> {
        self.rules
            .as_ref()
            .map(|rules| rules.mods.clone())
            .unwrap_or_default()
    }

    pub fn mod_count(&self) -> usize {
        self.rules.as_ref().map(|r| r.mods.len()).unwrap_or(0)
    }

    pub fn mod_ids(&self) -> Vec<u64> {
        self.rules
            .as_ref()
            .map(|r| r.mod_ids())
            .unwrap_or_else(|| self.tags.mods.clone())
    }

    pub fn perspective(&self) -> Perspective {
        self.tags.perspective()
    }

    /// Official servers are hosted by Bohemia; community servers advertise
    /// `external`/`privHive`. This is a heuristic because the keyword set is
    /// controlled by the server operator.
    pub fn looks_official(&self) -> bool {
        !self.tags.external
            && !self.tags.private_hive
            && (self.name.starts_with("DayZ ") || self.name.starts_with("DayZ:"))
    }

    pub fn slots_label(&self) -> String {
        format!("{}/{}", self.players, self.max_players)
    }

    /// How healthy is the app id the server itself reports in `A2S_INFO`?
    ///
    /// `None` — no UDP query has run yet (directory rows never carry it).
    /// `Some(true)` — the server reported a DayZ app id (standard or
    /// experimental, both truncated to the A2S `u16` field).
    /// `Some(false)` — it reported something else (very often `0`), which is
    /// exactly what makes Steam answer "the application ID specified by the
    /// server is invalid" for `steam://connect/...` links.
    pub fn reported_app_id_ok(&self) -> Option<bool> {
        let reported = self.reported_app_id?;
        let standard = crate::DAYZ_APP_ID as u16;
        let experimental = crate::DAYZ_EXPERIMENTAL_APP_ID as u16;
        Some(reported == standard || reported == experimental)
    }

    pub fn apply_rules(&mut self, rules: ServerRules) {
        if self.map.is_empty() && !rules.island.is_empty() {
            self.map = rules.island.clone();
        }
        if self.version.is_empty() && !rules.required_version.is_empty() {
            self.version = rules.required_version.clone();
        }
        if !rules.mods.is_empty() {
            self.tags.modded = true;
        }
        self.rules = Some(rules);
    }

    fn search_blob(&self) -> String {
        format!(
            "{} {} {} {}",
            self.name,
            self.map,
            self.addr,
            self.version
        )
        .to_lowercase()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortKey {
    Players,
    Ping,
    Name,
    Map,
    Mods,
}

impl Default for SortKey {
    fn default() -> Self {
        SortKey::Players
    }
}

impl SortKey {
    pub fn label(self) -> &'static str {
        match self {
            SortKey::Players => "Players",
            SortKey::Ping => "Ping",
            SortKey::Name => "Name",
            SortKey::Map => "Map",
            SortKey::Mods => "Mods",
        }
    }
}

/// Server browser filters. `Default` shows everything.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerFilter {
    pub search: String,
    pub map: String,
    pub max_ping: u32,
    pub min_players: u16,
    pub hide_full: bool,
    pub hide_empty: bool,
    pub hide_password: bool,
    pub first_person_only: bool,
    pub hide_modded: bool,
    pub modded_only: bool,
    pub battleye_only: bool,
    pub official_only: bool,
    pub community_only: bool,
}

impl Default for ServerFilter {
    fn default() -> Self {
        Self {
            search: String::new(),
            map: String::new(),
            max_ping: 0,
            min_players: 0,
            hide_full: false,
            hide_empty: false,
            hide_password: false,
            first_person_only: false,
            hide_modded: false,
            modded_only: false,
            battleye_only: false,
            official_only: false,
            community_only: false,
        }
    }
}

impl ServerFilter {
    pub fn matches(&self, server: &ServerInfo) -> bool {
        if !self.search.trim().is_empty()
            && !util::contains_ignore_case(&server.search_blob(), self.search.trim())
        {
            return false;
        }
        if !self.map.trim().is_empty() && !server.map.eq_ignore_ascii_case(self.map.trim()) {
            return false;
        }
        if self.max_ping > 0 && server.ping_ms > self.max_ping {
            return false;
        }
        if server.players < self.min_players {
            return false;
        }
        if self.hide_full && server.max_players > 0 && server.players >= server.max_players {
            return false;
        }
        if self.hide_empty && server.players == 0 {
            return false;
        }
        if self.hide_password && server.password {
            return false;
        }
        if self.first_person_only && server.perspective() != Perspective::First {
            return false;
        }
        let modded = server.tags.modded || server.mod_count() > 0;
        if self.hide_modded && modded {
            return false;
        }
        if self.modded_only && !modded {
            return false;
        }
        if self.battleye_only && !server.tags.battleye {
            return false;
        }
        let official = server.looks_official();
        if self.official_only && !official {
            return false;
        }
        if self.community_only && official {
            return false;
        }
        true
    }
}

pub fn sort_servers(servers: &mut [ServerInfo], key: SortKey, descending: bool) {
    servers.sort_by(|a, b| {
        let ordering = match key {
            SortKey::Players => a.players.cmp(&b.players),
            SortKey::Ping => b.ping_ms.cmp(&a.ping_ms), // lower ping first by default
            SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortKey::Map => a.map.to_lowercase().cmp(&b.map.to_lowercase()),
            SortKey::Mods => a.mod_count().cmp(&b.mod_count()),
        };
        let ordering = if key == SortKey::Ping {
            // Invert so that "descending = worst ping" stays intuitive.
            ordering.reverse()
        } else {
            ordering
        };
        if descending {
            ordering.reverse()
        } else {
            ordering
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ServerInfo {
        ServerInfo {
            addr: ServerAddr::new("203.0.113.10", 2302),
            name: "DayZ US - NY 6053 (1st Person Only)".into(),
            map: "chernarusplus".into(),
            players: 42,
            max_players: 60,
            ping_ms: 80,
            tags: DayzTags::parse(
                "battleye,no3rd,external,privHive,shardABC123,lqs0,etm4.000000,entm5.000000,mod,isDLC4,09:32",
            ),
            ..Default::default()
        }
    }

    #[test]
    fn parses_real_keywords() {
        let tags = sample().tags;
        assert!(tags.battleye);
        assert!(tags.modded);
        assert!(tags.private_hive);
        assert!(tags.external);
        assert_eq!(tags.dlcs, vec![4]);
        assert_eq!(tags.shard.as_deref(), Some("ABC123"));
        assert_eq!(tags.queue, Some(0));
        assert_eq!(tags.time.as_deref(), Some("09:32"));
        assert_eq!(tags.perspective(), Perspective::First);
    }

    #[test]
    fn parses_keyword_mod_lists() {
        let tags = DayzTags::parse("modded,mods:1559212036;1564026768,battleye");
        assert_eq!(tags.mods, vec![1559212036, 1564026768]);
        assert!(tags.modded);
    }

    #[test]
    fn filters_and_sorts() {
        let server = sample();
        let filter = ServerFilter::default();
        assert!(filter.matches(&server));

        let mut filter = ServerFilter::default();
        filter.hide_modded = true;
        assert!(!filter.matches(&server));

        let mut filter = ServerFilter::default();
        filter.max_ping = 50;
        assert!(!filter.matches(&server));

        let mut filter = ServerFilter::default();
        filter.search = "ny 6053".into();
        assert!(filter.matches(&server));

        let mut list = vec![
            ServerInfo {
                players: 5,
                name: "B".into(),
                ..server.clone()
            },
            ServerInfo {
                players: 50,
                name: "A".into(),
                ..server.clone()
            },
        ];
        sort_servers(&mut list, SortKey::Players, true);
        assert_eq!(list[0].players, 50);
        sort_servers(&mut list, SortKey::Name, false);
        assert_eq!(list[0].name, "A");
    }

    #[test]
    fn official_heuristic() {
        let mut server = sample();
        server.tags.external = false;
        server.tags.private_hive = false;
        server.name = "DayZ DE 1150 (1st Person Only)".into();
        assert!(server.looks_official());
        server.tags.private_hive = true;
        assert!(!server.looks_official());
    }

    #[test]
    fn parses_steam_connect_urls() {
        assert_eq!(
            ServerAddr::parse("steam://connect/1.2.3.4:2500")
                .unwrap()
                .to_string(),
            "1.2.3.4:2500"
        );
        assert_eq!(ServerAddr::parse("1.2.3.4").unwrap().port, 2302);
    }

    #[test]
    fn reports_whether_the_server_app_id_is_usable() {
        // Directory rows never carry the A2S app id.
        let server = sample();
        assert_eq!(server.reported_app_id, None);
        assert_eq!(server.reported_app_id_ok(), None);

        // 221100 truncated to the A2S u16 field is what a healthy DayZ server
        // reports; the experimental build has its own app id.
        let mut server = sample();
        server.reported_app_id = Some(crate::DAYZ_APP_ID as u16);
        assert_eq!(server.reported_app_id_ok(), Some(true));
        server.reported_app_id = Some(crate::DAYZ_EXPERIMENTAL_APP_ID as u16);
        assert_eq!(server.reported_app_id_ok(), Some(true));

        // What many DayZ hosts really send, and what makes Steam answer
        // \"the application ID specified by the server is invalid\".
        server.reported_app_id = Some(0);
        assert_eq!(server.reported_app_id_ok(), Some(false));
        server.reported_app_id = Some(12345);
        assert_eq!(server.reported_app_id_ok(), Some(false));
    }
}
