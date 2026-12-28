//! `dayz-core` — the engine of the DayZ launcher.
//!
//! The crate is intentionally UI agnostic so the same logic powers the
//! `egui` desktop client, the headless CLI and the test suite.
//!
//! Layout:
//! * [`config`]   — persisted launcher settings, favourites and history
//! * [`steam`]    — Steam library discovery (registry, `libraryfolders.vdf`, ACF)
//! * [`vdf`]      — the small Valve KeyValues parser used by Steam files
//! * [`a2s`]      — Valve A2S packet encoding/decoding (info, rules, split packets)
//! * [`rules`]    — DayZ's binary `A2S_RULES` blob (mod list, required build, ...)
//! * [`master`]   — the legacy Steam master-server UDP directory
//! * [`directory`] — pick a directory source and merge query results
//! * [`webapi`]   — `IGameServersService/GetServerList/v1` (HTTPS server list)
//! * [`dzsa`]     — DayZ SA Launcher community API (details + mod lists, no UDP)
//! * [`query`]    — high level server query (info + rules + ping)
//! * [`server`]   — server model, keyword interpretation, filtering/sorting
//! * [`workshop`] — Steam Workshop metadata
//! * [`steamugc`]  — Workshop subscribe/download via the Steamworks SDK
//! * [`mods`]     — installed mods, load order, required-mod resolution
//! * [`launch`]   — DayZ command line construction and process spawning
//! * [`news`]     — Steam news feed for DayZ

pub mod a2s;
pub mod config;
pub mod directory;
pub mod dzsa;
pub mod error;
pub mod launch;
pub mod master;
pub mod modlist;
pub mod mods;
pub mod news;
pub mod query;
pub mod rules;
pub mod server;
pub mod steam;
pub mod steamugc;
pub mod util;
pub mod vdf;
pub mod webapi;
pub mod workshop;

pub use config::{Config, ConfigStore};
pub use directory::{fetch_directory, merge_into, merge_queries, Directory};
pub use dzsa::{DzsaClient, DzsaDirectory, DzsaMod, DzsaServer};
pub use error::{Error, Result};
pub use launch::{LaunchFlags, LaunchMethod, LaunchPlan, LaunchRequest, ServerTarget};
pub use modlist::{build as build_mod_list, ModState, ServerMod, ServerModList};
pub use mods::{ModId, ModLibrary, ModPlan, ModSettings, ModSource, InstalledMod};
pub use query::{query_server, QueryOptions};
pub use rules::{DayzMod, ServerRules};
pub use server::{DayzTags, ServerAddr, ServerFilter, ServerInfo, SortKey};
pub use steam::{GameInstall, SteamInstall};
pub use steamugc::{EnsureReport, ItemCondition, SteamUgc, UgcEvent};
pub use webapi::{ServerEntry, WebApiClient};
pub use workshop::{WorkshopCache, WorkshopClient, WorkshopItem};

/// Steam application id of the DayZ client.
pub const DAYZ_APP_ID: u32 = 221100;
/// Steam application id of the DayZ Experimental client (beta branch).
pub const DAYZ_EXPERIMENTAL_APP_ID: u32 = 1024020;
/// Workshop items for both branches are stored under the DayZ client app id.
pub const DAYZ_WORKSHOP_APP_ID: u32 = DAYZ_APP_ID;
/// Default DayZ game port.
pub const DAYZ_DEFAULT_PORT: u16 = 2302;
