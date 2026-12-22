//! One entry point for the server browser: pick a directory source, fetch the
//! list and (optionally) fill in anything the directory could not tell us.
//!
//! * [`ServerSource::WebApi`] — `IGameServersService/GetServerList/v1`. One
//!   HTTPS call returns addresses *and* metadata, so the UI can render a sorted
//!   list instantly. `A2S_INFO` is only used as a refresh / fallback.
//! * [`ServerSource::Master`] — the legacy UDP directory, addresses only.
//! * [`ServerSource::Dzsa`] — the DayZ SA Launcher community API. No key, and
//!   the payload already contains the mod list, so details need no UDP.
//! * [`ServerSource::Auto`] — Web API when a key exists, otherwise the master
//!   server.

use crate::dzsa::{DzsaClient, DzsaDirectory};
use crate::error::{Error, Result};
use crate::master::MasterClient;
use crate::query::{query_batch, QueryOptions};
use crate::server::{sort_servers, ServerInfo, SortKey};
use crate::webapi::{ServerSource, WebApiClient};
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// Server list + how it was obtained.
#[derive(Debug)]
pub struct Directory {
    pub source: ServerSource,
    /// Entries from the Web API, already de-duplicated. Empty for the master
    /// server source.
    pub entries: Vec<crate::webapi::ServerEntry>,
    /// Bare addresses (master server, or derived from `entries`).
    pub addrs: Vec<crate::server::ServerAddr>,
    /// Full community directory when the list came from (or was enriched by)
    /// the DayZ SA Launcher API; used to resolve details and mod lists.
    pub dzsa: Option<DzsaDirectory>,
}

impl Directory {
    pub fn len(&self) -> usize {
        self.entries
            .len()
            .max(self.addrs.len())
            .max(self.dzsa.as_ref().map(|d| d.len()).unwrap_or(0))
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Pre-filled rows for the browser; `ping_ms` is still 0 (unmeasured).
    ///
    /// With the DayZ SA Launcher directory the rows already carry `rules`
    /// (the mod list), so the browser can show mod counts without UDP.
    pub fn infos(&self) -> Vec<ServerInfo> {
        if let Some(dzsa) = &self.dzsa {
            return dzsa.infos();
        }
        let mut infos: Vec<ServerInfo> = self
            .entries
            .iter()
            .map(|entry| entry.to_info())
            .collect();
        sort_servers(&mut infos, SortKey::Players, true);
        infos
    }
}

/// Which source a request will really use, given the config.
pub fn resolved_source(source: ServerSource, has_key: bool) -> ServerSource {
    match source {
        ServerSource::Auto => {
            if has_key {
                ServerSource::WebApi
            } else {
                ServerSource::Master
            }
        }
        other => other,
    }
}

/// Rules for one address: the community directory first (no UDP), A2S as the
/// last resort for servers nobody published.
pub fn rules_from_dzsa(dzsa: Option<&DzsaDirectory>, addr: &crate::server::ServerAddr) -> Option<crate::rules::ServerRules> {
    dzsa.and_then(|directory| directory.rules_for(addr))
}

/// Fetch the DayZ server directory.
pub fn fetch_directory(
    app_id: u32,
    source: ServerSource,
    web_api: Option<&WebApiClient>,
    dzsa: &DzsaClient,
    master: &MasterClient,
) -> Result<Directory> {
    let effective = resolved_source(source, web_api.is_some());
    match effective {
        ServerSource::WebApi => {
            let Some(client) = web_api else {
                return Err(Error::config(
                    "no Steam Web API key configured. Add one in Settings (free at \
                     https://steamcommunity.com/dev/apikey), set STEAM_WEB_API_KEY, \
                     or switch the server source to the master server.",
                ));
            };
            let entries = client.list(app_id)?;
            let addrs = entries.iter().map(|entry| entry.addr.clone()).collect();
            Ok(Directory {
                source: ServerSource::WebApi,
                entries,
                addrs,
                dzsa: None,
            })
        }
        ServerSource::Dzsa => {
            let directory = dzsa.fetch()?;
            Ok(Directory {
                addrs: directory.servers.iter().map(|s| s.addr.clone()).collect(),
                entries: directory.entries(),
                source: ServerSource::Dzsa,
                dzsa: Some(directory),
            })
        }
        ServerSource::Master | ServerSource::Auto => {
            let addrs = master.list(app_id)?;
            Ok(Directory {
                source: ServerSource::Master,
                entries: Vec::new(),
                addrs,
                dzsa: None,
            })
        }
    }
}

/// Merge freshly queried `A2S_INFO` results into directory rows.
///
/// Directory rows keep their position (and therefore their place in the
/// player-count sort) while missing details are filled in; servers that were
/// not in the directory are appended.
pub fn merge_queries(
    mut infos: Vec<ServerInfo>,
    queried: impl IntoIterator<Item = ServerInfo>,
) -> Vec<ServerInfo> {
    let mut index: HashMap<String, usize> = infos
        .iter()
        .enumerate()
        .map(|(i, info)| (info.addr.to_string(), i))
        .collect();

    for update in queried {
        let key = update.addr.to_string();
        let Some(&position) = index.get(&key) else {
            index.insert(key, infos.len());
            infos.push(update);
            continue;
        };
        let row = &mut infos[position];
        // `A2S_INFO` is authoritative, but an empty field never wins: some
        // proxies answer with blank names.
        let keep_name = update.name.trim().is_empty();
        let keep_map = update.map.trim().is_empty();
        let fallback_name = row.name.clone();
        let fallback_map = row.map.clone();
        let rules = update.rules.clone().or_else(|| row.rules.clone());

        *row = update;
        if keep_name {
            row.name = fallback_name;
        }
        if keep_map {
            row.map = fallback_map;
        }
        row.rules = rules;
        row.ping_ms = row.ping_ms.max(1);
    }
    infos
}

/// Apply one `A2S_INFO` result to an existing row.
///
/// Empty name/map fields keep the directory value (some proxies answer with
/// blanks) and an existing rules blob is never dropped.
pub fn merge_into(row: &mut ServerInfo, update: ServerInfo) {
    let name = std::mem::take(&mut row.name);
    let map = std::mem::take(&mut row.map);
    let rules = row.rules.take();
    *row = update;
    if row.name.trim().is_empty() {
        row.name = name;
    }
    if row.map.trim().is_empty() {
        row.map = map;
    }
    if row.rules.is_none() {
        row.rules = rules;
    }
    row.ping_ms = row.ping_ms.max(1);
}

/// Refresh a slice of the directory over UDP (`A2S_INFO`, optionally rules) and
/// stream the results. Used to replace "0/0, no name" rows and to measure ping.
pub fn refresh_batch(
    infos: Vec<ServerInfo>,
    opts: QueryOptions,
    workers: usize,
) -> Receiver<ServerInfo> {
    let addrs = infos.into_iter().map(|info| info.addr).collect();
    query_batch(addrs, opts, workers)
}

/// Timeout helper used by callers that want the config value.
pub fn http_timeout_ms(query_timeout_ms: u64) -> Duration {
    Duration::from_millis((query_timeout_ms * 4).clamp(4_000, 30_000))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::{ServerAddr, ServerInfo};

    fn info(addr: &str, name: &str, players: u16) -> ServerInfo {
        ServerInfo {
            addr: ServerAddr::parse(addr).unwrap(),
            name: name.to_string(),
            players,
            max_players: 60,
            ..Default::default()
        }
    }

    #[test]
    fn auto_source_needs_a_key_for_the_web_api() {
        assert_eq!(
            resolved_source(ServerSource::Auto, true),
            ServerSource::WebApi
        );
        assert_eq!(
            resolved_source(ServerSource::Auto, false),
            ServerSource::Master
        );
        assert_eq!(
            resolved_source(ServerSource::Master, true),
            ServerSource::Master
        );
    }

    #[test]
    fn web_api_without_key_is_reported_clearly() {
        let err = fetch_directory(
            crate::DAYZ_APP_ID,
            ServerSource::WebApi,
            None,
            &DzsaClient::new(),
            &MasterClient::new(),
        )
        .unwrap_err();
        assert!(err.to_string().contains("Web API key"), "{err}");
    }

    #[test]
    fn merge_fills_gaps_without_duplicating() {
        let rows = vec![
            info("203.0.113.10:2302", "From directory", 0),
            info("198.51.100.7:2302", "", 0),
        ];
        let queried = vec![
            {
                let mut q = info("203.0.113.10:2302", "From A2S", 12);
                q.ping_ms = 45;
                q.query_port = Some(27016);
                q
            },
            {
                let mut q = info("192.0.2.99:2302", "New arrival", 3);
                q.ping_ms = 80;
                q
            },
        ];
        let merged = merge_queries(rows, queried);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].name, "From A2S");
        assert_eq!(merged[0].players, 12);
        assert_eq!(merged[0].ping_ms, 45);
        assert_eq!(merged[0].query_port, Some(27016));
        assert_eq!(merged[1].name, "");
        assert_eq!(merged[2].name, "New arrival");
    }

    #[test]
    fn merge_keeps_directory_name_when_a2s_has_none() {
        let rows = vec![info("203.0.113.10:2302", "Directory", 40)];
        let mut update = info("203.0.113.10:2302", "", 41);
        update.ping_ms = 12;
        let merged = merge_queries(rows, vec![update]);
        assert_eq!(merged[0].name, "Directory");
        assert_eq!(merged[0].players, 41);
        assert_eq!(merged[0].ping_ms, 12);
    }
}
