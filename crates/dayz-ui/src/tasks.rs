//! Background work for the launcher UI.
//!
//! Every network or disk scan runs on its own thread; the UI thread only
//! drains [`Msg`] values. Each worker holds a clone of the `egui::Context` and
//! calls `request_repaint()`, so the window never blocks on a slow server.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::Duration;

use dayz_core::directory::{fetch_directory, refresh_batch};
use dayz_core::dzsa::{DzsaClient, DzsaDirectory};
use dayz_core::master::MasterClient;
use dayz_core::mods::{ModLibrary, ModSettings};
use dayz_core::news::{NewsClient, NewsItem};
use dayz_core::query::{query_server, QueryOptions};
use dayz_core::server::{ServerAddr, ServerFilter, ServerInfo, SortKey};
use dayz_core::steam::GameInstall;
use dayz_core::steamcmd::{DownloadReport, SteamCmd};
use dayz_core::webapi::{ServerSource, WebApiClient};
use dayz_core::workshop::{WorkshopClient, WorkshopItem};

/// How the browser was asked to build its list.
#[derive(Clone, Debug)]
pub struct BrowserRequest {
    pub app_id: u32,
    /// Web API client when a key is available (`None` = master server only).
    pub web_api: Option<WebApiClient>,
    pub source: ServerSource,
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
    /// The directory responded: rows (Web API) or plain addresses (master).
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
    /// `GetServerList` smoke test from the Settings tab.
    KeyCheck(Result<String, String>),
    /// Workshop metadata for a server's mod list finished.
    ModMeta {
        ids: Vec<u64>,
        items: Result<Vec<WorkshopItem>, String>,
    },
    /// SteamCMD finished (or failed to start).
    ModDownload {
        ids: Vec<u64>,
        result: Result<Box<DownloadReport>, String>,
    },
    /// SteamCMD discovery result for the Settings tab.
    SteamCmdCheck(Result<String, String>),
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

fn spawn<F>(ctx: &egui::Context, job: F)
where
    F: FnOnce() + Send + 'static,
{
    let ctx = ctx.clone();
    thread::spawn(move || {
        job();
        ctx.request_repaint();
    });
}

/// Ask Steam for the server list, then refresh a slice of it over UDP.
///
/// With a Web API key the list already carries names, maps and player counts,
/// so the UI gets usable rows immediately (`Msg::Directory`) and the UDP sweep
/// only measures ping and picks up changes (`Msg::BatchItem`).
pub fn refresh_servers(ctx: &egui::Context, tx: Sender<Msg>, request: BrowserRequest) {
    spawn(ctx, move || {
        let master = MasterClient::new();
        let directory = match fetch_directory(
            request.app_id,
            request.source,
            request.web_api.as_ref(),
            &DzsaClient::new(),
            &master,
        ) {
            Ok(directory) => directory,
            Err(err) => {
                let _ = tx.send(Msg::Directory(Err(err.to_string())));
                return;
            }
        };

        let mut rows = directory.infos();
        if rows.is_empty() && !directory.addrs.is_empty() {
            // The master server only knows addresses: build placeholder rows.
            rows = directory
                .addrs
                .iter()
                .map(|addr| ServerInfo {
                    addr: addr.clone(),
                    ..Default::default()
                })
                .collect();
        }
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
pub fn load_dzsa(ctx: &egui::Context, tx: Sender<Msg>, timeout: Duration) {
    spawn(ctx, move || {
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
    ctx: &egui::Context,
    tx: Sender<Msg>,
    addr: ServerAddr,
    timeout: Duration,
) {
    spawn(ctx, move || {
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
    ctx: &egui::Context,
    tx: Sender<Msg>,
    install: GameInstall,
    settings: ModSettings,
) {
    spawn(ctx, move || {
        let library = ModLibrary::scan(&install, &settings);
        let _ = tx.send(Msg::Mods(Box::new(library)));
    });
}

/// Ask `IGameServersService/GetServerList/v1` for one page and report how many
/// servers the key can see. Used by the "Test" button in Settings.
pub fn test_web_api(ctx: &egui::Context, tx: Sender<Msg>, client: WebApiClient, app_id: u32) {
    spawn(ctx, move || {
        let mut client = client;
        client.limit = 100;
        client.attempts = 2;
        let result = client
            .list(app_id)
            .map(|entries| {
                format!(
                    "GetServerList OK — the key can see {} DayZ server(s) (first page of {})",
                    entries.len(),
                    client.limit
                )
            })
            .map_err(|e| e.to_string());
        let _ = tx.send(Msg::KeyCheck(result));
    });
}

pub fn load_news(ctx: &egui::Context, tx: Sender<Msg>) {
    spawn(ctx, move || {
        let result = NewsClient::new().fetch();
        let _ = tx.send(Msg::News(result.map_err(|e| e.to_string())));
    });
}

/// Fetch Workshop metadata (title, size, update time, preview) for `ids`.
///
/// Runs without a Web API key: `GetPublishedFileDetails` is public.
pub fn load_mod_meta(ctx: &egui::Context, tx: Sender<Msg>, ids: Vec<u64>) {
    if ids.is_empty() {
        return;
    }
    spawn(ctx, move || {
        let client = WorkshopClient::new();
        let items = client.details(&ids).map_err(|e| e.to_string());
        let _ = tx.send(Msg::ModMeta { ids, items });
    });
}

/// Download Workshop items with SteamCMD. Blocks until SteamCMD exits.
pub fn download_mods(ctx: &egui::Context, tx: Sender<Msg>, cmd: SteamCmd, ids: Vec<u64>) {
    if ids.is_empty() {
        return;
    }
    spawn(ctx, move || {
        let result = cmd
            .download(&ids)
            .map(Box::new)
            .map_err(|e| e.to_string());
        let _ = tx.send(Msg::ModDownload { ids, result });
    });
}

/// Report which SteamCMD would be used and where the mods land.
pub fn check_steamcmd(
    ctx: &egui::Context,
    tx: Sender<Msg>,
    configured: Option<std::path::PathBuf>,
    workshop_dir: Option<std::path::PathBuf>,
) {
    spawn(ctx, move || {
        let result = SteamCmd::detect(configured.as_deref(), workshop_dir)
            .map(|cmd| {
                format!(
                    "已找到 SteamCMD：{}\n下载目录：{}",
                    cmd.program.display(),
                    cmd.workshop_dir.display()
                )
            })
            .map_err(|e| e.to_string());
        let _ = tx.send(Msg::SteamCmdCheck(result));
    });
}
