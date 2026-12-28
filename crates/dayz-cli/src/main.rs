//! `dayz` — a small headless companion for the DayZ launcher.
//!
//! The GUI is the main product; this binary exists so every feature can be
//! scripted, tested and debugged without a display:
//!
//! ```text
//! dayz detect                     # find Steam + DayZ, print paths
//! dayz servers --limit 20         # IGameServersService/GetServerList/v1
//! dayz servers --query            # ... plus A2S_INFO ping and mod lists
//! dayz servers --master           # legacy UDP master server instead
//! dayz server 1.2.3.4:2302        # one server, with mods and rules
//! dayz mods                       # installed Workshop mods
//! dayz launch 1.2.3.4:2302 --dry-run
//! dayz news                       # Steam news feed
//! dayz config                     # show the persisted settings
//! ```

use std::process::ExitCode;
use std::time::Duration;

use dayz_core::mods::plan_for_server;
use dayz_core::news::NewsClient;
use dayz_core::directory::{fetch_directory, merge_queries};
use dayz_core::dzsa::{DzsaClient, DzsaDirectory};
use dayz_core::query::{query_batch_blocking, query_server, QueryOptions};
use dayz_core::server::{sort_servers, SortKey};
use dayz_core::steam::{detect_with, GameInstall, SteamInstall};
use dayz_core::util;
use dayz_core::webapi::ServerSource;
use dayz_core::workshop::{WorkshopCache, WorkshopClient};
use dayz_core::{
    launch::{LaunchMethod, LaunchPlan, LaunchRequest, ServerTarget},
    master::MasterClient,
    mods::ModLibrary,
    server::ServerAddr,
    ConfigStore, ServerFilter, ServerInfo,
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(command) = args.first().map(|s| s.as_str()) else {
        println!("{USAGE}");
        return Ok(());
    };
    let rest = &args[1..];
    match command {
        "detect" => cmd_detect(),
        "servers" | "list" => cmd_servers(rest),
        "server" | "info" => cmd_server(rest),
        "mods" => cmd_mods(rest),
        "launch" | "play" => cmd_launch(rest),
        "news" => cmd_news(),
        "config" => cmd_config(),
        "help" | "-h" | "--help" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    }
}

const USAGE: &str = "\
dayz <command> [options]

  detect                     Locate Steam libraries and DayZ installs
  servers [options]          List DayZ servers (source from the config, default: --dzsa
                             keyless community directory; --source webapi|dzsa|master|auto)
  server <addr> [--json]     Full details for one server (community API first, A2S fallback)
  mods                       List installed Workshop mods
  launch [addr] [--dry-run]  Build (and optionally run) a launch command
  news                       Latest DayZ news from Steam
  config                     Show the saved configuration
";

// ---------------------------------------------------------------- discovery

struct Env {
    steam: Option<SteamInstall>,
    install: Option<GameInstall>,
    config: ConfigStore,
}

impl Env {
    fn load() -> Self {
        let mut config = ConfigStore::load();
        let steam = detect_with(config.config.steam_root.as_deref());
        let install = match (&steam, &config.config.dayz_root) {
            (Some(steam), _) => steam
                .find_app(config.config.app_id)
                .or_else(|| steam.find_dayz()),
            (None, Some(root)) => Some(local_install(root)),
            _ => None,
        };
        if let (Some(steam), None) = (&steam, &config.config.steam_root) {
            config.config.steam_root = Some(steam.root.clone());
        }
        if let (Some(install), None) = (&install, &config.config.dayz_root) {
            config.config.dayz_root = Some(install.root.clone());
        }
        Env {
            steam,
            install,
            config,
        }
    }
}

fn local_install(root: &std::path::Path) -> GameInstall {
    let library = root
        .ancestors()
        .find(|p| p.join("steamapps").is_dir())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| root.to_path_buf());
    GameInstall {
        app_id: dayz_core::DAYZ_APP_ID,
        name: "DayZ".to_string(),
        root: root.to_path_buf(),
        library,
        ..Default::default()
    }
}

fn cmd_detect() -> Result<(), String> {
    let env = Env::load();
    match &env.steam {
        Some(steam) => {
            println!("Steam root : {}", steam.root.display());
            println!("Steam exe  : {}", steam.steam_executable().display());
            for library in &steam.libraries {
                println!(
                    "Library    : {} ({} app(s))",
                    library.path.display(),
                    library.apps.len()
                );
            }
        }
        None => println!("Steam      : not found (set steam_root in the config)"),
    }
    match &env.install {
        Some(install) => {
            println!("DayZ       : {}", install.root.display());
            println!("Executable : {}", install.executable().display());
            println!("Build      : {}", if install.build_id.is_empty() {
                "unknown"
            } else {
                &install.build_id
            });
            println!("Workshop   : {}", install.workshop_dir().display());
        }
        None => println!("DayZ       : not found"),
    }
    Ok(())
}

// ------------------------------------------------------------------- servers

struct ListArgs {
    query: bool,
    limit: usize,
    filter: String,
    json: bool,
    /// Directory override from `--source`.
    source: Option<ServerSource>,
    /// Key override from `--key`.
    key: Option<String>,
    /// All rows, no `--limit` truncation of the printed output.
    all: bool,
}

fn cmd_servers(args: &[String]) -> Result<(), String> {
    let mut opts = ListArgs {
        query: false,
        limit: 60,
        filter: String::new(),
        json: false,
        source: None,
        key: None,
        all: false,
    };
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--query" | "-q" => opts.query = true,
            "--json" => opts.json = true,
            "--all" => opts.all = true,
            "--limit" | "-n" => {
                index += 1;
                opts.limit = args
                    .get(index)
                    .and_then(|v| v.parse().ok())
                    .ok_or("--limit needs a number")?;
            }
            "--search" | "-s" => {
                index += 1;
                opts.filter = args.get(index).cloned().ok_or("--search needs text")?;
            }
            "--key" | "-k" => {
                index += 1;
                opts.key = Some(args.get(index).cloned().ok_or("--key needs a value")?);
            }
            "--source" => {
                index += 1;
                let value = args.get(index).ok_or("--source needs a value")?;
                opts.source = Some(parse_source(value)?);
            }
            "--web-api" => opts.source = Some(ServerSource::WebApi),
            "--dzsa" => opts.source = Some(ServerSource::Dzsa),
            "--master" => opts.source = Some(ServerSource::Master),
            other => return Err(format!("unknown option `{other}`")),
        }
        index += 1;
    }

    let mut env = Env::load();
    if let Some(key) = &opts.key {
        env.config.config.web_api_key = key.clone();
    }
    let app_id = env.config.config.app_id;
    let source = opts.source.unwrap_or(env.config.config.server_source);
    let web_api = env.config.config.web_api_client();

    println!("Requesting the DayZ server list from Steam (app {app_id}, {})...", source.label());
    let directory = fetch_directory(
        app_id,
        source,
        web_api.as_ref(),
        &DzsaClient::new(),
        &MasterClient::new(),
    )
    .map_err(|e| e.to_string())?;
    println!(
        "{} server(s) announced by {}\n",
        directory.len(),
        directory.source.label()
    );

    let mut servers = directory.infos();
    if servers.is_empty() {
        servers = directory
            .addrs
            .iter()
            .map(|addr| ServerInfo {
                addr: addr.clone(),
                ..Default::default()
            })
            .collect();
    }

    if !opts.query {
        let shown = if opts.all { servers.len() } else { opts.limit };
        if servers.is_empty() {
            println!("(none)");
            return Ok(());
        }
        // Directory rows are already useful; print the table, not bare IPs.
        let mut filter = ServerFilter::default();
        filter.search = opts.filter.clone();
        servers.retain(|server| filter.matches(server));
        sort_servers(&mut servers, SortKey::Players, true);
        let page: Vec<ServerInfo> = servers.iter().take(shown).cloned().collect();
        print_server_table(&page);
        if servers.len() > shown {
            println!("... {} more (use --limit or --all)", servers.len() - shown);
        }
        return Ok(());
    }

    let mut targets: Vec<ServerInfo> = servers
        .iter()
        .filter(|server| {
            let mut filter = ServerFilter::default();
            filter.search = opts.filter.clone();
            filter.matches(server)
        })
        .cloned()
        .collect();
    sort_servers(&mut targets, SortKey::Players, true);
    let limit = if opts.all { targets.len() } else { opts.limit.max(1) };
    targets.truncate(limit);

    eprintln!("Pinging {} server(s) over A2S_INFO...", targets.len());
    let queried = query_batch_blocking(
        targets.iter().map(|server| server.addr.clone()).collect(),
        QueryOptions::browser(),
        24,
    );
    let mut merged = merge_queries(targets, queried);

    let mut filter = ServerFilter::default();
    filter.search = opts.filter;
    merged.retain(|server| filter.matches(server));
    sort_servers(&mut merged, SortKey::Players, true);

    if opts.json {
        let rows: Vec<_> = merged
            .iter()
            .map(|server| {
                format!(
                    "{{\"name\":{},\"addr\":\"{}\",\"map\":{},\"players\":{},\"max\":{},\"ping\":{},\"mods\":{},\"version\":{}}}",
                    json_string(&server.name),
                    server.addr,
                    json_string(&server.map),
                    server.players,
                    server.max_players,
                    server.ping_ms,
                    server.mod_count(),
                    json_string(&server.version)
                )
            })
            .collect();
        println!("[{}]", rows.join(",\n"));
        return Ok(());
    }

    print_server_table(&merged);
    Ok(())
}

/// Look an address up in the DayZ SA Launcher community directory.
///
/// The directory is a single ~14 MB JSON document, so it is only downloaded
/// when the caller did not opt out with `--a2s`.
fn dzsa_lookup(addr: &ServerAddr, use_a2s_only: bool) -> Option<dayz_core::dzsa::DzsaServer> {
    if use_a2s_only {
        return None;
    }
    let directory: DzsaDirectory = match DzsaClient::new().fetch() {
        Ok(directory) => directory,
        Err(err) => {
            eprintln!("warning: DayZ SA Launcher community API unavailable: {err}");
            return None;
        }
    };
    directory.resolve(addr).cloned()
}

fn parse_source(value: &str) -> Result<ServerSource, String> {
    match value.to_ascii_lowercase().as_str() {
        "web" | "webapi" | "web-api" | "api" => Ok(ServerSource::WebApi),
        "master" | "udp" | "legacy" => Ok(ServerSource::Master),
        "auto" => Ok(ServerSource::Auto),
        "dzsa" | "dayzsa" | "community" => Ok(ServerSource::Dzsa),
        other => Err(format!(
            "unknown source `{other}` (use webapi, dzsa, master or auto)"
        )),
    }
}

fn print_server_table(servers: &[ServerInfo]) {
    println!(
        "{:<44} {:<22} {:>7} {:>6} {:>4} Map",
        "Name", "Address", "Players", "Ping", "Mods"
    );
    for server in servers {
        println!(
            "{:<44} {:<22} {:>7} {:>5}ms {:>4} {}",
            util::truncate_chars(&server.name, 44),
            server.addr.to_string(),
            server.slots_label(),
            server.ping_ms,
            server.mod_count(),
            util::truncate_chars(&server.map, 18)
        );
    }
    println!("\n{} server(s)", servers.len());
}

fn cmd_server(args: &[String]) -> Result<(), String> {
    let addr = args
        .iter()
        .find(|a| !a.starts_with('-'))
        .ok_or("usage: dayz server <ip:port>")?;
    let addr: ServerAddr = addr.as_str().parse().map_err(|e: dayz_core::Error| e.to_string())?;

    let use_a2s_only = args.iter().any(|a| a == "--a2s");
    let server = match dzsa_lookup(&addr, use_a2s_only) {
        Some(remote) => remote.to_info(),
        None => {
            let mut opts = QueryOptions::detailed();
            opts.timeout = Duration::from_millis(2000);
            query_server(&addr, &opts).map_err(|e| format!("{addr}: {e}"))?
        }
    };

    println!("Name        : {}", server.name);
    println!("Address     : {}", server.addr);
    println!("Map         : {}", server.map);
    println!("Players     : {}", server.slots_label());
    println!("Ping        : {} ms", server.ping_ms);
    println!("Perspective : {}", server.perspective().label());
    println!("BattlEye    : {}", yes_no(server.tags.battleye));
    println!("Password    : {}", yes_no(server.password));
    println!(
        "Hive        : {}",
        if server.tags.private_hive {
            "private"
        } else if server.tags.external {
            "community"
        } else {
            "official / public"
        }
    );
    if !server.tags.raw.is_empty() {
        println!("Keywords    : {}", server.tags.raw);
    }

    match &server.rules {
        Some(rules) => {
            println!(
                "Version     : {} (build {})",
                if rules.required_version.is_empty() {
                    "?"
                } else {
                    &rules.required_version
                },
                if rules.required_build.is_empty() {
                    "?"
                } else {
                    &rules.required_build
                }
            );
            if !rules.island.is_empty() {
                println!("Island      : {}", rules.island);
            }
            if !rules.mods.is_empty() {
                println!("\nMods ({}):", rules.mods.len());
                for (index, m) in rules.mods.iter().enumerate() {
                    println!(
                        "  {:>2}. {:<40} {}",
                        index + 1,
                        util::truncate_chars(&m.name, 40),
                        m.workshop_id
                    );
                }
            } else {
                println!("\nMods        : vanilla (no Workshop entries reported)");
            }
        }
        None => println!("\nRules       : not published (mod list unknown)"),
    }
    Ok(())
}

// ---------------------------------------------------------------------- mods

/// `dayz mods --server 1.2.3.4:2302` — the server's required mods, enriched
/// with Steam Workshop metadata (name, size, update time).
fn cmd_mods_for_server(env: &Env, addr: &str, args: &[String]) -> Result<(), String> {
    let addr: ServerAddr = addr.parse().map_err(|e: dayz_core::Error| e.to_string())?;
    let install = env
        .install
        .clone()
        .ok_or("DayZ is not installed (run `dayz detect`)")?;
    let library = ModLibrary::scan(&install, &env.config.config.mods);

    let use_a2s_only = args.iter().any(|a| a == "--a2s");
    let server = match dzsa_lookup(&addr, use_a2s_only) {
        Some(remote) => remote.to_info(),
        None => {
            let mut opts = QueryOptions::detailed();
            opts.timeout = Duration::from_millis(2000);
            query_server(&addr, &opts).map_err(|e| format!("{addr}: {e}"))?
        }
    };
    let rules = server.rules.as_ref();

    let mut cache = WorkshopCache::new();
    if env.config.config.mod_metadata_enabled {
        let ids = dayz_core::modlist::ids_to_fetch(rules);
        if !ids.is_empty() {
            println!("Fetching Workshop metadata for {} item(s)...", ids.len());
            let client = WorkshopClient::new();
            if let Err(err) = cache.fill(&client, &ids) {
                eprintln!("warning: Workshop metadata unavailable: {err}");
            }
        }
    }

    let list = dayz_core::modlist::build(rules, &library, Some(&cache));
    if list.unknown {
        println!(
            "{} is unknown to the DayZ SA Launcher community API and never answered A2S_RULES: mod list unknown.",
            addr
        );
        return Ok(());
    }
    if list.mods.is_empty() {
        println!("{} runs vanilla DayZ (no Workshop mods).", addr);
        return Ok(());
    }

    println!(
        "{:<8} {:<34} {:>9} {:<17} Workshop id",
        "State", "Name", "Size", "Updated"
    );
    for m in &list.mods {
        println!(
            "{:<8} {:<34} {:>9} {:<17} {}",
            if m.needs_update() {
                "Outdated"
            } else {
                m.state.label()
            },
            util::truncate_chars(&m.name, 34),
            if m.size > 0 {
                util::format_bytes(m.size)
            } else {
                "-".to_string()
            },
            if m.updated > 0 {
                util::format_datetime(m.updated)
            } else {
                "-".to_string()
            },
            m.id
        );
    }
    println!(
        "\n{} required · {} to download · {} to update · {} total",
        list.mods.len(),
        list.to_download().len(),
        list.to_update().len(),
        util::format_bytes(list.total_size())
    );

    if args.iter().any(|a| a == "--json") {
        let json = serde_json::json!({
            "server": addr.to_string(),
            "mods": list.mods.iter().map(|m| serde_json::json!({
                "id": m.id,
                "name": m.name,
                "size": m.size,
                "updated": m.updated,
                "state": m.state.label(),
                "outdated": m.needs_update(),
                "workshop_url": m.workshop_url(),
            })).collect::<Vec<_>>(),
        });
        println!("{json}");
    }
    if args.iter().any(|a| a == "--download") {
        // Updating an outdated copy is the same Steam subscribe/download call as
        // fetching a missing one, so --download covers both.
        let mut ids = list.to_download();
        ids.extend(list.to_update());
        ids.sort_unstable();
        ids.dedup();
        return download_mods(env, &ids);
    }
    Ok(())
}

/// `dayz mods download <id...>` — Workshop subscribe/download through the local Steam client.
fn cmd_mods_download(env: &Env, args: &[String]) -> Result<(), String> {
    let ids: Vec<u64> = args
        .iter()
        .filter(|a| !a.starts_with('-'))
        .filter_map(|a| a.parse::<u64>().ok())
        .collect();
    if ids.is_empty() {
        return Err("usage: dayz mods download <workshop-id> [more ids...]".to_string());
    }
    download_mods(env, &ids)
}

/// Subscribe and download Workshop items through the local Steam client
/// (Steamworks SDK / `bevy_steamworks`). Blocks until every item is installed,
/// Steam refuses it twice, or the 45 minute timeout expires.
fn download_mods(env: &Env, ids: &[u64]) -> Result<(), String> {
    let mut ids: Vec<u64> = ids.iter().copied().filter(|id| *id > 0).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        println!("Nothing to download: every required mod is installed.");
        return Ok(());
    }

    println!("Connecting to the local Steam client through the Steamworks SDK...");
    let mut ugc = dayz_core::SteamUgc::init(env.config.config.app_id)
        .map_err(|e| format!("Steamworks: {e}"))?;
    ugc.pump();
    match ugc.account_id() {
        Some(account) => println!(
            "Steam account {account} ({} Workshop subscriptions)",
            ugc.subscribed_count()
        ),
        None => println!("Steam did not report a logged-in account; continuing anyway."),
    }

    let report = ugc.ensure(&ids);
    for id in &report.subscribed {
        println!("  {id} subscribed");
    }
    for id in &report.downloading {
        println!("  {id} downloading");
    }
    for id in &report.ready {
        println!("  {id} already installed");
    }
    for id in &report.refused {
        println!("  {id} refused by Steam");
    }

    use std::collections::{HashMap, HashSet};
    let started = std::time::Instant::now();
    let mut retried: HashSet<u64> = HashSet::new();
    let mut refused: HashMap<u64, String> = HashMap::new();
    let mut give_up: HashSet<u64> = report.refused.iter().copied().collect();
    for id in &report.refused {
        refused.insert(*id, "Steam 拒绝下载（物品不存在、未公开或账号未拥有）".to_string());
    }
    for id in &report.refused {
        // One retry for items Steam refused during the first pass.
        let again = ugc.request_download(&[*id]);
        if again.is_empty() {
            give_up.remove(id);
            refused.remove(id);
            retried.insert(*id);
        }
    }

    let mut last_line = std::time::Instant::now() - Duration::from_secs(10);
    loop {
        ugc.pump();
        for event in ugc.take_events() {
            if let dayz_core::UgcEvent::Download { id, ok: false } = event {
                if retried.insert(id) {
                    let again = ugc.request_download(&[id]);
                    if !again.is_empty() {
                        give_up.insert(id);
                        refused.insert(id, "Steam 报告下载失败，重试后仍被拒绝".to_string());
                    }
                } else {
                    give_up.insert(id);
                    refused.insert(id, "Steam 报告下载失败".to_string());
                }
            }
        }

        let installed = ids.iter().filter(|id| ugc.is_installed(**id)).count();
        let pending: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|id| !ugc.is_installed(*id) && !give_up.contains(id))
            .collect();
        if pending.is_empty() {
            break;
        }
        if dayz_core::steamugc::timed_out(started, std::time::Instant::now()) {
            println!("Timed out after 45 minutes; {} / {} items installed.", installed, ids.len());
            return Err("Steam did not finish the Workshop downloads in time".to_string());
        }
        if last_line.elapsed() >= Duration::from_secs(5) {
            last_line = std::time::Instant::now();
            let mut bytes = String::new();
            for id in pending.iter().take(3) {
                if let Some((have, total)) = ugc.download_progress(*id) {
                    bytes.push_str(&format!(
                        " {id}: {}/{}",
                        dayz_core::steamugc::human_bytes(have),
                        dayz_core::steamugc::human_bytes(total)
                    ));
                }
            }
            println!("  {installed} / {} installed{bytes}", ids.len());
        }
        std::thread::sleep(Duration::from_millis(200));
    }

    let mut failed = Vec::new();
    for id in &ids {
        if ugc.is_installed(*id) {
            match ugc.install_info(*id) {
                Some(info) => println!(
                    "  {id} Installed ({}, {})",
                    dayz_core::steamugc::human_bytes(info.size_on_disk),
                    info.folder
                ),
                None => println!("  {id} Installed"),
            }
        } else {
            let reason = refused
                .get(id)
                .cloned()
                .unwrap_or_else(|| "Steam 没有完成下载".to_string());
            println!("  {id} FAILED: {reason}");
            failed.push(*id);
        }
    }
    if !failed.is_empty() {
        return Err(format!(
            "Steam did not install {} of {} Workshop items",
            failed.len(),
            ids.len()
        ));
    }
    println!(
        "Restart the launcher (or press \"Scan mods\") to pick up the new files."
    );
    Ok(())
}

fn cmd_mods(args: &[String]) -> Result<(), String> {
    let env = Env::load();
    if let Some(addr) = flag_value(args, "--server") {
        return cmd_mods_for_server(&env, &addr, args);
    }

    if args.first().map(|s| s.as_str()) == Some("download") {
        return cmd_mods_download(&env, &args[1..]);
    }

    let install = env
        .install
        .ok_or("DayZ is not installed (run `dayz detect`)")?;
    let library = ModLibrary::scan(&install, &env.config.config.mods);
    if library.mods.is_empty() {
        println!(
            "No mods found in {}",
            install.workshop_dir().display()
        );
        return Ok(());
    }
    println!(
        "{:<3} {:<40} {:>9} {:<10} Workshop id",
        "On", "Name", "Size", "Source"
    );
    for m in &library.mods {
        println!(
            "{:<3} {:<40} {:>9} {:<10} {}",
            if m.enabled { "x" } else { " " },
            util::truncate_chars(&m.name, 40),
            util::format_bytes(m.size),
            {
                let label = m.source.label();
                if label.is_empty() {
                    "-"
                } else {
                    label
                }
            },
            if m.id > 0 {
                m.id.to_string()
            } else {
                "-".to_string()
            }
        );
    }
    println!(
        "\n{} mod(s), {} enabled, {} on disk",
        library.mods.len(),
        library.enabled().len(),
        util::format_bytes(library.total_size())
    );
    if args.iter().any(|a| a == "--paths") {
        for path in library.mod_paths() {
            println!("{}", path.display());
        }
    }
    Ok(())
}

// -------------------------------------------------------------------- launch

fn cmd_launch(args: &[String]) -> Result<(), String> {
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let direct = args.iter().any(|a| a == "--direct");
    let addr = args.iter().find(|a| !a.starts_with('-'));
    let password = flag_value(args, "--password");

    let mut env = Env::load();
    let install = env
        .install
        .clone()
        .ok_or("DayZ is not installed (run `dayz detect`)")?;
    // Joining a server always starts the game executable directly: Steam's
    // `-applaunch 221100` opens DayZ's official launcher, which drops the
    // connection arguments instead of entering the server.
    let joining = addr.is_some();
    let method = if direct || joining {
        LaunchMethod::Direct
    } else {
        env.config.config.launch_method
    };
    let mut flags = env.config.config.flags.clone();
    if joining && install.battleye_launcher().is_some() {
        flags.use_battleye = true;
    }

    let mut server = None;
    let mut server_name = String::from("server");
    let mut mod_paths = Vec::new();
    if let Some(addr) = addr {
        let addr: ServerAddr = addr.as_str().parse().map_err(|e: dayz_core::Error| e.to_string())?;
        let info = match dzsa_lookup(&addr, false) {
            Some(remote) => remote.to_info(),
            None => query_server(&addr, &QueryOptions::detailed())
                .map_err(|e| format!("{addr}: {e}"))?,
        };
        let library = ModLibrary::scan(&install, &env.config.config.mods);
        let plan = plan_for_server(info.rules.as_ref(), &library);
        println!("Server : {} ({})", info.name, info.addr);
        server_name = info.name.clone();
        println!("Mods   : {}", plan.summary());
        if !plan.is_ready() {
            for (id, name) in &plan.missing {
                println!("  missing: {name} ({id})");
            }
            for id in &plan.disabled {
                println!("  disabled: {id}");
            }
            return Err("install/enable the mods above, then try again".to_string());
        }
        for id in plan.required.iter().map(|(id, _)| *id) {
            if let Some(module) = library.find(id) {
                mod_paths.push(module.path.clone());
            }
        }
        server = Some(ServerTarget { addr, password });
    } else {
        // Plain game start: use the mods enabled in the launcher config.
        let library = ModLibrary::scan(&install, &env.config.config.mods);
        mod_paths = library.mod_paths();
        if !mod_paths.is_empty() {
            println!("Mods   : {} enabled", mod_paths.len());
        }
    }

    let request = LaunchRequest {
        install: install.clone(),
        steam_exe: env.steam.as_ref().map(|s| s.steam_executable()),
        method,
        flags,
        player_name: env.config.config.player_name.clone(),
        server,
        mod_paths,
    };
    let plan = LaunchPlan::build(&request).map_err(|e| e.to_string())?;
    println!("\n{}\n", plan.preview);

    if dry_run {
        println!("(dry run, nothing was started)");
        return Ok(());
    }
    if let Some(target) = &request.server {
        env.config
            .config
            .record_join(&target.addr, &server_name);
    }
    env.config.save().map_err(|e| e.to_string())?;
    let pid = plan.spawn().map_err(|e| e.to_string())?;
    println!("Started DayZ (pid {pid})");
    Ok(())
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

// ---------------------------------------------------------------------- news

fn cmd_news() -> Result<(), String> {
    println!("Fetching DayZ news from Steam...");
    let items = NewsClient::new()
        .fetch()
        .map_err(|e| format!("news: {e}"))?;
    for item in items {
        println!(
            "\n{}\n{}  {}",
            item.title,
            util::format_datetime(item.date),
            item.url
        );
        let preview: String = item.contents.lines().take(4).collect::<Vec<_>>().join(" ");
        if !preview.trim().is_empty() {
            println!("  {}", util::truncate_chars(&preview, 400));
        }
    }
    Ok(())
}

fn cmd_config() -> Result<(), String> {
    let mut store = ConfigStore::load();
    println!("Config   : {}", store.path.display());
    if let Some(warning) = store.warning.take() {
        println!("Warning  : {warning}");
    }
    store.config.normalize();
    let json = serde_json::to_string_pretty(&store.config).map_err(|e| e.to_string())?;
    println!("{json}");
    Ok(())
}

// ------------------------------------------------------------------- helpers

fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

fn json_string(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}
