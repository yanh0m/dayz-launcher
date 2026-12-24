//! Application state and the eframe glue.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use dayz_core::launch::{LaunchMethod, LaunchPlan, LaunchRequest, ServerTarget};
use dayz_core::modlist::{self, ServerModList};
use dayz_core::mods::{plan_for_server, ModLibrary};
use dayz_core::dzsa::DzsaDirectory;
use dayz_core::news::NewsItem;
use dayz_core::query::QueryOptions;
use dayz_core::rules::ServerRules;
use dayz_core::server::{ServerAddr, ServerFilter, ServerInfo, SortKey};
use dayz_core::steam::{self, GameInstall, SteamInstall};
use dayz_core::webapi::ServerSource;
use dayz_core::workshop::{WorkshopCache, WorkshopItem};
use dayz_core::{util, ConfigStore};

use crate::tasks::{self, Msg, Worker};

/// How many directory rows the background sweep asks over UDP. The Web API
/// already delivered names and player counts, so this is a comfort limit, not
/// a data requirement.
const MAX_UDP_REFRESH: usize = 400;
use crate::{panels, servers};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Play,
    Servers,
    Mods,
    Parameters,
    News,
    Settings,
}

impl Tab {
    pub const ALL: [(Tab, &'static str); 6] = [
        (Tab::Play, "开始游戏"),
        (Tab::Servers, "服务器"),
        (Tab::Mods, "模组"),
        (Tab::Parameters, "启动参数"),
        (Tab::News, "新闻"),
        (Tab::Settings, "设置"),
    ];
}

pub struct Toast {
    pub text: String,
    pub error: bool,
    pub until: Instant,
}

pub struct DayzApp {
    pub store: ConfigStore,
    pub steam: Option<SteamInstall>,
    pub install: Option<GameInstall>,
    pub mods: ModLibrary,
    pub tab: Tab,
    pub worker: Worker,

    /// Browser results, in arrival order. Filtering/sorting happens each frame.
    pub servers: Vec<ServerInfo>,
    pub filter: ServerFilter,
    pub sort: SortKey,
    pub sort_desc: bool,
    pub selected: Option<ServerAddr>,
    pub details: Option<ServerInfo>,
    pub details_busy: bool,
    pub browser_busy: bool,
    pub browser_total: usize,
    pub browser_done: usize,
    /// Directory rows still to be refreshed over UDP.
    pub browser_pending: usize,
    /// Which directory produced the current list.
    pub browser_source: Option<ServerSource>,
    /// DayZ SA Launcher community directory (details + mod lists, no UDP).
    pub dzsa: Option<DzsaDirectory>,
    pub dzsa_busy: bool,
    pub dzsa_error: Option<String>,
    pub server_password: String,

    pub connect_addr: String,
    pub connect_password: String,
    /// The «加入服务器» confirmation dialog (server mods + local state).
    pub join_dialog: Option<crate::joindialog::JoinDialog>,

    pub news: Vec<NewsItem>,
    pub news_busy: bool,

    /// Settings tab text fields (committed on save).
    pub steam_root_text: String,
    pub dayz_root_text: String,
    pub extra_args_text: String,

    pub key_check_busy: bool,
    pub mods_busy: bool,
    /// Workshop metadata cache, shared across servers (no API key needed).
    pub mod_meta: WorkshopCache,
    /// `(addr, mod ids)` currently being fetched from Steam.
    pub mod_meta_busy: Option<(ServerAddr, Vec<u64>)>,
    pub mod_meta_error: Option<String>,
    /// SteamCMD download in flight: the ids requested.
    pub mod_download_busy: Option<Vec<u64>>,
    /// Result of the last SteamCMD run, shown in the details panel.
    pub mod_download_log: Option<String>,
    pub steamcmd_check_busy: bool,
    pub steamcmd_status: Option<String>,
    /// One-time Steam Guard code; kept in memory only and cleared after a run.
    pub steamcmd_guard: String,
    /// Filter text for the server required-mod list.
    pub mod_filter: String,
    /// Servers whose missing mods were already auto-downloaded once, so the
    /// automatic path cannot loop on a server whose mods never resolve.
    pub auto_downloaded: std::collections::HashSet<ServerAddr>,
    pub toast: Option<Toast>,
    /// Which CJK font was found at startup (`None` means no Chinese glyphs).
    pub cjk_font: Option<crate::fonts::LoadedFont>,
    applied_scale: f32,
    last_saved: Instant,
}

impl DayzApp {
    pub fn new(ctx: &egui::Context, store: ConfigStore) -> Self {
        ctx.set_visuals(egui::Visuals::dark());
        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size.y = 22.0;
        style.visuals.window_rounding = egui::Rounding::same(6.0);
        ctx.set_style(style);

        // egui's bundled fonts carry no CJK glyphs: register a system font as a
        // fallback before the first frame is painted.
        let cjk_font = crate::fonts::install(ctx);

        let warning = store.warning.clone();
        let scale = store.config.ui_scale.clamp(0.75, 2.0);
        ctx.set_pixels_per_point(scale);

        let filter = store.config.filter.clone();
        let sort = store.config.sort;
        let sort_desc = store.config.sort_desc;

        let mut app = Self {
            store,
            steam: None,
            install: None,
            mods: ModLibrary::default(),
            tab: Tab::Play,
            worker: Worker::new(),
            servers: Vec::new(),
            filter,
            sort,
            sort_desc,
            selected: None,
            details: None,
            details_busy: false,
            browser_busy: false,
            browser_total: 0,
            browser_done: 0,
            browser_pending: 0,
            browser_source: None,
            dzsa: None,
            dzsa_busy: false,
            dzsa_error: None,
            server_password: String::new(),
            connect_addr: String::new(),
            connect_password: String::new(),
            join_dialog: None,
            news: Vec::new(),
            news_busy: false,
            steam_root_text: String::new(),
            dayz_root_text: String::new(),
            extra_args_text: String::new(),
            key_check_busy: false,
            mods_busy: false,
            mod_meta: WorkshopCache::new(),
            mod_meta_busy: None,
            mod_meta_error: None,
            mod_download_busy: None,
            mod_download_log: None,
            steamcmd_check_busy: false,
            steamcmd_status: None,
            steamcmd_guard: String::new(),
            mod_filter: String::new(),
            auto_downloaded: std::collections::HashSet::new(),
            toast: None,
            cjk_font,
            applied_scale: scale,
            last_saved: Instant::now(),
        };

        if app.cjk_font.is_none() {
            app.toast_error(
                "没有找到中文字体，汉字可能显示为方块。可用环境变量 DAYZ_LAUNCHER_FONT 指定字体文件。",
            );
        } else if let Some(warning) = warning {
            app.toast_error(warning);
        }
        app.detect(ctx);
        app.extra_args_text = app.store.config.flags.extra.clone();
        if app.store.config.news_enabled {
            app.reload_news(ctx);
        }
        // Warm the community directory in the background: once it lands the
        // mod list and details of every published server need no UDP at all.
        app.dzsa_busy = true;
        tasks::load_dzsa(ctx, app.worker.sender(), Duration::from_secs(90));
        app
    }

    // ------------------------------------------------------------- discovery

    pub fn detect(&mut self, ctx: &egui::Context) {
        let steam = steam::detect_with(self.store.config.steam_root.as_deref());
        if let Some(steam) = &steam {
            if self.store.config.steam_root.is_none() {
                self.store.config.steam_root = Some(steam.root.clone());
            }
        }
        let install = steam
            .as_ref()
            .and_then(|s| s.find_app(self.store.config.app_id))
            .or_else(|| steam.as_ref().and_then(|s| s.find_dayz()));
        if let Some(install) = &install {
            if self.store.config.dayz_root.is_none() {
                self.store.config.dayz_root = Some(install.root.clone());
            }
        }
        self.steam = steam;
        self.install = install;
        self.steam_root_text = self
            .store
            .config
            .steam_root
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        self.dayz_root_text = self
            .store
            .config
            .dayz_root
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        self.rescan_mods(ctx);
    }

    pub fn rescan_mods(&mut self, ctx: &egui::Context) {
        let Some(install) = self.install.clone() else {
            self.mods = ModLibrary::default();
            return;
        };
        self.mods_busy = true;
        tasks::scan_mods(
            ctx,
            self.worker.sender(),
            install,
            self.store.config.mods.clone(),
        );
    }

    pub fn reload_news(&mut self, ctx: &egui::Context) {
        self.news_busy = true;
        tasks::load_news(ctx, self.worker.sender());
    }

    // ------------------------------------------------------------------ toasts

    pub fn toast_ok(&mut self, text: impl Into<String>) {
        self.toast = Some(Toast {
            text: text.into(),
            error: false,
            until: Instant::now() + Duration::from_secs(6),
        });
    }

    pub fn toast_error(&mut self, text: impl Into<String>) {
        self.toast = Some(Toast {
            text: text.into(),
            error: true,
            until: Instant::now() + Duration::from_secs(12),
        });
    }

    // ------------------------------------------------------------------- saving

    pub fn save_config(&mut self) {
        self.store.config.filter = self.filter.clone();
        self.store.config.sort = self.sort;
        self.store.config.sort_desc = self.sort_desc;
        self.store.config.flags.extra = self.extra_args_text.clone();
        match self.store.save() {
            Ok(()) => {
                self.last_saved = Instant::now();
                self.toast_ok("设置已保存");
            }
            Err(err) => self.toast_error(format!("无法保存设置：{err}")),
        }
    }

    // --------------------------------------------------------------- messages

    fn poll(&mut self, ctx: &egui::Context) {
        for msg in self.worker.poll() {
            match msg {
                Msg::Directory(Ok(directory)) => {
                    self.servers = directory.infos();
                    let master_only = directory.source == ServerSource::Master;
                    if master_only && self.servers.is_empty() {
                        self.servers = directory
                            .addrs
                            .iter()
                            .map(|addr| ServerInfo {
                                addr: addr.clone(),
                                ..Default::default()
                            })
                            .collect();
                    }
                    self.browser_source = Some(directory.source);
                    if directory.dzsa.is_some() {
                        self.dzsa = directory.dzsa.clone();
                        self.dzsa_error = None;
                    }
                    self.selected = None;
                    self.details = None;
                    self.browser_total = self.servers.len();
                    self.browser_done = 0;
                    self.browser_pending = self.servers.len();
                    self.browser_busy = true;
                }
                Msg::Directory(Err(err)) => {
                    self.browser_busy = false;
                    self.browser_pending = 0;
                    self.toast_error(format!(
                        "服务器列表获取失败：{err}（仍可在下方按地址直连）"
                    ));
                }
                Msg::BatchItem(info) => {
                    self.browser_done += 1;
                    self.browser_pending = self.browser_pending.saturating_sub(1);
                    match self.servers.iter_mut().find(|row| row.addr == info.addr) {
                        Some(row) => dayz_core::directory::merge_into(row, *info),
                        None => self.servers.push(*info),
                    }
                }
                Msg::BatchDone => {
                    self.browser_busy = false;
                    self.browser_pending = 0;
                    if !self.servers.is_empty() {
                        self.toast_ok(format!(
                            "共收到 {} 个服务器（来源：{}）",
                            self.servers.len(),
                            self.browser_source
                                .map(crate::text::source)
                                .unwrap_or("Steam")
                        ));
                    }
                }
                Msg::Dzsa(result) => {
                    self.dzsa_busy = false;
                    match result {
                        Ok(directory) => {
                            // Fill the mod column of rows that already exist so
                            // the browser shows mod counts without any UDP.
                            for row in self.servers.iter_mut() {
                                if row.rules.is_none() {
                                    if let Some(server) = directory.resolve(&row.addr) {
                                        row.rules = Some(server.rules());
                                    }
                                }
                            }
                            let info = self
                                .selected
                                .as_ref()
                                .and_then(|addr| directory.info_for(addr));
                            self.dzsa_error = None;
                            self.dzsa = Some(*directory);
                            if let Some(info) = info {
                                if self.details.is_none() {
                                    self.details = Some(info);
                                    self.details_busy = false;
                                }
                            } else if self.selected.is_some() && self.details.is_none() {
                                self.fallback_a2s_details(ctx);
                            }
                        }
                        Err(err) => {
                            self.dzsa_error = Some(err);
                            if self.selected.is_some() && self.details.is_none() {
                                self.fallback_a2s_details(ctx);
                            }
                        }
                    }
                }
                Msg::Details(result) => {
                    self.details_busy = false;
                    match result {
                        Ok(info) => {
                            if let Some(existing) = self
                                .servers
                                .iter_mut()
                                .find(|s| s.addr == info.addr)
                            {
                                *existing = (*info).clone();
                            }
                            if self.selected.as_ref() == Some(&info.addr) {
                                self.details = Some(*info);
                            }
                        }
                        Err(err) => {
                            if self.details.is_none() {
                                self.toast_error(format!("服务器详情获取失败：{err}"));
                            }
                        }
                    }
                }
                Msg::Mods(library) => {
                    self.mods_busy = false;
                    self.store.config.mods.sync(&library.mods);
                    self.mods = *library;
                }
                Msg::KeyCheck(result) => {
                    self.key_check_busy = false;
                    match result {
                        Ok(text) => self.toast_ok(text),
                        Err(err) => self.toast_error(format!("密钥测试失败：{err}")),
                    }
                }
                Msg::News(result) => {
                    self.news_busy = false;
                    match result {
                        Ok(items) => self.news = items,
                        Err(err) => self.toast_error(format!("新闻加载失败：{err}")),
                    }
                }
                Msg::ModMeta { ids, items } => {
                    self.mod_meta_busy = None;
                    match items {
                        Ok(items) => {
                            let count = items.len();
                            for item in items {
                                self.mod_meta.insert(item);
                            }
                            // Items Steam did not answer for are marked known so
                            // the panel does not retry every frame.
                            for id in ids {
                                if !self.mod_meta.contains(id) {
                                    self.mod_meta.insert(WorkshopItem {
                                        id,
                                        title: format!("Workshop item {id}"),
                                        ..Default::default()
                                    });
                                }
                            }
                            self.mod_meta_error = None;
                            if count == 0 {
                                self.mod_meta_error =
                                    Some("Steam 没有返回任何模组信息".to_string());
                            }
                        }
                        Err(err) => {
                            self.mod_meta_error = Some(err.clone());
                            self.toast_error(format!("模组信息获取失败：{err}"));
                        }
                    }
                }
                Msg::ModDownload { ids, result } => {
                    self.mod_download_busy = None;
                    // A Steam Guard code is single-use; never keep it around
                    // after SteamCMD has returned.
                    if !self.store.config.steamcmd_login.trim().is_empty() {
                        self.steamcmd_guard.clear();
                    }
                    match result {
                        Ok(report) => {
                            let mut lines = Vec::new();
                            for item in &report.results {
                                if let dayz_core::steamcmd::DownloadOutcome::Failed(reason) =
                                    &item.outcome
                                {
                                    lines.push(format!("{} 失败：{reason}", item.id));
                                }
                            }
                            if !report.is_ok() {
                                if let Some(hint) =
                                    dayz_core::steamcmd::explain_failure(&report.log_tail)
                                {
                                    lines.push(hint);
                                }
                            }
                            self.mod_download_log = Some(if lines.is_empty() {
                                format!("下载完成：{}", report.summary_zh())
                            } else {
                                lines.join("\n")
                            });
                            if report.is_ok() {
                                self.toast_ok(format!(
                                    "SteamCMD 完成：{}，正在重新扫描模组",
                                    report.summary_zh()
                                ));
                                self.rescan_mods(ctx);
                            } else {
                                self.toast_error(format!(
                                    "SteamCMD 未全部成功：{}",
                                    report.summary_zh()
                                ));
                            }
                            let _ = ids;
                        }
                        Err(err) => {
                            self.mod_download_log = Some(format!("无法运行 SteamCMD：{err}"));
                            self.toast_error(format!("无法运行 SteamCMD：{err}"));
                        }
                    }
                }
                Msg::SteamCmdCheck(result) => {
                    self.steamcmd_check_busy = false;
                    match result {
                        Ok(text) => {
                            self.steamcmd_status = Some(text.clone());
                            self.toast_ok("已找到 SteamCMD");
                        }
                        Err(err) => {
                            self.steamcmd_status = Some(format!("未找到：{err}"));
                            self.toast_error(format!("未找到 SteamCMD：{err}"));
                        }
                    }
                }
            }
        }
        let _ = ctx;
    }

    // --------------------------------------------------------------- browser

    pub fn refresh_servers(&mut self, ctx: &egui::Context) {
        if self.browser_busy {
            return;
        }
        let source = self.store.config.server_source;
        let web_api = self.store.config.web_api_client();
        if source == ServerSource::WebApi && web_api.is_none() {
            self.toast_error(format!(
                "IGameServersService/GetServerList 需要一个 Steam Web API 密钥。请到「设置」\
                 填写（免费申请：{}），或把服务器数据源改为主服务器。",
                dayz_core::webapi::API_KEY_PAGE
            ));
            return;
        }
        self.browser_busy = true;
        self.browser_total = 0;
        self.browser_done = 0;
        self.browser_pending = 0;
        self.browser_source = None;

        let mut opts = QueryOptions::browser();
        opts.timeout =
            Duration::from_millis(self.store.config.query_timeout_ms.clamp(200, 5000));
        let request = tasks::BrowserRequest {
            app_id: self.store.config.app_id,
            web_api,
            source,
            opts,
            workers: self.store.config.query_workers.clamp(1, 64),
            filter: self.filter.clone(),
            sort: self.sort,
            sort_desc: self.sort_desc,
            max_query: MAX_UDP_REFRESH,
        };
        tasks::refresh_servers(ctx, self.worker.sender(), request);
    }

    /// Validate the configured Steam Web API key against the live endpoint.
    pub fn test_web_api_key(&mut self, ctx: &egui::Context) {
        if self.key_check_busy {
            return;
        }
        let Some(client) = self.store.config.web_api_client() else {
            self.toast_error(format!(
                "请先填写密钥（免费申请：{}），或设置环境变量 STEAM_WEB_API_KEY。",
                dayz_core::webapi::API_KEY_PAGE
            ));
            return;
        };
        self.key_check_busy = true;
        tasks::test_web_api(
            ctx,
            self.worker.sender(),
            client,
            self.store.config.app_id,
        );
    }

    pub fn select_server(&mut self, ctx: &egui::Context, addr: ServerAddr) {
        if self.selected.as_ref() == Some(&addr) {
            return;
        }
        self.selected = Some(addr.clone());
        self.details = None;
        self.mod_meta_error = None;
        self.mod_download_log = None;
        self.mod_filter.clear();
        self.details_busy = false;
        self.resolve_details(ctx, &addr);
    }

    pub fn refresh_details(&mut self, ctx: &egui::Context) {
        if let Some(addr) = self.selected.clone() {
            self.details = None;
            self.details_busy = false;
            if self.dzsa.is_none() {
                // Ask the community directory again; it may have been stale.
                self.dzsa_error = None;
            }
            self.resolve_details(ctx, &addr);
        }
    }

    /// Fill the details panel without asking the server a single UDP packet:
    /// the community directory already carries name, map, players and the mod
    /// list. `A2S` only runs for servers nobody published.
    fn resolve_details(&mut self, ctx: &egui::Context, addr: &ServerAddr) {
        if let Some(info) = self.dzsa.as_ref().and_then(|d| d.info_for(addr)) {
            self.details = Some(info);
            self.details_busy = false;
            return;
        }
        if self.dzsa.is_none() && !self.dzsa_busy && self.dzsa_error.is_none() {
            self.dzsa_busy = true;
            self.details_busy = true;
            tasks::load_dzsa(ctx, self.worker.sender(), Duration::from_secs(90));
            return;
        }
        self.fallback_a2s_details(ctx);
    }

    /// Last resort for addresses no public directory knows about.
    fn fallback_a2s_details(&mut self, ctx: &egui::Context) {
        let Some(addr) = self.selected.clone() else {
            return;
        };
        self.details_busy = true;
        let timeout =
            Duration::from_millis((self.store.config.query_timeout_ms + 800).clamp(500, 8000));
        tasks::load_details(ctx, self.worker.sender(), addr, timeout);
    }

    pub(crate) fn server_rules(&self, addr: &ServerAddr) -> Option<ServerRules> {
        if let Some(details) = &self.details {
            if &details.addr == addr {
                return details.rules.clone();
            }
        }
        if let Some(rules) = self
            .servers
            .iter()
            .find(|s| &s.addr == addr)
            .and_then(|s| s.rules.clone())
        {
            return Some(rules);
        }
        self.dzsa.as_ref().and_then(|d| d.rules_for(addr))
    }

    pub(crate) fn server_name(&self, addr: &ServerAddr) -> String {
        if let Some(details) = &self.details {
            if &details.addr == addr {
                return details.name.clone();
            }
        }
        self.servers
            .iter()
            .find(|s| &s.addr == addr)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| addr.to_string())
    }

    // ------------------------------------------------------------ server mods

    /// Required mods of `addr`, enriched with whatever the Workshop cache holds.
    pub(crate) fn server_mods(&self, addr: &ServerAddr) -> ServerModList {
        let rules = self.server_rules(addr);
        modlist::build(rules.as_ref(), &self.mods, Some(&self.mod_meta))
    }

    /// Fetch Workshop metadata for the server's mods (no API key required).
    ///
    /// Only ids the cache does not know yet are requested, so opening the same
    /// server twice costs a single round trip.
    pub fn fetch_mod_meta(&mut self, ctx: &egui::Context) {
        if !self.store.config.mod_metadata_enabled {
            return;
        }
        if self.mod_meta_busy.is_some() {
            return;
        }
        // Do not hammer Steam: one attempt per server selection.
        if self.mod_meta_error.is_some() {
            return;
        }
        let Some(addr) = self
            .join_dialog
            .as_ref()
            .map(|d| d.addr.clone())
            .or_else(|| self.selected.clone())
        else {
            return;
        };
        let rules = self.server_rules(&addr);
        let ids = modlist::ids_to_fetch(rules.as_ref());
        let missing = self.mod_meta.missing(&ids);
        if missing.is_empty() {
            return;
        }
        self.mod_meta_busy = Some((addr, missing.clone()));
        self.mod_meta_error = None;
        tasks::load_mod_meta(ctx, self.worker.sender(), missing);
    }

    /// Download Workshop items with SteamCMD (the official, permitted channel).
    pub fn download_server_mods(&mut self, ctx: &egui::Context, ids: Vec<u64>) {
        if self.mod_download_busy.is_some() {
            return;
        }
        let Some(install) = self.install.clone() else {
            self.toast_error("没有找到 DayZ，无法确定创意工坊目录。请在「设置」里指定游戏目录。");
            return;
        };
        let guard = self.steamcmd_guard.trim().to_string();
        let cmd = match self
            .store
            .config
            .steamcmd(Some(install.workshop_dir()))
        {
            Ok(cmd) => cmd.with_guard_code(guard),
            Err(err) => {
                self.toast_error(format!(
                    "无法使用 SteamCMD：{err}。可在「设置 → 模组下载」里指定 steamcmd 路径。"
                ));
                return;
            }
        };
        if ids.is_empty() {
            self.toast_ok("所有模组都已安装");
            return;
        }
        self.mod_download_busy = Some(ids.clone());
        self.mod_download_log = None;
        self.toast_ok(format!(
            "正在用 SteamCMD 下载 {} 个模组，请保持启动器打开（首次运行需自更新，可能较慢）",
            ids.len()
        ));
        tasks::download_mods(ctx, self.worker.sender(), cmd, ids);
    }

    pub fn check_steamcmd(&mut self, ctx: &egui::Context) {
        if self.steamcmd_check_busy {
            return;
        }
        self.steamcmd_check_busy = true;
        let configured = self.store.config.steamcmd_configured_path();
        let workshop = self.install.as_ref().map(|i| i.workshop_dir());
        tasks::check_steamcmd(ctx, self.worker.sender(), configured, workshop);
    }

    /// Auto-download the selected server's missing mods, at most once per
    /// server per session and only when the user enabled the option.
    pub fn maybe_auto_download(&mut self, ctx: &egui::Context) {
        if !self.store.config.auto_fetch_mods
            || self.mod_download_busy.is_some()
            || self.mod_meta_busy.is_some()
            || self.mod_meta_error.is_some()
        {
            return;
        }
        let Some(addr) = self.selected.clone() else {
            return;
        };
        if self.auto_downloaded.contains(&addr) {
            return;
        }
        let list = self.server_mods(&addr);
        if list.unknown || list.is_empty() {
            return;
        }
        let ids = list.to_download();
        if ids.is_empty() {
            return;
        }
        self.auto_downloaded.insert(addr);
        self.download_server_mods(ctx, ids);
    }

    // ------------------------------------------------------------------ launch

    /// Build and spawn the DayZ command line.
    ///
    /// `target` is `None` for a plain game start (enabled mods only) and
    /// `Some` when joining a specific server (the server's mod list wins).
    pub fn launch(&mut self, ctx: &egui::Context, target: Option<ServerAddr>, password: String) {
        let Some(install) = self.install.clone() else {
            self.toast_error("没有找到 DayZ。请在「设置」里指定游戏安装目录。");
            return;
        };

        let mut mod_paths: Vec<PathBuf> = Vec::new();
        if let Some(addr) = &target {
            let rules = self.server_rules(addr);
            let plan = plan_for_server(rules.as_ref(), &self.mods);
            if !plan.is_ready() {
                let mut message = String::from("缺少模组：请先在 Steam 工坊订阅，然后重新扫描。\n");
                message.push_str(&crate::text::plan_summary(&plan));
                for (id, name) in plan.missing.iter().take(5) {
                    message.push_str(&format!("\n· {name}（{id}）"));
                }
                for id in plan.disabled.iter().take(5) {
                    message.push_str(&format!("\n· 已禁用：{id}"));
                }
                self.toast_error(message);
                return;
            }
            for (id, _) in &plan.required {
                if let Some(module) = self.mods.find(*id) {
                    mod_paths.push(module.path.clone());
                }
            }
        } else {
            mod_paths = self.mods.mod_paths();
        }

        // Joining a server must start the game itself. `steam.exe -applaunch
        // 221100` hands over to DayZ's official launcher, which ignores the
        // connection arguments and shows its own window instead of entering
        // the server; a direct `DayZ_BE.exe` / `DayZ_x64.exe` start keeps
        // `-connect` / `-port` / `-mod` on the game command line.
        let joining = target.is_some();
        let method = if joining {
            LaunchMethod::Direct
        } else {
            self.store.config.launch_method
        };
        let mut flags = self.store.config.flags.clone();
        if joining && install.battleye_launcher().is_some() {
            // Most servers enforce BattlEye; the BE shim is what the official
            // launcher would start anyway, just without its window.
            flags.use_battleye = true;
        }
        let request = LaunchRequest {
            install,
            steam_exe: self.steam.as_ref().map(|s| s.steam_executable()),
            method,
            flags,
            player_name: self.store.config.player_name.clone(),
            server: target.as_ref().map(|addr| ServerTarget {
                addr: addr.clone(),
                password: if password.trim().is_empty() {
                    None
                } else {
                    Some(password.trim().to_string())
                },
            }),
            mod_paths,
        };

        let plan = match LaunchPlan::build(&request) {
            Ok(plan) => plan,
            Err(err) => {
                self.toast_error(format!("无法生成启动命令行：{err}"));
                return;
            }
        };

        match plan.spawn() {
            Ok(pid) => {
                if let Some(addr) = &target {
                    let name = self.server_name(addr);
                    self.store.config.record_join(addr, &name);
                }
                self.store.config.last_server = target.clone();
                let _ = self.store.save();
                if joining {
                    self.toast_ok(format!("DayZ 已直接启动并连接服务器（进程号 {pid}）"));
                } else {
                    self.toast_ok(format!("DayZ 已启动（进程号 {pid}）"));
                }
                if self.store.config.close_on_launch {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Err(err) => self.toast_error(format!("启动 DayZ 失败：{err}")),
        }
    }

    /// Open the «加入服务器» dialog: the server's required mods and their
    /// local install state are checked before DayZ is started.
    pub fn request_join(&mut self, ctx: &egui::Context, addr: ServerAddr, password: String) {
        if self.install.is_none() {
            self.toast_error("没有找到 DayZ。请在「设置」里指定游戏安装目录。");
            return;
        }
        self.join_dialog = Some(crate::joindialog::JoinDialog::new(addr.clone(), password));
        self.mod_download_log = None;
        if self.server_rules(&addr).is_none() {
            if self.selected.as_ref() == Some(&addr) {
                // Already selected but the rules are still unknown: ask again.
                self.details = None;
                self.details_busy = false;
                self.mod_meta_error = None;
                self.resolve_details(ctx, &addr);
            } else {
                self.select_server(ctx, addr);
            }
        }
    }

    /// Connect to the address typed in the Play tab.
    pub fn connect_typed(&mut self, ctx: &egui::Context) {
        let raw = self.connect_addr.trim().to_string();
        if raw.is_empty() {
            self.toast_error("请填写服务器地址，例如 203.0.113.10:2302");
            return;
        }
        match raw.parse::<ServerAddr>() {
            Ok(addr) => {
                let password = self.connect_password.clone();
                self.request_join(ctx, addr, password);
            }
            Err(err) => self.toast_error(format!("地址格式不正确：{err}")),
        }
    }
}

impl DayzApp {
    /// Draw one frame. The eframe shell in `dayz-launcher` calls this.
    pub fn update_ui(&mut self, ctx: &egui::Context) {
        let scale = self.store.config.ui_scale.clamp(0.75, 2.0);
        if (scale - self.applied_scale).abs() > 0.001 {
            ctx.set_pixels_per_point(scale);
            self.applied_scale = scale;
        }

        self.poll(ctx);

        // Required mods of the selected server: fill the Workshop cache once
        // (and only once) so the details panel can show names, sizes and dates.
        if (self.selected.is_some() || self.join_dialog.is_some()) && !self.details_busy {
            self.fetch_mod_meta(ctx);
            if self.join_dialog.is_none() {
                self.maybe_auto_download(ctx);
            }
        }

        if let Some(toast) = &self.toast {
            if Instant::now() > toast.until {
                self.toast = None;
            }
        }

        self.top_bar(ctx);
        self.status_bar(ctx);

        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Play => panels::play(self, ctx, ui),
            Tab::Servers => servers::servers_tab(self, ctx, ui),
            Tab::Mods => panels::mods(self, ctx, ui),
            Tab::Parameters => panels::parameters(self, ctx, ui),
            Tab::News => panels::news(self, ctx, ui),
            Tab::Settings => panels::settings(self, ctx, ui),
        });

        crate::joindialog::show(self, ctx);
    }
}

impl DayzApp {
    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .exact_height(46.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        egui::RichText::new("DAYZ")
                            .strong()
                            .size(20.0)
                            .color(egui::Color32::from_rgb(214, 64, 52)),
                    );
                    ui.label(egui::RichText::new("启动器").size(13.0).weak());
                    ui.add_space(18.0);
                    ui.separator();
                    ui.add_space(6.0);

                    for (tab, label) in Tab::ALL {
                        let text = egui::RichText::new(label).size(14.0);
                        if ui.selectable_label(self.tab == tab, text).clicked() {
                            self.tab = tab;
                        }
                        ui.add_space(2.0);
                    }

                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if ui.button("保存设置").clicked() {
                                self.save_config();
                            }
                            if self.store.dirty {
                                ui.label(
                                    egui::RichText::new("未保存")
                                        .small()
                                        .color(egui::Color32::from_rgb(220, 180, 90)),
                                );
                            }
                            ui.separator();
                            let name = if self.store.config.player_name.trim().is_empty() {
                                "幸存者".to_string()
                            } else {
                                self.store.config.player_name.clone()
                            };
                            ui.label(egui::RichText::new(format!("昵称：{name}")).small());
                        },
                    );
                });
            });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                match &self.install {
                    Some(install) => {
                        ui.label(
                            egui::RichText::new(format!(
                                "DayZ 版本：{}",
                                if install.build_id.is_empty() {
                                    "已安装"
                                } else {
                                    &install.build_id
                                }
                            ))
                            .small(),
                        );
                    }
                    None => {
                        ui.label(
                            egui::RichText::new("未检测到 DayZ")
                                .small()
                                .color(egui::Color32::from_rgb(230, 160, 90)),
                        );
                    }
                }
                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "模组 {} 个 · 共 {}",
                        self.mods.mods.len(),
                        util::format_bytes(self.mods.total_size())
                    ))
                    .small(),
                );
                if self.store.dirty {
                    ui.separator();
                    ui.label(egui::RichText::new("有未保存的更改").small().weak());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(toast) = &self.toast {
                        let color = if toast.error {
                            egui::Color32::from_rgb(240, 120, 110)
                        } else {
                            egui::Color32::from_rgb(130, 200, 140)
                        };
                        ui.label(egui::RichText::new(&toast.text).small().color(color));
                    } else {
                        ui.label(
                            egui::RichText::new(env!("CARGO_PKG_VERSION"))
                                .small()
                                .weak(),
                        );
                        ui.label(egui::RichText::new("DayZ 启动器").small().weak());
                    }
                });
            });
        });
    }
}
