//! Background work for the launcher UI.
//!
//! Every network or disk scan runs on its own thread; the UI thread only
//! drains [`Msg`] values on a short timer, so the window never blocks on a
//! slow server.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::Duration;

use dayz_core::directory::{fetch_directory, refresh_batch};
use dayz_core::dzsa::{DzsaClient, DzsaDirectory};
use dayz_core::mods::{ModLibrary, ModSettings};
use dayz_core::news::{NewsClient, NewsItem};
use dayz_core::query::{query_server, QueryOptions};
use dayz_core::server::{ServerAddr, ServerFilter, ServerInfo, SortKey};
use dayz_core::steam::GameInstall;
use dayz_core::workshop::{WorkshopClient, WorkshopItem};

/// How the browser was asked to build its list.
#[derive(Clone, Debug)]
pub struct BrowserRequest {
    /// Options used for the background `A2S_INFO` refresh.
    pub opts: QueryOptions,
    pub workers: usize,
    /// Pre-filter used to decide which rows are worth a UDP round trip.
    pub filter: ServerFilter,
    pub sort: SortKey,
    pub sort_desc: bool,
    /// Stop after this many rows (keeps a 5000-entry list responsive).
    pub max_query: usize,
}

pub enum Msg {
    /// The community directory responded with the complete server list.
    Directory(Result<Box<dayz_core::directory::Directory>, String>),
    /// One server finished its browser query.
    BatchItem(Box<ServerInfo>),
    /// Browser sweep finished (or failed early).
    BatchDone,
    /// Detailed query for the selected server (A2S fallback).
    Details(Result<Box<ServerInfo>, String>),
    /// Community directory (details + mod lists) finished.
    Dzsa(Result<Box<DzsaDirectory>, String>),
    /// Workshop scan finished.
    Mods(Box<ModLibrary>),
    /// News feed finished.
    News(Result<Vec<NewsItem>, String>),
    /// Workshop metadata for a server's mod list finished.
    ModMeta {
        ids: Vec<u64>,
        items: Result<Vec<WorkshopItem>, String>,
    },
}

pub struct Worker {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl Worker {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx }
    }

    pub fn sender(&self) -> Sender<Msg> {
        self.tx.clone()
    }

    /// Non blocking drain; called once per frame.
    pub fn poll(&self) -> Vec<Msg> {
        let mut out = Vec::new();
        while let Ok(msg) = self.rx.try_recv() {
            out.push(msg);
        }
        out
    }
}

fn spawn<F>(job: F)
where
    F: FnOnce() + Send + 'static,
{
    thread::spawn(job);
}

/// Ask the DayZ SA Launcher community API for the server list, then measure
/// the latency of a slice of it over UDP.
///
/// The community list already carries names, maps, player counts and mod
/// lists, so the UI gets usable rows immediately (`Msg::Directory`) and the
/// UDP sweep only measures ping and picks up changes (`Msg::BatchItem`).
pub fn refresh_servers(tx: Sender<Msg>, request: BrowserRequest) {
    spawn(move || {
        let directory = match fetch_directory(&DzsaClient::new()) {
            Ok(directory) => directory,
            Err(err) => {
                let _ = tx.send(Msg::Directory(Err(err.to_string())));
                return;
            }
        };

        let rows = directory.infos();
        let total = rows.len();
        if tx
            .send(Msg::Directory(Ok(Box::new(directory))))
            .is_err()
        {
            return;
        }

        // Only ask servers we would actually show.
        let mut targets: Vec<ServerInfo> = rows
            .iter()
            .filter(|info| request.filter.matches(info))
            .cloned()
            .collect();
        sort_servers_local(&mut targets, request.sort, request.sort_desc);
        targets.truncate(request.max_query.max(1).min(total.max(1)));

        let stream = refresh_batch(targets, request.opts, request.workers);
        for info in stream {
            if tx.send(Msg::BatchItem(Box::new(info))).is_err() {
                return;
            }
        }
        let _ = tx.send(Msg::BatchDone);
    });
}

fn sort_servers_local(servers: &mut [ServerInfo], key: SortKey, desc: bool) {
    servers.sort_by(|a, b| {
        let ordering = match key {
            SortKey::Players => a.players.cmp(&b.players),
            SortKey::Ping => b.ping_ms.cmp(&a.ping_ms),
            SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortKey::Map => a.map.to_lowercase().cmp(&b.map.to_lowercase()),
            SortKey::Mods => a.mod_count().cmp(&b.mod_count()),
        };
        if desc {
            ordering.reverse()
        } else {
            ordering
        }
    });
}

/// Download the DayZ SA Launcher community directory.
///
/// One ~14 MB request gives every published server its name, player count and
/// mod list, so the details panel and the mod list no longer depend on the
/// server answering `A2S_RULES`.
pub fn load_dzsa(tx: Sender<Msg>, timeout: Duration) {
    spawn(move || {
        let mut client = DzsaClient::new();
        client.timeout = timeout.max(Duration::from_secs(20));
        let result = client.fetch();
        let _ = tx.send(Msg::Dzsa(
            result.map(Box::new).map_err(|e| e.to_string()),
        ));
    });
}

/// Query one server with rules (`A2S_RULES`) so the mod list is available.
pub fn load_details(
    tx: Sender<Msg>,
    addr: ServerAddr,
    timeout: Duration,
) {
    spawn(move || {
        let opts = QueryOptions {
            timeout,
            attempts: 2,
            query_port: None,
            fetch_rules: true,
        };
        let result = query_server(&addr, &opts);
        let _ = tx.send(Msg::Details(result.map(Box::new).map_err(|e| e.to_string())));
    });
}

pub fn scan_mods(
    tx: Sender<Msg>,
    install: GameInstall,
    settings: ModSettings,
) {
    spawn(move || {
        let library = ModLibrary::scan(&install, &settings);
        let _ = tx.send(Msg::Mods(Box::new(library)));
    });
}

pub fn load_news(tx: Sender<Msg>) {
    spawn(move || {
        let result = NewsClient::new().fetch();
        let _ = tx.send(Msg::News(result.map_err(|e| e.to_string())));
    });
}

/// Fetch Workshop metadata (title, size, update time, preview) for `ids`.
///
/// `GetPublishedFileDetails` is public, so no key is needed.
pub fn load_mod_meta(tx: Sender<Msg>, ids: Vec<u64>) {
    if ids.is_empty() {
        return;
    }
    spawn(move || {
        let client = WorkshopClient::new();
        let items = client.details(&ids).map_err(|e| e.to_string());
        let _ = tx.send(Msg::ModMeta { ids, items });
    });
}
