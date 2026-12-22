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
}

impl SteamCmd {
    pub fn new(program: PathBuf, workshop_dir: PathBuf) -> Self {
        Self {
            program,
            workshop_dir,
            app_id: WORKSHOP_APP,
            login: String::new(),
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

    pub fn args(&self, ids: &[u64]) -> Vec<String> {
        let login = if self.login.trim().is_empty() {
            "anonymous".to_string()
        } else {
            self.login.trim().to_string()
        };
        let mut args = vec![
            "+login".to_string(),
            login,
            "+force_install_dir".to_string(),
            self.force_install_dir().display().to_string(),
        ];
        for id in ids {
            args.push("+workshop_download_item".to_string());
            args.push(self.app_id.to_string());
            args.push(id.to_string());
        }
        args.push("+quit".to_string());
        args
    }

    /// Full command line for logs / the "copy command" button.
    pub fn command_line(&self, ids: &[u64]) -> String {
        crate::util::command_line(&self.program, &self.args(ids))
    }

    /// Run SteamCMD and wait for it. Long downloads mean this blocks.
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
        let output = Command::new(&self.program)
            .args(self.args(&ids))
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
        let mut report = parse_output(&text, &ids);
        report.exit_code = output.status.code();
        report.log_tail = tail(&text, 40);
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
            "steamcmd needs 32-bit runtime libraries (libc6:i386 / lib32gcc-s1); \
             install them with: sudo apt install lib32gcc-s1 libc6:i386"
                .to_string(),
        );
    }
    if lower.contains("steamcmd: not found") || lower.contains("no such file") {
        return Some("steamcmd binary is missing or not executable".to_string());
    }
    if lower.contains("invalid password") || lower.contains("account logon denied") {
        return Some("SteamCMD login failed: check steamcmd_login in the settings".to_string());
    }
    if lower.contains("rate limit exceeded") {
        return Some("Steam rate limit hit: wait a few minutes and retry".to_string());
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
