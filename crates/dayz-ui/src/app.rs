//! Application state and the logic behind every button.
//!
//! Nothing in this module draws anything: `view.rs` (and the `panels` /
//! `servers` modules) own the GPUI Kit rendering. Keeping the state and the
//! behaviour here means the widgets stay declarative and the network work can
//! be driven from the poll loop.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use dayz_core::dzsa::DzsaDirectory;
use dayz_core::launch::{LaunchMethod, LaunchPlan, LaunchRequest, ServerTarget};
use dayz_core::modlist::{self, ServerModList};
use dayz_core::mods::{plan_for_server, ModLibrary};
use dayz_core::news::NewsItem;
use dayz_core::query::QueryOptions;
use dayz_core::rules::ServerRules;
use dayz_core::server::{ServerAddr, ServerFilter, ServerInfo, SortKey};
use dayz_core::steam::{self, GameInstall, SteamInstall};
use dayz_core::steamugc::{self, SteamUgc};
use dayz_core::webapi::ServerSource;
use dayz_core::workshop::{WorkshopCache, WorkshopItem};
use dayz_core::ConfigStore;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::theme::ThemeMode;
use gpui_kit::component::Theme;
use gpui_kit::*;

use crate::tasks::{self, Msg, Worker};

/// How many directory rows the background sweep asks over UDP. The Web API
/// already delivered names and player counts, so this is a comfort limit, not
/// a data requirement.
pub const MAX_UDP_REFRESH: usize = 400;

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

/// State of the «加入服务器» dialog while it is open.
pub struct JoinDialog {
    pub addr: ServerAddr,
    pub password: String,
}

impl JoinDialog {
    pub fn new(addr: ServerAddr, password: String) -> Self {
        Self { addr, password }
    }
}

/// One Workshop download session driven by the local Steam client.
pub struct ModDownload {
    pub ids: Vec<u64>,
    pub started: Instant,
    /// Ids Steam reported as failed (or refused), with a Chinese reason.
    pub failures: HashMap<u64, String>,
    /// Ids we already asked Steam to download a second time.
    pub retried: HashSet<u64>,
}

/// The text fields of the whole window. Every field is an `InputState` entity
/// owned by the app view, so their subscriptions can write back into the
/// config the moment the user types.
pub struct Inputs {
    pub search: Entity<InputState>,
    pub connect_addr: Entity<InputState>,
    pub connect_password: Entity<InputState>,
    pub steam_root: Entity<InputState>,
    pub dayz_root: Entity<InputState>,
    pub extra_args: Entity<InputState>,
    pub player_name: Entity<InputState>,
    pub web_api_key: Entity<InputState>,
    pub profile_dir: Entity<InputState>,
    pub battleye_path: Entity<InputState>,
    pub mod_filter: Entity<InputState>,
    pub join_password: Entity<InputState>,
}

pub struct DayzApp {
    pub store: ConfigStore,
    pub steam: Option<SteamInstall>,
    pub install: Option<GameInstall>,
    pub mods: ModLibrary,
    pub tab: Tab,
    pub worker: Worker,
    pub inputs: Inputs,

    /// Browser results, in arrival order. Filtering/sorting happens on demand.
    pub servers: Vec<ServerInfo>,
    pub filter: ServerFilter,
    pub sort: SortKey,
    pub sort_desc: bool,
    /// Indexes into `servers` after filtering and sorting.
    pub view: std::rc::Rc<Vec<usize>>,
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

    pub connect_addr: String,
    pub connect_password: String,
    /// The «加入服务器» confirmation dialog (server mods + local state).
    pub join_dialog: Option<JoinDialog>,

    pub news: Vec<NewsItem>,
    pub news_busy: bool,

    pub key_check_busy: bool,
    pub mods_busy: bool,
    /// Workshop metadata cache, shared across servers (no API key needed).
    pub mod_meta: WorkshopCache,
    /// `(addr, mod ids)` currently being fetched from Steam.
    pub mod_meta_busy: Option<(ServerAddr, Vec<u64>)>,
    pub mod_meta_error: Option<String>,
    /// Workshop download in flight (driven by the local Steam client).
    pub mod_download_busy: Option<ModDownload>,
    /// Result of the last download run, shown in the details panel.
    pub mod_download_log: Option<String>,
    /// `(ready, total)` of the current download session, shown in the UI.
    pub mod_download_progress: Option<(usize, usize)>,
    /// Link to the local Steam client (Steamworks SDK), created on demand.
    pub steam_ugc: Option<SteamUgc>,
    /// Human readable Steam connection state, shown in the settings page.
    pub steam_ugc_status: Option<String>,
    /// Filter text for the server required-mod list.
    pub mod_filter: String,
    /// Servers whose missing mods were already auto-downloaded once, so the
    /// automatic path cannot loop on a server whose mods never resolve.
    pub auto_downloaded: HashSet<ServerAddr>,
    pub toast: Option<Toast>,
    /// Set once the game was started with «启动游戏后关闭启动器».
    pub quit_after_launch: bool,
    last_saved: Instant,
    _subs: Vec<Subscription>,
}

impl DayzApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, store: ConfigStore) -> Self {
        // The launcher keeps its dark look; the component theme ships both
        // palettes and switching is a single call.
        Theme::change(ThemeMode::Dark, Some(window), cx);
        Theme::global_mut(cx).font_size = px(14.0);

        let warning = store.warning.clone();
        let filter = store.config.filter.clone();
        let sort = store.config.sort;
        let sort_desc = store.config.sort_desc;

        let new_input = |window: &mut Window,
                         cx: &mut Context<Self>,
                         placeholder: &'static str,
                         value: String|
         -> Entity<InputState> {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .default_value(value)
            })
        };

        let new_secret = |window: &mut Window,
                         cx: &mut Context<Self>,
                         placeholder: &'static str,
                         value: String|
         -> Entity<InputState> {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .default_value(value)
                    .masked(true)
            })
        };

        let inputs = Inputs {
            search: new_input(
                window,
                cx,
                "服务器名 / 地图 / 关键词",
                filter.search.clone(),
            ),
            connect_addr: new_input(window, cx, "203.0.113.10:2302", String::new()),
            connect_password: new_secret(window, cx, "密码（可留空）", String::new()),
            steam_root: new_input(
                window,
                cx,
                r"C:\Program Files (x86)\Steam",
                store
                    .config
                    .steam_root
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
            ),
            dayz_root: new_input(
                window,
                cx,
                r"C:\Program Files (x86)\Steam\steamapps\common\DayZ",
                store
                    .config
                    .dayz_root
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
            ),
            extra_args: new_input(
                window,
                cx,
                "-dologs -scriptDebug=true",
                store.config.flags.extra.clone(),
            ),
            player_name: new_input(
                window,
                cx,
                "幸存者",
                store.config.player_name.clone(),
            ),
            web_api_key: new_secret(
                window,
                cx,
                "32 位十六进制字符串",
                store.config.web_api_key.clone(),
            ),
            profile_dir: new_input(
                window,
                cx,
                "默认：DayZ profiles",
                store.config.flags.profile_dir.clone(),
            ),
            battleye_path: new_input(
                window,
                cx,
                "自动",
                store.config.flags.battleye_path.clone(),
            ),
            mod_filter: new_input(window, cx, "筛选模组名称", String::new()),
            join_password: new_secret(window, cx, "服务器密码", String::new()),
        };

        let mut app = Self {
            store,
            steam: None,
            install: None,
            mods: ModLibrary::default(),
            tab: Tab::Play,
            worker: Worker::new(),
            inputs,
            servers: Vec::new(),
            filter,
            sort,
            sort_desc,
            view: std::rc::Rc::new(Vec::new()),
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
            connect_addr: String::new(),
            connect_password: String::new(),
            join_dialog: None,
            news: Vec::new(),
            news_busy: false,
            key_check_busy: false,
            mods_busy: false,
            mod_meta: WorkshopCache::new(),
            mod_meta_busy: None,
            mod_meta_error: None,
            mod_download_busy: None,
            mod_download_log: None,
            mod_download_progress: None,
            steam_ugc: None,
            steam_ugc_status: None,
            mod_filter: String::new(),
            auto_downloaded: HashSet::new(),
            toast: None,
            quit_after_launch: false,
            last_saved: Instant::now(),
            _subs: Vec::new(),
        };

        app.subscribe_inputs(cx);
        if let Some(warning) = warning {
            app.toast_error(warning);
        }
        app.detect();
        if app.store.config.news_enabled {
            app.reload_news();
        }
        // Warm the community directory in the background: once it lands the
        // mod list and details of every published server need no UDP at all.
        app.dzsa_busy = true;
        tasks::load_dzsa(app.worker.sender(), Duration::from_secs(90));
        app.start_ticker(cx);
        app
    }

    /// Write every text field back into the state when the user types.
    fn subscribe_inputs(&mut self, cx: &mut Context<Self>) {
        type Binder = fn(&mut DayzApp, String);
        let binders: Vec<(Entity<InputState>, Binder)> = vec![
            (self.inputs.search.clone(), |this, text| {
                this.filter.search = text;
                this.rebuild_view();
            }),
            (self.inputs.connect_addr.clone(), |this, text| {
                this.connect_addr = text;
            }),
            (self.inputs.connect_password.clone(), |this, text| {
                this.connect_password = text;
            }),
            (self.inputs.extra_args.clone(), |this, text| {
                this.store.config.flags.extra = text;
                this.store.mark_dirty();
            }),
            (self.inputs.steam_root.clone(), |this, text| {
                this.store.config.steam_root = if text.trim().is_empty() {
                    None
                } else {
                    Some(PathBuf::from(text.trim()))
                };
                this.store.mark_dirty();
            }),
            (self.inputs.dayz_root.clone(), |this, text| {
                this.store.config.dayz_root = if text.trim().is_empty() {
                    None
                } else {
                    Some(PathBuf::from(text.trim()))
                };
                this.store.mark_dirty();
            }),
            (self.inputs.player_name.clone(), |this, text| {
                this.store.config.player_name = text;
                this.store.mark_dirty();
            }),
            (self.inputs.web_api_key.clone(), |this, text| {
                this.store.config.web_api_key = text;
                this.store.mark_dirty();
            }),
            (self.inputs.profile_dir.clone(), |this, text| {
                this.store.config.flags.profile_dir = text;
                this.store.mark_dirty();
            }),
            (self.inputs.battleye_path.clone(), |this, text| {
                this.store.config.flags.battleye_path = text;
                this.store.mark_dirty();
            }),
            (self.inputs.mod_filter.clone(), |this, text| {
                this.mod_filter = text;
            }),
            (self.inputs.join_password.clone(), |this, text| {
                if let Some(dialog) = this.join_dialog.as_mut() {
                    dialog.password = text;
                }
            }),
        ];

        let mut subs = Vec::new();
        for (input, apply) in binders {
            subs.push(cx.subscribe(
                &input,
                move |this: &mut DayzApp, state, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let text = state.read(cx).value().to_string();
                        apply(this, text);
                        cx.notify();
                    }
                },
            ));
        }
        self._subs = subs;
    }

    /// Drain background results every 120 ms. Threads never touch the UI.
    fn start_ticker(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let alive = this.update(cx, |this, cx| this.tick(cx));
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// One periodic pass: collect worker messages, top up Workshop metadata,
    /// expire the toast and refresh the filtered view.
    pub fn tick(&mut self, cx: &mut Context<Self>) {
        let changed = self.poll();
        self.poll_mod_download();
        if (self.selected.is_some() || self.join_dialog.is_some()) && !self.details_busy {
            self.fetch_mod_meta();
            if self.join_dialog.is_none() {
                self.maybe_auto_download();
            }
        }
        if let Some(toast) = &self.toast {
            if Instant::now() > toast.until {
                self.toast = None;
            }
        }
        self.rebuild_view();
        if self.quit_after_launch {
            cx.quit();
            return;
        }
        let busy = self.browser_busy
            || self.details_busy
            || self.mods_busy
            || self.news_busy
            || self.key_check_busy
            || self.dzsa_busy
            || self.mod_download_busy.is_some()
            || self.mod_meta_busy.is_some();
        if changed || busy || self.toast.is_some() || self.join_dialog.is_some() {
            cx.notify();
        }
    }

    // ------------------------------------------------------------- discovery

    pub fn detect(&mut self) {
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
        self.rescan_mods();
    }

    pub fn rescan_mods(&mut self) {
        let Some(install) = self.install.clone() else {
            self.mods = ModLibrary::default();
            return;
        };
        self.mods_busy = true;
        tasks::scan_mods(
            self.worker.sender(),
            install,
            self.store.config.mods.clone(),
        );
    }

    pub fn reload_news(&mut self) {
        self.news_busy = true;
        tasks::load_news(self.worker.sender());
    }

    // ----------------------------------------------------------------- toasts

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

    // ------------------------------------------------------------------ saving

    pub fn save_config(&mut self) {
        self.store.config.filter = self.filter.clone();
        self.store.config.sort = self.sort;
        self.store.config.sort_desc = self.sort_desc;
        match self.store.save() {
            Ok(()) => {
                self.last_saved = Instant::now();
                self.toast_ok("设置已保存");
            }
            Err(err) => self.toast_error(format!("无法保存设置：{err}")),
        }
    }

    /// Seconds since the last successful save, for the status bar.
    pub fn since_last_save(&self) -> Duration {
        Instant::now().saturating_duration_since(self.last_saved)
    }

    // ---------------------------------------------------------------- messages

    fn poll(&mut self) -> bool {
        let mut any = false;
        for msg in self.worker.poll() {
            any = true;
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
                    self.rebuild_view();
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
                    self.rebuild_view();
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
                                self.fallback_a2s_details();
                            }
                        }
                        Err(err) => {
                            self.dzsa_error = Some(err);
                            if self.selected.is_some() && self.details.is_none() {
                                self.fallback_a2s_details();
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
            }
        }
        any
    }

    // ---------------------------------------------------------------- browser

    /// Recompute the filtered, sorted server indexes.
    pub fn rebuild_view(&mut self) {
        let mut view: Vec<usize> = (0..self.servers.len())
            .filter(|&index| self.filter.matches(&self.servers[index]))
            .collect();
        let key = self.sort;
        let desc = self.sort_desc;
        view.sort_by(|&a, &b| {
            let (left, right) = (&self.servers[a], &self.servers[b]);
            let ordering = match key {
                SortKey::Players => left.players.cmp(&right.players),
                SortKey::Ping => right.ping_ms.cmp(&left.ping_ms),
                SortKey::Name => left
                    .name
                    .to_lowercase()
                    .cmp(&right.name.to_lowercase()),
                SortKey::Map => left.map.to_lowercase().cmp(&right.map.to_lowercase()),
                SortKey::Mods => left.mod_count().cmp(&right.mod_count()),
            };
            if desc {
                ordering.reverse()
            } else {
                ordering
            }
        });
        self.view = std::rc::Rc::new(view);
    }

    pub fn refresh_servers(&mut self) {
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
        tasks::refresh_servers(self.worker.sender(), request);
    }

    /// Validate the configured Steam Web API key against the live endpoint.
    pub fn test_web_api_key(&mut self) {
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
            self.worker.sender(),
            client,
            self.store.config.app_id,
        );
    }

    pub fn select_server(&mut self, addr: ServerAddr) {
        if self.selected.as_ref() == Some(&addr) {
            return;
        }
        self.selected = Some(addr.clone());
        self.details = None;
        self.mod_meta_error = None;
        self.mod_download_log = None;
        self.mod_filter.clear();
        self.details_busy = false;
        self.resolve_details(&addr);
    }

    pub fn refresh_details(&mut self) {
        if let Some(addr) = self.selected.clone() {
            self.details = None;
            self.details_busy = false;
            if self.dzsa.is_none() {
                self.dzsa_error = None;
            }
            self.resolve_details(&addr);
        }
    }

    /// Fill the details panel without asking the server a single UDP packet:
    /// the community directory already carries name, map, players and the mod
    /// list. `A2S` only runs for servers nobody published.
    fn resolve_details(&mut self, addr: &ServerAddr) {
        if let Some(info) = self.dzsa.as_ref().and_then(|d| d.info_for(addr)) {
            self.details = Some(info);
            self.details_busy = false;
            return;
        }
        if self.dzsa.is_none() && !self.dzsa_busy && self.dzsa_error.is_none() {
            self.dzsa_busy = true;
            self.details_busy = true;
            tasks::load_dzsa(self.worker.sender(), Duration::from_secs(90));
            return;
        }
        self.fallback_a2s_details();
    }

    /// Last resort for addresses no public directory knows about.
    fn fallback_a2s_details(&mut self) {
        let Some(addr) = self.selected.clone() else {
            return;
        };
        self.details_busy = true;
        let timeout =
            Duration::from_millis((self.store.config.query_timeout_ms + 800).clamp(500, 8000));
        tasks::load_details(self.worker.sender(), addr, timeout);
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

    // ------------------------------------------------------------- server mods

    /// Required mods of `addr`, enriched with whatever the Workshop cache holds.
    pub(crate) fn server_mods(&self, addr: &ServerAddr) -> ServerModList {
        let rules = self.server_rules(addr);
        modlist::build(rules.as_ref(), &self.mods, Some(&self.mod_meta))
    }

    /// Fetch Workshop metadata for the server's mods (no API key required).
    pub fn fetch_mod_meta(&mut self) {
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
        tasks::load_mod_meta(self.worker.sender(), missing);
    }

    /// Subscribe and download Workshop items through the local Steam client
    /// (Steamworks SDK). Missing items are subscribed first; missing or
    /// outdated ones get a `DownloadItem` call.
    pub fn download_server_mods(&mut self, ids: Vec<u64>) {
        if self.mod_download_busy.is_some() {
            return;
        }
        let mut ids: Vec<u64> = ids.into_iter().filter(|id| *id > 0).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            self.toast_ok("所有模组都已安装");
            return;
        }
        if !self.ensure_steam() {
            return;
        }
        let Some(ugc) = self.steam_ugc.as_mut() else {
            return;
        };
        ugc.pump();
        let report = ugc.ensure(&ids);
        let ready_now = report.ready.len();
        let mut failures: HashMap<u64, String> = HashMap::new();
        for id in &report.refused {
            failures.insert(
                *id,
                "Steam 拒绝下载：物品不存在、未公开或账号未拥有该物品".to_string(),
            );
        }
        self.mod_download_log = None;
        if failures.is_empty() && ready_now == ids.len() {
            self.mod_download_progress = None;
            self.toast_ok("所有模组都已安装");
            return;
        }
        self.mod_download_progress = Some((ready_now, ids.len()));
        self.toast_ok(format!(
            "已通过本机 Steam 订阅并下载 {} 个模组，请保持 Steam 客户端运行",
            ids.len() - ready_now
        ));
        self.mod_download_busy = Some(ModDownload {
            ids,
            started: Instant::now(),
            failures,
            retried: HashSet::new(),
        });
    }

    /// Create the Steamworks link to the local Steam client on first use.
    /// Returns false (after a toast) when Steam is not running or not logged in.
    pub fn ensure_steam(&mut self) -> bool {
        if self.steam_ugc.is_some() {
            return true;
        }
        match SteamUgc::init(self.store.config.app_id) {
            Ok(mut ugc) => {
                ugc.pump();
                self.steam_ugc_status = Some(steam_status_line(&mut ugc));
                self.steam_ugc = Some(ugc);
                true
            }
            Err(err) => {
                self.steam_ugc_status = Some(format!("未连接：{err}"));
                self.toast_error(format!("无法连接本机 Steam：{err}"));
                false
            }
        }
    }

    /// Settings button: link to (or re-check) the local Steam client.
    pub fn check_steam_link(&mut self) {
        if let Some(ugc) = self.steam_ugc.as_mut() {
            ugc.pump();
            self.steam_ugc_status = Some(steam_status_line(ugc));
            self.toast_ok("已连接到本机 Steam 客户端");
            return;
        }
        if self.ensure_steam() {
            self.toast_ok("已连接到本机 Steam 客户端");
        }
    }

    /// Drive the running download session: pump Steam callbacks, retry a
    /// failed item once, update the progress line and finish when done.
    pub fn poll_mod_download(&mut self) {
        let Some(mut download) = self.mod_download_busy.take() else {
            return;
        };
        let Some(mut ugc) = self.steam_ugc.take() else {
            self.mod_download_progress = None;
            self.mod_download_log = Some("Steam 连接已断开，无法继续下载模组".to_string());
            self.toast_error("Steam 连接已断开，无法继续下载模组");
            return;
        };
        ugc.pump();
        for event in ugc.take_events() {
            if let dayz_core::UgcEvent::Download { id, ok: false } = event {
                download
                    .failures
                    .insert(id, "Steam 报告该物品下载失败".to_string());
            }
        }
        // Retry each failed item once: Steam sometimes refuses the first
        // DownloadItem right after a fresh SubscribeItem.
        let retry: Vec<u64> = download
            .ids
            .iter()
            .copied()
            .filter(|id| {
                download.failures.contains_key(id)
                    && !download.retried.contains(id)
                    && !ugc.is_installed(*id)
            })
            .collect();
        if !retry.is_empty() {
            for id in &retry {
                download.retried.insert(*id);
            }
            let refused = ugc.request_download(&retry);
            for id in retry {
                if refused.contains(&id) {
                    download.failures.insert(
                        id,
                        "Steam 拒绝重新下载：物品不存在、未公开或账号未拥有该物品".to_string(),
                    );
                } else {
                    download.failures.remove(&id);
                }
            }
        }

        let ready = download
            .ids
            .iter()
            .filter(|id| ugc.is_installed(**id))
            .count();
        self.mod_download_progress = Some((ready, download.ids.len()));
        let pending: Vec<u64> = download
            .ids
            .iter()
            .copied()
            .filter(|id| !ugc.is_installed(*id))
            .collect();
        let gave_up = pending
            .iter()
            .filter(|id| download.retried.contains(id) && download.failures.contains_key(id))
            .count();
        let timed_out = steamugc::timed_out(download.started, Instant::now());
        let done = gave_up == pending.len();
        self.steam_ugc = Some(ugc);
        if done || timed_out {
            if timed_out && !pending.is_empty() {
                for id in &pending {
                    download.failures.entry(*id).or_insert_with(|| {
                        "等待超过 45 分钟仍未下载完成（请检查 Steam 的下载队列）".to_string()
                    });
                }
            }
            self.finish_mod_download(&download, ready);
        } else {
            self.mod_download_busy = Some(download);
        }
    }

    fn finish_mod_download(&mut self, download: &ModDownload, ready: usize) {
        let total = download.ids.len();
        let failed = total.saturating_sub(ready);
        self.mod_download_busy = None;
        self.mod_download_progress = None;
        if failed == 0 {
            self.mod_download_log = Some(format!("Steam 已完成下载：{ready}/{total} 个模组就绪"));
            self.toast_ok(format!("{total} 个模组已就绪，正在重新扫描模组"));
            self.rescan_mods();
            return;
        }
        let mut lines = vec![format!(
            "Steam 下载结果：{ready}/{total} 个就绪，{failed} 个未完成"
        )];
        for id in &download.ids {
            if let Some(reason) = download.failures.get(id) {
                lines.push(format!("{id} 失败：{reason}"));
                if lines.len() >= 8 {
                    break;
                }
            }
        }
        lines.push(
            "可以点模组行的「工坊」在 Steam 中手动订阅，或在 Steam 客户端里完成下载后重新扫描。"
                .to_string(),
        );
        self.mod_download_log = Some(lines.join("\n"));
        self.toast_error(format!("仍有 {failed} 个模组未就绪，详情见下载日志"));
        self.rescan_mods();
    }

    /// Auto-download the selected server's missing mods, at most once per
    /// server per session and only when the user enabled the option.
    pub fn maybe_auto_download(&mut self) {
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
        self.download_server_mods(ids);
    }

    // ------------------------------------------------------------------ launch

    /// Build and spawn the DayZ command line.
    ///
    /// `target` is `None` for a plain game start (enabled mods only) and
    /// `Some` when joining a specific server (the server's mod list wins).
    pub fn launch(&mut self, target: Option<ServerAddr>, password: String) {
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
                    self.quit_after_launch = true;
                }
            }
            Err(err) => self.toast_error(format!("启动 DayZ 失败：{err}")),
        }
    }

    /// Open the «加入服务器» dialog: the server's required mods and their
    /// local install state are checked before DayZ is started.
    pub fn request_join(&mut self, addr: ServerAddr, password: String) {
        if self.install.is_none() {
            self.toast_error("没有找到 DayZ。请在「设置」里指定游戏安装目录。");
            return;
        }
        self.join_dialog = Some(JoinDialog::new(addr.clone(), password));
        self.mod_download_log = None;
        if self.server_rules(&addr).is_none() {
            if self.selected.as_ref() == Some(&addr) {
                // Already selected but the rules are still unknown: ask again.
                self.details = None;
                self.details_busy = false;
                self.mod_meta_error = None;
                self.resolve_details(&addr);
            } else {
                self.select_server(addr);
            }
        }
    }

    /// Connect to the address typed in the Play tab.
    pub fn connect_typed(&mut self) {
        let raw = self.connect_addr.trim().to_string();
        if raw.is_empty() {
            self.toast_error("请填写服务器地址，例如 203.0.113.10:2302");
            return;
        }
        match raw.parse::<ServerAddr>() {
            Ok(addr) => {
                let password = self.connect_password.clone();
                self.request_join(addr, password);
            }
            Err(err) => self.toast_error(format!("地址格式不正确：{err}")),
        }
    }

    // ------------------------------------------------------------- mod helpers

    /// Toggle a local mod and persist the choice.
    pub fn set_mod_enabled(&mut self, key: &str, value: bool) {
        self.store.config.mods.set_enabled(key, value);
        if let Some(module) = self.mods.mods.iter_mut().find(|m| m.key() == key) {
            module.enabled = value;
        }
        self.store.mark_dirty();
    }

    pub fn enable_all_mods(&mut self, value: bool) {
        let keys: Vec<String> = self.mods.mods.iter().map(|m| m.key()).collect();
        for module in self.mods.mods.iter_mut() {
            module.enabled = value;
        }
        for key in keys {
            self.store.config.mods.set_enabled(&key, value);
        }
        self.store.config.mods.sync(&self.mods.mods);
        self.store.mark_dirty();
    }

    pub fn move_mod(&mut self, key: &str, delta: i32) {
        self.store.config.mods.move_entry(key, delta);
        self.store.config.mods.sync(&self.mods.mods);
        self.store.mark_dirty();
    }

    /// The command line the «启动参数» tab previews.
    pub fn preview_command(&self) -> String {
        let Some(install) = self.install.clone() else {
            return "未检测到 DayZ：预览需要安装路径。".to_string();
        };
        let request = LaunchRequest {
            install,
            steam_exe: self.steam.as_ref().map(|s| s.steam_executable()),
            method: self.store.config.launch_method,
            flags: self.store.config.flags.clone(),
            player_name: self.store.config.player_name.clone(),
            server: None,
            mod_paths: self.mods.mod_paths(),
        };
        match LaunchPlan::build(&request) {
            Ok(plan) => plan.preview,
            Err(err) => format!("<{err}>"),
        }
    }
}

/// One-line description of the Steam client link (account + subscriptions).
fn steam_status_line(ugc: &mut SteamUgc) -> String {
    match ugc.account_id() {
        Some(account) => format!(
            "已连接本机 Steam 客户端（账号 {account}，已订阅 {} 个创意工坊物品）",
            ugc.subscribed_count()
        ),
        None => format!(
            "已连接本机 Steam 客户端（已订阅 {} 个创意工坊物品）",
            ugc.subscribed_count()
        ),
    }
}
