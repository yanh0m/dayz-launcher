//! One entry point for the server browser: fetch the DayZ SA Launcher
//! community list and (optionally) fill in anything it could not tell us.
//!
//! The community API (<https://dayzsalauncher.com>) is the only list source:
//! one keyless HTTPS request returns addresses *and* metadata (name, map,
//! player counts, version, mod list), so the browser can render and rank rows
//! instantly. `A2S_INFO` is used afterwards only to measure latency and to
//! refresh rows, never to discover servers.

use crate::dzsa::{DzsaClient, DzsaDirectory};
use crate::error::Result;
use crate::query::{query_batch, QueryOptions};
use crate::server::ServerInfo;
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// Label shown wherever the UI or CLI names the list source.
pub const SOURCE_LABEL: &str = "DayZ SA Launcher 社区 API";

/// Server list plus the parsed community directory behind it.
#[derive(Debug)]
pub struct Directory {
    pub dzsa: DzsaDirectory,
}

impl Directory {
    pub fn len(&self) -> usize {
        self.dzsa.len()
    }

    pub fn is_empty(&self) -> bool {
        self.dzsa.is_empty()
    }

    /// Pre-filled rows for the browser; `ping_ms` is still 0 (unmeasured).
    /// Every row already carries `rules` (the mod list), so the browser can
    /// show mod counts without a single UDP packet.
    pub fn infos(&self) -> Vec<ServerInfo> {
        self.dzsa.infos()
    }
}

/// Fetch the DayZ server list. The community API is the only source: no Steam
/// Web API key, no master server, no UDP discovery.
pub fn fetch_directory(dzsa: &DzsaClient) -> Result<Directory> {
    Ok(Directory { dzsa: dzsa.fetch()? })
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
