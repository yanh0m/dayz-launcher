use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{Error, Result};

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 1536 -> "1.5 KB". Uses binary units, matching what Steam shows.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn format_relative(ts: u64) -> String {
    if ts == 0 {
        return "never".to_string();
    }
    let now = now_unix();
    if now <= ts {
        return "just now".to_string();
    }
    let delta = now - ts;
    match delta {
        0..=59 => format!("{delta}s ago"),
        60..=3599 => format!("{}m ago", delta / 60),
        3600..=86_399 => format!("{}h ago", delta / 3600),
        86_400..=2_591_999 => format!("{}d ago", delta / 86_400),
        _ => format!("{}mo ago", delta / 2_592_000),
    }
}

/// UTC timestamp as `YYYY-MM-DD HH:MM`.
pub fn format_datetime(ts: u64) -> String {
    if ts == 0 {
        return "—".to_string();
    }
    let days = (ts / 86_400) as i64;
    let secs = ts % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02} UTC",
        y,
        m,
        d,
        secs / 3600,
        (secs % 3600) / 60
    )
}

/// Howard Hinnant's `civil_from_days` algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Seconds -> `1h 04m` / `12m 30s`.
pub fn format_duration(seconds: i64) -> String {
    let s = seconds.max(0);
    if s >= 3600 {
        format!("{}h {:02}m", s / 3600, (s % 3600) / 60)
    } else if s >= 60 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{s}s")
    }
}

pub fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if !profile.is_empty() {
                return Some(PathBuf::from(profile));
            }
        }
        if let (Ok(drive), Ok(path)) = (std::env::var("HOMEDRIVE"), std::env::var("HOMEPATH")) {
            return Some(PathBuf::from(format!("{drive}{path}")));
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return Some(PathBuf::from(home));
            }
        }
    }
    None
}

/// Where the launcher keeps `config.json`.
/// `DAYZ_LAUNCHER_HOME` overrides everything (used by tests and the portable build).
pub fn app_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("DAYZ_LAUNCHER_HOME") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    #[cfg(windows)]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.is_empty() {
                return PathBuf::from(appdata).join("DayZLauncher");
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = home_dir() {
            return home.join("Library/Application Support/DayZLauncher");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("dayz-launcher");
        }
    }
    home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config/dayz-launcher")
}

pub fn is_windows() -> bool {
    cfg!(windows)
}

/// Quote one argument for a Windows command line (CommandLineToArgvW rules).
pub fn quote_windows_arg(arg: &str) -> String {
    // `CreateProcess` only splits on whitespace, but DayZ mod paths regularly
    // contain `!`, `@`, `&` and friends which the Steam client and the in-game
    // command line parser can mangle, so quote those as well.
    const METACHARS: &[char] = &[
        ' ', '\t', '\n', '\r', '"', '!', '@', '#', '$', '%', '^', '&', '(', ')', '[', ']',
        '{', '}', '|', ';', ',', '\'', '`', '<', '>', '?', '*',
    ];
    if !arg.is_empty() && !arg.chars().any(|c| METACHARS.contains(&c)) {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                if backslashes > 0 {
                    out.push_str(&"\\".repeat(backslashes));
                    backslashes = 0;
                }
                out.push(ch);
            }
        }
    }
    if backslashes > 0 {
        out.push_str(&"\\".repeat(backslashes * 2));
    }
    out.push('"');
    out
}

fn quote_posix_arg(arg: &str) -> String {
    if !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./=:;,+@".contains(c))
    {
        return arg.to_string();
    }
    format!("'{}'", arg.replace('\'', "'\\''"))
}

pub fn quote_arg(arg: &str) -> String {
    if is_windows() {
        quote_windows_arg(arg)
    } else {
        quote_posix_arg(arg)
    }
}

/// Human readable command line used by the parameter preview and the CLI.
pub fn command_line(program: &std::path::Path, args: &[String]) -> String {
    let mut parts = Vec::with_capacity(args.len() + 1);
    parts.push(quote_arg(&program.to_string_lossy()));
    parts.extend(args.iter().map(|a| quote_arg(a)));
    parts.join(" ")
}

/// Accepts `ip:port`, `host`, `steam://connect/ip:port` and `[::1]:port`.
pub fn parse_host_port(input: &str, default_port: u16) -> Result<(String, u16)> {
    let trimmed = input.trim();
    let without_scheme = trimmed
        .strip_prefix("steam://connect/")
        .or_else(|| trimmed.strip_prefix("steam://"))
        .unwrap_or(trimmed)
        .trim_end_matches('/');
    if without_scheme.is_empty() {
        return Err(Error::invalid("empty server address"));
    }
    if let Some(rest) = without_scheme.strip_prefix('[') {
        if let Some((host, tail)) = rest.split_once(']') {
            let port = tail
                .strip_prefix(':')
                .and_then(|p| p.parse::<u16>().ok())
                .unwrap_or(default_port);
            if host.is_empty() {
                return Err(Error::invalid("empty IPv6 host"));
            }
            return Ok((host.to_string(), port));
        }
    }
    if let Some((host, port)) = without_scheme.rsplit_once(':') {
        if !host.contains(':') && !host.is_empty() {
            if let Ok(port) = port.parse::<u16>() {
                return Ok((host.to_string(), port));
            }
        }
    }
    Ok((without_scheme.to_string(), default_port))
}

pub fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Case-insensitive substring match used by the server search box.
pub fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

pub fn ensure_dir(path: &std::path::Path) -> Result<()> {
    if !path.exists() {
        std::fs::create_dir_all(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_addresses() {
        assert_eq!(
            parse_host_port("127.0.0.1:2402", 2302).unwrap(),
            ("127.0.0.1".to_string(), 2402)
        );
        assert_eq!(
            parse_host_port("steam://connect/dayz.example.com:2302", 2302).unwrap(),
            ("dayz.example.com".to_string(), 2302)
        );
        assert_eq!(
            parse_host_port("dayz.example.com", 2302).unwrap(),
            ("dayz.example.com".to_string(), 2302)
        );
        assert_eq!(
            parse_host_port("[2001:db8::1]:2500", 2302).unwrap(),
            ("2001:db8::1".to_string(), 2500)
        );
        assert!(parse_host_port("   ", 2302).is_err());
    }

    #[test]
    fn quotes_like_windows() {
        assert_eq!(quote_windows_arg("-nosplash"), "-nosplash");
        assert_eq!(
            quote_windows_arg(r"-mod=C:\DayZ\!Workshop\@CF"),
            r#""-mod=C:\DayZ\!Workshop\@CF""#
        );
        assert_eq!(quote_windows_arg(""), "\"\"");
        assert_eq!(quote_windows_arg("say \"hi\""), "\"say \\\"hi\\\"\"");
    }

    #[test]
    fn formats_dates() {
        assert_eq!(format_datetime(0), "—");
        assert_eq!(format_datetime(1_700_000_000), "2023-11-14 22:13 UTC");
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024 * 1024), "5.0 GB");
    }
}
