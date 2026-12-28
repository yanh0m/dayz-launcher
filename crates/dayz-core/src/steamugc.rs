//! Workshop subscriptions and downloads through the Steamworks SDK.
//!
//! The launcher no longer shells out to Valve's `steamcmd`. Instead it links
//! against the Steamworks SDK (`bevy_steamworks` → `steamworks` crate) and
//! talks to the **running local Steam client**, exactly like a game does:
//!
//! * `ISteamUGC::SubscribeItem` adds the item to the user's Workshop
//!   subscriptions,
//! * `ISteamUGC::DownloadItem` makes the Steam client fetch it into
//!   `steamapps/workshop/content/221100/<id>` (the same folder DayZ reads),
//! * `GetItemState` / `GetItemDownloadInfo` / `GetItemInstallInfo` report
//!   progress, and `DownloadItemResult_t` is the per-item completion callback.
//!
//! Everything Steam-specific lives behind [`SteamUgc`]; the state machine that
//! turns `ItemState` into [`ItemCondition`] is pure and unit tested without a
//! Steam installation.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy_app::App;
use bevy_steamworks::{
    Client, DownloadItemResult, ItemState, PublishedFileId, SteamAPIInitError, SteamworksPlugin,
};

/// Give up waiting for a download session after this long.
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(45 * 60);

/// What the Steam client reports about one Workshop item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemCondition {
    /// Subscribed and fully downloaded on disk.
    Installed,
    /// Subscribed and Steam is downloading it right now.
    Downloading,
    /// Subscribed but not fully downloaded (queued, or an update is pending).
    Queued,
    /// Not in the subscription list at all.
    NotSubscribed,
}

impl ItemCondition {
    /// Collapse the bit flags Steam returns into one condition.
    pub fn from_state(state: ItemState) -> Self {
        let downloading =
            state.contains(ItemState::DOWNLOADING) || state.contains(ItemState::DOWNLOAD_PENDING);
        let installed = state.contains(ItemState::INSTALLED);
        let needs_update = state.contains(ItemState::NEEDS_UPDATE);
        let subscribed = state.contains(ItemState::SUBSCRIBED);
        if downloading {
            ItemCondition::Downloading
        } else if installed && !needs_update {
            ItemCondition::Installed
        } else if subscribed || installed || needs_update {
            ItemCondition::Queued
        } else {
            ItemCondition::NotSubscribed
        }
    }

    /// English label (the headless CLI and the tests use this).
    pub fn label(self) -> &'static str {
        match self {
            ItemCondition::Installed => "Installed",
            ItemCondition::Downloading => "Downloading",
            ItemCondition::Queued => "Queued",
            ItemCondition::NotSubscribed => "Not subscribed",
        }
    }

    /// Chinese label for the window.
    pub fn label_zh(self) -> &'static str {
        match self {
            ItemCondition::Installed => "已安装",
            ItemCondition::Downloading => "下载中",
            ItemCondition::Queued => "等待下载",
            ItemCondition::NotSubscribed => "未订阅",
        }
    }

    pub fn is_ready(self) -> bool {
        self == ItemCondition::Installed
    }
}

/// Callback events collected from Steam while the launcher polls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UgcEvent {
    /// One `SubscribeItem` call finished.
    Subscribed { id: u64, ok: bool },
    /// Steam finished a `DownloadItem` call for this item.
    Download { id: u64, ok: bool },
}

/// Result of [`SteamUgc::ensure`]: what was done for every requested id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnsureReport {
    /// Ids that were not subscribed and got a `SubscribeItem` call.
    pub subscribed: Vec<u64>,
    /// Ids Steam is now downloading (newly subscribed, missing or outdated).
    pub downloading: Vec<u64>,
    /// Ids that were already installed and up to date.
    pub ready: Vec<u64>,
    /// Ids Steam refused to download (bad id, private item, ...).
    pub refused: Vec<u64>,
}

impl EnsureReport {
    /// Ids that were either newly subscribed, already ready or refused.
    /// (Downloading ids may repeat the newly subscribed ones.)
    pub fn total(&self) -> usize {
        self.subscribed.len() + self.ready.len() + self.refused.len()
    }

    /// True when nothing was refused.
    pub fn is_ok(&self) -> bool {
        self.refused.is_empty()
    }
}

/// The subset of `InstallInfo` worth keeping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallInfoLite {
    pub folder: String,
    pub size_on_disk: u64,
    pub timestamp: u32,
}

/// A live link to the local Steam client's Workshop interface.
pub struct SteamUgc {
    app: App,
    client: Client,
    events: Arc<Mutex<Vec<UgcEvent>>>,
    app_id: u32,
}

impl SteamUgc {
    /// Connect to the running Steam client for `app_id` (221100 for DayZ).
    ///
    /// `SteamworksPlugin` is the Bevy plugin from `bevy_steamworks`: it stores
    /// the Steamworks client as a resource and pumps callbacks from the `First`
    /// schedule, so [`SteamUgc::pump`] (an `App::update`) is all this module
    /// has to call.
    pub fn init(app_id: u32) -> std::result::Result<Self, String> {
        let plugin = SteamworksPlugin::init_app(app_id).map_err(describe_init_error)?;
        let mut app = App::new();
        app.add_plugins(plugin);
        let client = app.world().resource::<Client>().clone();

        let events: Arc<Mutex<Vec<UgcEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        client.register_callback::<DownloadItemResult, _>(move |result: DownloadItemResult| {
            if let Ok(mut guard) = sink.lock() {
                guard.push(UgcEvent::Download {
                    id: result.published_file_id.0,
                    ok: result.error.is_none(),
                });
            }
        });

        Ok(Self {
            app,
            client,
            events,
            app_id,
        })
    }

    /// Run one Steam callback frame. Call this regularly (every UI tick).
    pub fn pump(&mut self) {
        self.app.update();
    }

    /// Drain the events collected since the last call.
    pub fn take_events(&mut self) -> Vec<UgcEvent> {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    pub fn app_id(&self) -> u32 {
        self.app_id
    }

    /// The Steam account currently logged in, when Steam reports one.
    pub fn account_id(&self) -> Option<u32> {
        let id = self.client.user().steam_id();
        (!id.is_invalid()).then(|| id.account_id().raw())
    }

    /// Raw Steam item state flags.
    pub fn raw_state(&self, id: u64) -> ItemState {
        self.client.ugc().item_state(PublishedFileId(id))
    }

    /// Condensed condition for one item.
    pub fn condition(&self, id: u64) -> ItemCondition {
        ItemCondition::from_state(self.raw_state(id))
    }

    /// Subscribed and downloaded, nothing left to do.
    pub fn is_installed(&self, id: u64) -> bool {
        self.condition(id).is_ready()
    }

    /// `(downloaded, total)` bytes while Steam is downloading.
    pub fn download_progress(&self, id: u64) -> Option<(u64, u64)> {
        let (current, total) = self.client.ugc().item_download_info(PublishedFileId(id))?;
        (total > 0).then_some((current, total))
    }

    /// Where Steam put the item and how big it is.
    pub fn install_info(&self, id: u64) -> Option<InstallInfoLite> {
        self.client
            .ugc()
            .item_install_info(PublishedFileId(id))
            .map(|info| InstallInfoLite {
                folder: info.folder,
                size_on_disk: info.size_on_disk,
                timestamp: info.timestamp,
            })
    }

    /// Number of Workshop items the account is subscribed to.
    pub fn subscribed_count(&self) -> usize {
        self.client.ugc().subscribed_items(true).len()
    }

    /// Subscribe to every item that is not subscribed yet, then ask Steam to
    /// download everything that is not installed (or needs an update).
    pub fn ensure(&mut self, ids: &[u64]) -> EnsureReport {
        let ugc = self.client.ugc();
        let mut report = EnsureReport::default();
        let mut seen = std::collections::HashSet::new();
        for &id in ids {
            if id == 0 || !seen.insert(id) {
                continue;
            }
            let file = PublishedFileId(id);
            let state = ugc.item_state(file);
            let condition = ItemCondition::from_state(state);
            let subscribed = state.contains(ItemState::SUBSCRIBED) || state.contains(ItemState::INSTALLED);
            if !subscribed {
                let sink = Arc::clone(&self.events);
                ugc.subscribe_item(file, move |result| {
                    if let Ok(mut guard) = sink.lock() {
                        guard.push(UgcEvent::Subscribed {
                            id,
                            ok: result.is_ok(),
                        });
                    }
                });
                report.subscribed.push(id);
            }
            match condition {
                ItemCondition::Installed => {
                    report.ready.push(id);
                    continue;
                }
                ItemCondition::Downloading => {
                    report.downloading.push(id);
                    continue;
                }
                _ => {}
            }
            // Newly subscribed, queued or outdated: ask Steam to fetch it.
            if ugc.download_item(file, true) {
                report.downloading.push(id);
            } else {
                report.refused.push(id);
            }
        }
        report
    }

    /// Ask Steam to (re)download these ids; returns the ones it refused.
    pub fn request_download(&mut self, ids: &[u64]) -> Vec<u64> {
        let ugc = self.client.ugc();
        let mut refused = Vec::new();
        for &id in ids {
            if id == 0 {
                continue;
            }
            if !ugc.download_item(PublishedFileId(id), true) {
                refused.push(id);
            }
        }
        refused
    }
}

/// Where a Workshop item lives once Steam downloaded it.
pub fn workshop_content_dir(workshop_dir: &Path, id: u64) -> PathBuf {
    workshop_dir.join(id.to_string())
}

/// True when a download session started at `started` has run too long.
pub fn timed_out(started: Instant, now: Instant) -> bool {
    now.saturating_duration_since(started) >= DOWNLOAD_TIMEOUT
}

/// Short human readable byte size for the download strip.
pub fn human_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let value = bytes as f64;
    if value < KB {
        format!("{bytes} B")
    } else if value < KB * KB {
        format!("{:.1} KB", value / KB)
    } else if value < KB * KB * KB {
        format!("{:.1} MB", value / (KB * KB))
    } else {
        format!("{:.2} GB", value / (KB * KB * KB))
    }
}

/// Turn a Steamworks init failure into an actionable Chinese message.
pub fn describe_init_error(err: SteamAPIInitError) -> String {
    match err {
        SteamAPIInitError::NoSteamClient(_) => {
            "无法连接 Steam 客户端：请确认 Steam 已启动并已登录，然后重试。".to_string()
        }
        SteamAPIInitError::VersionMismatch(_) => {
            "Steam 客户端版本过旧，无法加载 Steamworks 接口：请更新 Steam 后重试。".to_string()
        }
        SteamAPIInitError::FailedGeneric(message) => {
            format!("Steamworks 初始化失败：{message}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn condition_covers_all_state_combinations() {
        assert_eq!(
            ItemCondition::from_state(ItemState::SUBSCRIBED | ItemState::INSTALLED),
            ItemCondition::Installed
        );
        assert_eq!(
            ItemCondition::from_state(ItemState::empty()),
            ItemCondition::NotSubscribed
        );
        assert_eq!(
            ItemCondition::from_state(ItemState::SUBSCRIBED),
            ItemCondition::Queued
        );
        assert_eq!(
            ItemCondition::from_state(ItemState::SUBSCRIBED | ItemState::DOWNLOADING),
            ItemCondition::Downloading
        );
        assert_eq!(
            ItemCondition::from_state(ItemState::SUBSCRIBED | ItemState::INSTALLED | ItemState::NEEDS_UPDATE),
            ItemCondition::Queued
        );
        assert_eq!(
            ItemCondition::from_state(ItemState::DOWNLOAD_PENDING),
            ItemCondition::Downloading
        );
    }

    #[test]
    fn condition_labels_are_stable() {
        assert_eq!(ItemCondition::Installed.label(), "Installed");
        assert_eq!(ItemCondition::NotSubscribed.label_zh(), "未订阅");
        assert!(ItemCondition::Installed.is_ready());
        assert!(!ItemCondition::Queued.is_ready());
    }

    #[test]
    fn ensure_report_helpers() {
        let report = EnsureReport {
            subscribed: vec![1],
            downloading: vec![1, 2],
            ready: vec![3],
            refused: vec![],
        };
        assert!(report.is_ok());
        assert_eq!(report.total(), 2);
        let bad = EnsureReport {
            refused: vec![9],
            ..Default::default()
        };
        assert!(!bad.is_ok());
    }

    #[test]
    fn formats_byte_sizes() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(2048), "2.0 KB");
        assert_eq!(human_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(human_bytes(3 * 1024 * 1024 * 1024), "3.00 GB");
    }

    #[test]
    fn timeout_and_paths() {
        let start = Instant::now();
        assert!(!timed_out(start, start));
        assert!(timed_out(start, start + DOWNLOAD_TIMEOUT));
        assert_eq!(
            workshop_content_dir(Path::new("/games/steamapps/workshop/content/221100"), 42),
            PathBuf::from("/games/steamapps/workshop/content/221100/42")
        );
    }

    #[test]
    fn init_errors_are_explained_in_chinese() {
        let hint = describe_init_error(SteamAPIInitError::NoSteamClient("x".into()));
        assert!(hint.contains("Steam 客户端"), "{hint}");
        let hint = describe_init_error(SteamAPIInitError::VersionMismatch("x".into()));
        assert!(hint.contains("更新 Steam"), "{hint}");
        let hint = describe_init_error(SteamAPIInitError::FailedGeneric("boom".into()));
        assert!(hint.contains("boom"), "{hint}");
    }
}
