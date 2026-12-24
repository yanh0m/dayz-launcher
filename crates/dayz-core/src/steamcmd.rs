//! Workshop downloads through Valve's SteamCMD.
//!
//! Steam exposes no public web endpoint that subscribes a user to a Workshop
//! item: `ISteamRemoteStorage/SubscribePublishedFile` is a *publisher* API that
//! only accepts a partner key on `partner.steam-api.com`, and
//! `ISteamUGC::SubscribeItem` only exists inside a running Steam game process.
//! The launcher therefore does what every third party tool does: it asks the
//! official `steamcmd` binary to download the items into the game's Workshop
//! cache (`steamapps/workshop/content/221100/<id>`). DayZ then finds the mods
//! exactly like it does after a Steam-client download.
//!
//! Everything here is pure command construction plus output parsing, so it can
//! be unit tested without a Steam installation.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{Error, Result};

/// Steam app id whose Workshop items are downloaded.
pub const WORKSHOP_APP: u32 = crate::DAYZ_WORKSHOP_APP_ID;

/// Environment override, handy for packaged builds.
pub const STEAMCMD_ENV: &str = "STEAMCMD_PATH";

/// Result of one `+workshop_download_item` line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DownloadOutcome {
    /// `Success. Downloaded item 12345 to "..."`
    Downloaded,
    /// The item was already present and up to date.
    UpToDate,
    /// Valve refused the download (private, removed, wrong app id, ...).
    Failed(String),
    /// No verdict line was found for this item.
    Unknown,
}

impl DownloadOutcome {
    pub fn is_ok(&self) -> bool {
        matches!(self, DownloadOutcome::Downloaded | DownloadOutcome::UpToDate)
    }

    pub fn label(&self) -> &'static str {
        match self {
            DownloadOutcome::Downloaded => "Downloaded",
            DownloadOutcome::UpToDate => "Up to date",
            DownloadOutcome::Failed(_) => "Failed",
            DownloadOutcome::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemResult {
    pub id: u64,
    pub outcome: DownloadOutcome,
}

impl ItemResult {
    pub fn ok(id: u64) -> Self {
        Self {
            id,
            outcome: DownloadOutcome::Downloaded,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DownloadReport {
    pub results: Vec<ItemResult>,
    /// SteamCMD's combined stdout/stderr (keep the tail for diagnostics).
    pub log_tail: String,
    pub exit_code: Option<i32>,
}

impl DownloadReport {
    pub fn succeeded(&self) -> usize {
        self.results.iter().filter(|r| r.outcome.is_ok()).count()
    }

    pub fn failed(&self) -> Vec<&ItemResult> {
        self.results.iter().filter(|r| !r.outcome.is_ok()).collect()
    }

    pub fn is_ok(&self) -> bool {
        !self.results.is_empty() && self.failed().is_empty()
    }

    /// One-line English summary (the CLI and the core tests use this).
    pub fn summary(&self) -> String {
        if self.results.is_empty() {
            return "No items requested".to_string();
        }
        format!(
            "{} downloaded / {} requested ({} failed)",
            self.succeeded(),
            self.results.len(),
            self.results.len() - self.succeeded()
        )
    }

    /// Chinese summary for the window's toast and dialog.
    pub fn summary_zh(&self) -> String {
        if self.results.is_empty() {
            return "没有需要下载的模组".to_string();
        }
        format!(
            "成功 {} 个 / 共 {} 个（失败 {} 个）",
            self.succeeded(),
            self.results.len(),
            self.results.len() - self.succeeded()
        )
    }
}

/// Locate `steamcmd`.
///
/// Order: explicit config path, `STEAMCMD_PATH`, `PATH`, then the usual install
/// directories on Linux/macOS/Windows.
pub fn find_steamcmd(configured: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = configured {
        if let Ok(program) = probe_program(path) {
            return Some(program);
        }
    }
    if let Some(path) = env::var_os(STEAMCMD_ENV) {
        let text = path.to_string_lossy();
        if let Ok(program) = probe_program(&clean_configured_path(&text)) {
            return Some(program);
        }
    }
    if let Some(path) = from_path_var() {
        return Some(path);
    }
    candidates().into_iter().find(|path| probe_program(path).is_ok())
}

/// File names SteamCMD ships with on this platform.
fn exe_names() -> &'static [&'static str] {
    if cfg!(windows) {
        &["steamcmd.exe", "steamcmd.bat", "steamcmd.cmd"]
    } else {
        &["steamcmd.sh", "steamcmd"]
    }
}

/// Turn what the user typed into the real SteamCMD program.
///
/// SteamCMD is distributed as a zip, so people paste the folder far more often
/// than the executable, and Explorer's «复制文件地址» wraps the path in quotes.
/// Both are accepted: the value may be the program itself or the folder that
/// contains it (also one level deeper, `<dir>/steamcmd/...`, as inside Valve's
/// zip). `Err` carries a Chinese reason the settings page shows verbatim.
pub fn probe_program(path: &Path) -> std::result::Result<PathBuf, String> {
    if path.as_os_str().is_empty() {
        return Err("路径为空".to_string());
    }
    if path.is_file() {
        let looks_like = path
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase().starts_with("steamcmd"))
            .unwrap_or(false);
        if looks_like {
            return Ok(path.to_path_buf());
        }
        return Err(format!(
            "{} 不是 SteamCMD（文件名需要以 steamcmd 开头，例如 steamcmd.exe）",
            path.display()
        ));
    }
    if path.is_dir() {
        // `<dir>/steamcmd(.exe|.sh)` plus one level deeper, which is what the
        // official zip unpacks to.
        let mut dirs = vec![path.to_path_buf()];
        for sub in ["steamcmd", "SteamCMD", "steamcmd_unix"] {
            let candidate = path.join(sub);
            if candidate.is_dir() {
                dirs.push(candidate);
            }
        }
        for dir in &dirs {
            for name in exe_names() {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
        return Err(format!(
            "{} 是一个文件夹，但里面找不到 {}",
            path.display(),
            exe_names().join(" / ")
        ));
    }
    Err(format!("路径不存在：{}", path.display()))
}

/// Clean a typed path: trim, drop surrounding quotes, undo the `\\?\`
/// prefix Explorer adds to copied paths, and expand a leading `~/`.
pub fn clean_configured_path(text: &str) -> PathBuf {
    let mut t = text.trim();
    while t.len() > 1
        && ((t.starts_with('"') && t.ends_with('"'))
            || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t = t[1..t.len() - 1].trim();
    }
    if let Some(rest) = t.strip_prefix("\\\\?\\") {
        t = rest;
    }
    if let Some(rest) = t.strip_prefix("~/") {
        if let Some(home) = crate::util::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(t)
}

fn from_path_var() -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    for dir in env::split_paths(&path) {
        for name in exe_names() {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if cfg!(windows) {
        for base in ["C:/steamcmd", "C:/Program Files/steamcmd"] {
            out.push(PathBuf::from(base).join("steamcmd.exe"));
        }
    } else {
        out.push(PathBuf::from("/usr/bin/steamcmd"));
        out.push(PathBuf::from("/usr/games/steamcmd"));
        out.push(PathBuf::from("/usr/local/bin/steamcmd"));
        out.push(PathBuf::from("/opt/steamcmd/steamcmd.sh"));
        if let Some(home) = crate::util::home_dir() {
            out.push(home.join("steamcmd").join("steamcmd.sh"));
            out.push(home.join(".steam/steamcmd/steamcmd.sh"));
        }
    }
    out
}

/// What to run and where the mods land.
#[derive(Clone, Debug)]
pub struct SteamCmd {
    /// The `steamcmd` (or `steamcmd.sh`) executable.
    pub program: PathBuf,
    /// `steamapps/workshop/content/221100` of the game install.
    pub workshop_dir: PathBuf,
    pub app_id: u32,
    /// Empty / `anonymous` = anonymous login.
    pub login: String,
    /// Password for a named login. Never shown in previews or logs.
    pub password: String,
    /// One-time Steam Guard code for a named login (optional).
    pub guard_code: String,
}

impl SteamCmd {
    pub fn new(program: PathBuf, workshop_dir: PathBuf) -> Self {
        Self {
            program,
            workshop_dir,
            app_id: WORKSHOP_APP,
            login: String::new(),
            password: String::new(),
            guard_code: String::new(),
        }
    }

    /// Build from config/`PATH`, using the detected game install for the cache.
    pub fn detect(configured: Option<&Path>, workshop_dir: Option<PathBuf>) -> Result<Self> {
        let program = find_steamcmd(configured).ok_or_else(|| {
            Error::not_found(match configured {
                Some(path) => format!(
                    "steamcmd not found：在「设置 → 模组下载（SteamCMD）」里填写的路径无法使用——{}。\
                     可以填 steamcmd.exe 本身，也可以填它所在的文件夹；留空则自动查找。",
                    probe_program(path)
                        .err()
                        .unwrap_or_else(|| "原因未知".to_string())
                ),
                None => "steamcmd not found：PATH、STEAMCMD_PATH 与常见安装位置里都没有；\
                         请在「设置 → 模组下载（SteamCMD）」里填写 steamcmd 的路径。"
                    .to_string(),
            })
        })?;
        let workshop_dir = workshop_dir.ok_or_else(|| {
            Error::not_found(
                "没有检测到 DayZ 安装目录，无法定位创意工坊缓存；请先在「设置 → 安装位置」填写 DayZ 目录",
            )
        })?;
        Ok(Self::new(program, workshop_dir))
    }

    pub fn with_login(mut self, login: impl Into<String>) -> Self {
        self.login = login.into();
        self
    }

    pub fn with_password(mut self, password: impl Into<String>) -> Self {
        self.password = password.into();
        self
    }

    /// One-time Steam Guard code. It is passed to SteamCMD for this run only
    /// and is never written to the config.
    pub fn with_guard_code(mut self, code: impl Into<String>) -> Self {
        self.guard_code = code.into();
        self
    }

    /// True when SteamCMD logs in as `anonymous` (no account name).
    pub fn is_anonymous(&self) -> bool {
        let login = self.login.trim();
        login.is_empty() || login.eq_ignore_ascii_case("anonymous")
    }

    /// `+force_install_dir` is the folder SteamCMD treats as its root; the
    /// Workshop cache is always placed under `<root>/steamapps/workshop/...`,
    /// so the root is derived from the cache path when possible.
    pub fn force_install_dir(&self) -> PathBuf {
        // .../steamapps/workshop/content/221100 -> ...
        // Walk up until the `steamapps` component, so a deeper custom cache
        // path still resolves to the library root.
        let mut path = self.workshop_dir.clone();
        while let Some(name) = path.file_name() {
            if name.eq_ignore_ascii_case("steamapps") {
                path.pop();
                break;
            }
            if !path.pop() {
                break;
            }
        }
        if path.as_os_str().is_empty() {
            self.workshop_dir.clone()
        } else {
            path
        }
    }

    /// Absolute path a downloaded item ends up in.
    pub fn item_dir(&self, id: u64) -> PathBuf {
        self.workshop_dir.join(id.to_string())
    }

    /// SteamCMD arguments for a batch. `anonymous` never carries a password.
    pub fn args(&self, ids: &[u64]) -> Vec<String> {
        self.args_with(ids, false)
    }

    /// Same as [`SteamCmd::args`], optionally adding `validate` to each
    /// `+workshop_download_item` (used by the per-item repair pass).
    pub fn args_with(&self, ids: &[u64], validate: bool) -> Vec<String> {
        let anonymous = self.is_anonymous();
        let login = if anonymous {
            "anonymous".to_string()
        } else {
            self.login.trim().to_string()
        };
        let mut args = vec!["+login".to_string(), login];
        if !anonymous && !self.password.is_empty() {
            args.push(self.password.clone());
            let guard = self.guard_code.trim();
            if !guard.is_empty() {
                args.push(guard.to_string());
            }
        }
        args.push("+force_install_dir".to_string());
        args.push(self.force_install_dir().display().to_string());
        for id in ids {
            args.push("+workshop_download_item".to_string());
            args.push(self.app_id.to_string());
            args.push(id.to_string());
            if validate {
                args.push("validate".to_string());
            }
        }
        args.push("+quit".to_string());
        args
    }

    /// The same arguments with the password and Steam Guard code masked, for
    /// previews, logs and the "copy command" button.
    pub fn redacted_args(&self, ids: &[u64]) -> Vec<String> {
        let mut args = self.args(ids);
        if !self.is_anonymous() && !self.password.is_empty() {
            // +login, <user>, <password>[, <guard code>]
            if let Some(password) = args.get_mut(2) {
                *password = "<密码>".to_string();
            }
            if !self.guard_code.trim().is_empty() {
                if let Some(guard) = args.get_mut(3) {
                    *guard = "<Steam 令牌>".to_string();
                }
            }
        }
        args
    }

    /// Full command line for logs / the "copy command" button. Credentials
    /// are masked; use [`SteamCmd::args`] to actually run SteamCMD.
    pub fn command_line(&self, ids: &[u64]) -> String {
        crate::util::command_line(&self.program, &self.redacted_args(ids))
    }

    /// SteamCMD's own Workshop bookkeeping file for this app. A stale or
    /// corrupt copy is a known cause of `Download item ... failed (Failure)`.
    pub fn workshop_cache_file(&self) -> PathBuf {
        self.force_install_dir()
            .join("steamapps")
            .join("workshop")
            .join(format!("appworkshop_{}.acf", self.app_id))
    }

    /// Move the Workshop cache file aside so SteamCMD rebuilds it. The backup
    /// is kept as `appworkshop_<app>.acf.bak` and never deleted.
    fn back_up_workshop_cache(&self) -> std::io::Result<Option<PathBuf>> {
        let cache = self.workshop_cache_file();
        if !cache.is_file() {
            return Ok(None);
        }
        let backup = cache.with_extension("acf.bak");
        if backup.exists() {
            let _ = fs::remove_file(&backup);
        }
        fs::rename(&cache, &backup)?;
        Ok(Some(backup))
    }

    fn run(&self, ids: &[u64], validate: bool) -> Result<DownloadReport> {
        let output = Command::new(&self.program)
            .args(self.args_with(ids, validate))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| Error::Io(std::io::Error::new(e.kind(), format!(
                "cannot run {}: {e}",
                self.program.display()
            ))))?;
        let mut text = String::from_utf8_lossy(&output.stdout).to_string();
        text.push('\n');
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        let mut report = parse_output(&text, ids);
        report.exit_code = output.status.code();
        report.log_tail = tail(&text, 40);
        Ok(report)
    }

    /// Run SteamCMD and wait for it. Long downloads mean this blocks.
    ///
    /// A named login first runs the whole batch. If some items still fail, the
    /// Workshop cache file is backed up, then each failed item is retried once
    /// with `validate` in its own SteamCMD process. Anonymous logins skip the
    /// repair pass: DayZ Workshop items normally require an account that owns
    /// the game, so retrying anonymously only wastes time.
    pub fn download(&self, ids: &[u64]) -> Result<DownloadReport> {
        let ids: Vec<u64> = {
            let mut v: Vec<u64> = ids.to_vec();
            v.retain(|id| *id > 0);
            v.sort_unstable();
            v.dedup();
            v
        };
        if ids.is_empty() {
            return Ok(DownloadReport::default());
        }
        if let Some(parent) = self.workshop_dir.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut report = self.run(&ids, false)?;
        if self.is_anonymous() {
            return Ok(report);
        }
        let failed: Vec<u64> = report
            .failed()
            .iter()
            .filter_map(|item| match item.outcome {
                DownloadOutcome::Failed(_) => Some(item.id),
                _ => None,
            })
            .collect();
        if failed.is_empty() {
            return Ok(report);
        }

        // Backup failures (permissions, disk full) must not hide the real
        // SteamCMD error; the retry simply runs against the existing cache.
        let _ = self.back_up_workshop_cache();
        for id in failed {
            let retry = self.run(&[id], true)?;
            report.log_tail = retry.log_tail.clone();
            report.exit_code = retry.exit_code;
            if let Some(item) = retry.results.into_iter().next() {
                if let Some(slot) = report.results.iter_mut().find(|r| r.id == id) {
                    if item.outcome.is_ok() || matches!(item.outcome, DownloadOutcome::Failed(_)) {
                        slot.outcome = item.outcome;
                    }
                }
            }
        }
        Ok(report)
    }
}

/// Parse SteamCMD output into one verdict per requested item.
pub fn parse_output(text: &str, ids: &[u64]) -> DownloadReport {
    let mut report = DownloadReport::default();
    for id in ids {
        let outcome = verdict_for(text, *id);
        report.results.push(ItemResult { id: *id, outcome });
    }
    report
}

fn verdict_for(text: &str, id: u64) -> DownloadOutcome {
    let mut failure: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if !contains_id(line, id) {
            continue;
        }
        let lower = line.to_lowercase();
        if lower.starts_with("success") && lower.contains("downloaded item") {
            return DownloadOutcome::Downloaded;
        }
        if lower.contains("already up to date") || lower.contains("no update needed") {
            return DownloadOutcome::UpToDate;
        }
        if lower.contains("error!") || lower.contains("failed") || lower.contains("no subscription") {
            failure = Some(line.to_string());
        }
    }
    match failure {
        Some(line) => DownloadOutcome::Failed(clean_failure(&line)),
        None => DownloadOutcome::Unknown,
    }
}

/// `id` appears as a full number, not as part of a longer one (so item `5`
/// does not match the `1559212036` download line).
fn contains_id(line: &str, id: u64) -> bool {
    let needle = id.to_string();
    let bytes = line.as_bytes();
    let mut from = 0;
    while let Some(offset) = line[from..].find(&needle) {
        let start = from + offset;
        let end = start + needle.len();
        let before_ok = start == 0 || !bytes[start - 1].is_ascii_digit();
        let after_ok = end >= bytes.len() || !bytes[end].is_ascii_digit();
        if before_ok && after_ok {
            return true;
        }
        from = end;
    }
    false
}

fn clean_failure(line: &str) -> String {
    let trimmed = line.trim_start_matches("ERROR!").trim();
    let trimmed = trimmed.trim_start_matches("FAILED").trim();
    trimmed.to_string()
}

fn tail(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines);
    all[start..].join("\n")
}

/// Classic "cannot execute" check: SteamCMD is 32-bit and needs the i386
/// loader, which is a common missing dependency on 64-bit Linux.
pub fn explain_failure(log: &str) -> Option<String> {
    let lower = log.to_lowercase();
    if lower.contains("ld-linux.so.2") || lower.contains("required file not found") {
        return Some(
            "SteamCMD 需要 32 位运行库（libc6:i386 / lib32gcc-s1）；\
             在 Debian/Ubuntu 上可执行：sudo apt install lib32gcc-s1 libc6:i386"
                .to_string(),
        );
    }
    if lower.contains("steamcmd: not found") || lower.contains("no such file") {
        return Some("找不到 SteamCMD，或它没有执行权限；请检查设置中的路径。".to_string());
    }
    if lower.contains("invalid password") {
        return Some("SteamCMD 密码不正确；请到「设置 → 模组下载（SteamCMD）」重新填写账号密码。".to_string());
    }
    if lower.contains("account logon denied")
        || lower.contains("two-factor")
        || lower.contains("2-factor")
        || lower.contains("steam guard")
        || lower.contains("authenticator")
    {
        return Some(
            "Steam 账号登录被拒绝：请检查账号和密码；若账号开启了 Steam 令牌，\
             请在设置里填写当前的一次性 Steam 令牌验证码后重试。"
                .to_string(),
        );
    }
    if lower.contains("rate limit") || lower.contains("too many requests") {
        return Some("触发了 Steam 的请求频率限制，请等待几分钟后重试。".to_string());
    }
    if lower.contains("no subscription") {
        return Some(
            "Steam 表示该物品没有订阅记录（可能已下架、设为私有，或不属于 DayZ）；\
             请在该模组的创意工坊页面确认物品仍然公开。"
                .to_string(),
        );
    }
    if lower.contains("failed (failure)") {
        if lower.contains("connecting anonymously") {
            return Some(
                "Steam 拒绝了模组下载：匿名登录通常无法下载 DayZ 的创意工坊物品。\
                 请到「设置 → 模组下载（SteamCMD）」填写拥有 DayZ 的 Steam 账号和密码；\
                 若账号启用了 Steam 令牌，还需要填写当前的一次性验证码。"
                    .to_string(),
            );
        }
        return Some(
            "Steam 拒绝了模组下载：请确认该账号拥有 DayZ、密码和 Steam 令牌验证码正确，\
             并且磁盘空间充足；启动器已自动备份工坊缓存并逐项重试过一次。\
             若仍失败，可点列表里的「工坊」按钮在 Steam 中手动订阅。"
                .to_string(),
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd() -> SteamCmd {
        SteamCmd::new(
            PathBuf::from("/usr/bin/steamcmd"),
            PathBuf::from("/games/steamapps/workshop/content/221100"),
        )
    }

    #[test]
    fn builds_anonymous_command() {
        let cmd = cmd();
        let args = cmd.args(&[1559212036, 42]);
        assert_eq!(args[0], "+login");
        assert_eq!(args[1], "anonymous");
        assert!(args.contains(&"+force_install_dir".to_string()));
        assert_eq!(
            args.iter().filter(|a| *a == "+workshop_download_item").count(),
            2
        );
        assert_eq!(args.last().unwrap(), "+quit");
        assert!(args.contains(&"221100".to_string()));
        assert!(args.contains(&"1559212036".to_string()));
    }

    #[test]
    fn honours_named_login() {
        let cmd = cmd().with_login("someone");
        assert_eq!(cmd.args(&[1])[1], "someone");
    }

    #[test]
    fn passes_password_and_guard_to_steamcmd() {
        let cmd = cmd()
            .with_login("survivor")
            .with_password("p@ss word")
            .with_guard_code("ABCDE");
        let args = cmd.args(&[7]);
        assert_eq!(args[0], "+login");
        assert_eq!(args[1], "survivor");
        assert_eq!(args[2], "p@ss word");
        assert_eq!(args[3], "ABCDE");
        assert_eq!(args[4], "+force_install_dir");
    }

    #[test]
    fn anonymous_never_passes_credentials() {
        let cmd = cmd().with_login("anonymous").with_password("secret");
        let args = cmd.args(&[7]);
        assert_eq!(args[1], "anonymous");
        assert!(!args.iter().any(|a| a == "secret"));
    }

    #[test]
    fn redacts_credentials_from_command_line() {
        let cmd = cmd()
            .with_login("survivor")
            .with_password("super-secret")
            .with_guard_code("12345");
        let line = cmd.command_line(&[7]);
        assert!(!line.contains("super-secret"));
        assert!(!line.contains("12345"));
        assert!(line.contains("<密码>"));
        assert!(line.contains("<Steam 令牌>"));
    }

    #[test]
    fn repair_pass_adds_validate() {
        let cmd = cmd().with_login("survivor").with_password("pw");
        let args = cmd.args_with(&[7], true);
        let item = args
            .iter()
            .position(|a| a == "+workshop_download_item")
            .unwrap();
        assert_eq!(args[item + 1], "221100");
        assert_eq!(args[item + 2], "7");
        assert_eq!(args[item + 3], "validate");
        assert!(!cmd.args_with(&[7], false).contains(&"validate".to_string()));
    }

    #[test]
    fn backs_up_workshop_cache_before_repair() {
        let root = std::env::temp_dir().join(format!("dz-steamcmd-cache-{}", std::process::id()));
        let workshop = root.join("steamapps/workshop/content/221100");
        fs::create_dir_all(&workshop).unwrap();
        let cmd = SteamCmd::new(PathBuf::from("/usr/bin/steamcmd"), workshop);
        let cache = cmd.workshop_cache_file();
        fs::create_dir_all(cache.parent().unwrap()).unwrap();
        fs::write(&cache, "old cache").unwrap();

        let backup = cmd.back_up_workshop_cache().unwrap().unwrap();
        assert!(!cache.exists());
        assert_eq!(backup.file_name().unwrap(), "appworkshop_221100.acf.bak");
        assert_eq!(fs::read_to_string(&backup).unwrap(), "old cache");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn anonymous_failure_explains_account_requirement() {
        let log = "Connecting anonymously to Steam Public...\n\
                   ERROR! Download item 3565453559 failed (Failure).";
        let hint = explain_failure(log).unwrap();
        assert!(hint.contains("匿名登录"), "{hint}");
        assert!(hint.contains("账号"), "{hint}");
    }

    #[test]
    fn guard_failure_explains_one_time_code() {
        let log = "Login Failure. Account Logon Denied\n";
        let hint = explain_failure(log).unwrap();
        assert!(hint.contains("Steam 令牌"), "{hint}");
    }

    #[test]
    fn derives_install_dir_and_item_path() {
        let cmd = cmd();
        assert_eq!(cmd.force_install_dir(), PathBuf::from("/games"));
        assert_eq!(
            cmd.item_dir(7),
            PathBuf::from("/games/steamapps/workshop/content/221100/7")
        );
    }

    #[test]
    fn command_line_is_quoted() {
        let cmd = SteamCmd::new(
            PathBuf::from("/opt/my steamcmd/steamcmd.sh"),
            PathBuf::from("/games/steamapps/workshop/content/221100"),
        );
        let line = cmd.command_line(&[5]);
        assert!(line.contains("steamcmd.sh"));
        assert!(line.contains("+workshop_download_item"));
    }

    #[test]
    fn parses_success_and_failure_lines() {
        let log = "\
Redirecting stderr to '/tmp/stderr.txt'
Connecting anonymously to Steam Public...
Success. Downloaded item 1559212036 to \"/games/steamapps/workshop/content/221100/1559212036\" (538560 bytes)
ERROR! Download item 999 failed (Failure).
Success. Downloaded item 77 to \"/games/steamapps/workshop/content/221100/77\"
";
        let report = parse_output(log, &[1559212036, 999, 77, 555]);
        assert_eq!(report.results[0].outcome, DownloadOutcome::Downloaded);
        assert!(report.results[1].outcome.label() == "Failed");
        assert_eq!(report.results[2].outcome, DownloadOutcome::Downloaded);
        assert_eq!(report.results[3].outcome, DownloadOutcome::Unknown);
        assert_eq!(report.succeeded(), 2);
        assert_eq!(report.failed().len(), 2);
        assert!(report.summary().contains("2 downloaded"));
    }

    #[test]
    fn parses_up_to_date() {
        let log = "Success. Checked app state for 1559212036: already up to date";
        let report = parse_output(log, &[1559212036]);
        assert_eq!(report.results[0].outcome, DownloadOutcome::UpToDate);
        assert!(report.is_ok());
    }

    #[test]
    fn detects_missing_32bit_runtime() {
        let log = "linux32/steamcmd: error while loading shared libraries: \
                   /lib/ld-linux.so.2: cannot open shared object file: No such file or directory";
        let hint = explain_failure(log).unwrap();
        assert!(hint.contains("lib32gcc-s1"));
    }

    #[test]
    fn ignores_ids_in_unrelated_lines() {
        // "221100" appears in the app id, but no item verdict line exists.
        let report = parse_output("Downloading item 5 ...\n", &[5]);
        assert_eq!(report.results[0].outcome, DownloadOutcome::Unknown);
        assert!(!report.is_ok());
    }

    #[test]
    fn finding_respects_configured_path() {
        let dir = std::env::temp_dir().join(format!("dz-steamcmd-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe_name = if cfg!(windows) { "steamcmd.exe" } else { "steamcmd" };
        let fake = dir.join(exe_name);
        fs::write(&fake, "#!/bin/sh\n").unwrap();
        assert_eq!(find_steamcmd(Some(&fake)), Some(fake.clone()));
        // The folder that contains steamcmd is accepted as well.
        assert_eq!(find_steamcmd(Some(&dir)), Some(fake.clone()));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn resolves_folders_quotes_and_nested_zips() {
        let base =
            std::env::temp_dir().join(format!("dz-steamcmd-resolve-{}", std::process::id()));
        let nested = base.join("steamcmd");
        fs::create_dir_all(&nested).unwrap();
        let exe_name = if cfg!(windows) { "steamcmd.exe" } else { "steamcmd.sh" };
        let exe = nested.join(exe_name);
        fs::write(&exe, "#!/bin/sh\n").unwrap();

        // Folder, the folder inside Valve's zip, the exe, a quoted exe and the
        // Windows verbatim form all resolve to the same program.
        assert_eq!(probe_program(&base), Ok(exe.clone()));
        assert_eq!(probe_program(&nested), Ok(exe.clone()));
        assert_eq!(probe_program(&exe), Ok(exe.clone()));
        let quoted = format!("\"{}\"", exe.display());
        assert_eq!(
            probe_program(&clean_configured_path(&quoted)),
            Ok(exe.clone())
        );
        let verbatim = format!("\\\\?\\{}", exe.display());
        assert_eq!(
            probe_program(&clean_configured_path(&verbatim)),
            Ok(exe.clone())
        );

        // Clear reasons for the mistakes people actually make.
        let empty = base.join("empty");
        fs::create_dir_all(&empty).unwrap();
        let err = probe_program(&empty).unwrap_err();
        assert!(err.contains("文件夹"), "{err}");
        let missing = base.join("nope");
        assert!(probe_program(&missing).unwrap_err().contains("不存在"));
        let other = base.join("readme.txt");
        fs::write(&other, "hi").unwrap();
        assert!(probe_program(&other).unwrap_err().contains("不是 SteamCMD"));

        fs::remove_dir_all(&base).ok();
    }
}
