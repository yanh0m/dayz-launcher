//! DayZ command line construction and process launching.
//!
//! Steam is the default launch method because it keeps BattlEye, the overlay
//! and Workshop bookkeeping intact. A direct executable start is available for
//! troubleshooting or for Steam-less installs.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::server::ServerAddr;
use crate::steam::GameInstall;
use crate::util;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum LaunchMethod {
    #[default]
    Steam,
    Direct,
}

impl LaunchMethod {
    pub fn label(self) -> &'static str {
        match self {
            LaunchMethod::Steam => "Steam",
            LaunchMethod::Direct => "Direct executable",
        }
    }
}

/// Switches exposed in the Parameters tab. Values are always emitted in a
/// stable order so the preview does not jump around.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LaunchFlags {
    pub nosplash: bool,
    pub no_pause: bool,
    pub windowed: bool,
    pub do_logs: bool,
    pub admin_log: bool,
    pub net_log: bool,
    pub freeze_check: bool,
    pub new_errors_are_warnings: bool,
    pub script_debug: bool,
    pub file_patching: bool,
    pub no_logs: bool,
    pub profile_dir: String,
    pub battleye_path: String,
    pub cpu_count: Option<u32>,
    pub max_mem: Option<u32>,
    pub max_vram: Option<u32>,
    /// Only used for direct launches; Steam handles BattlEye itself.
    pub use_battleye: bool,
    /// Free-form extra switches, parsed with quote support.
    pub extra: String,
}

impl LaunchFlags {
    pub fn switches(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.nosplash {
            out.push("-nosplash".to_string());
        }
        if self.no_pause {
            out.push("-noPause".to_string());
        }
        if self.windowed {
            out.push("-window".to_string());
        }
        if self.do_logs {
            out.push("-dologs".to_string());
        }
        if self.admin_log {
            out.push("-adminlog".to_string());
        }
        if self.net_log {
            out.push("-netlog".to_string());
        }
        if self.freeze_check {
            out.push("-freezecheck".to_string());
        }
        if self.new_errors_are_warnings {
            out.push("-newErrorsAreWarnings=1".to_string());
        }
        if self.script_debug {
            out.push("-scriptDebug=true".to_string());
        }
        if self.file_patching {
            out.push("-filePatching".to_string());
        }
        if self.no_logs {
            out.push("-noLogs".to_string());
        }
        if let Some(count) = self.cpu_count.filter(|c| *c > 0) {
            out.push(format!("-cpuCount={count}"));
        }
        if let Some(mem) = self.max_mem.filter(|m| *m > 0) {
            out.push(format!("-maxMem={mem}"));
        }
        if let Some(vram) = self.max_vram.filter(|v| *v > 0) {
            out.push(format!("-maxVRAM={vram}"));
        }
        out
    }
}

#[derive(Clone, Debug)]
pub struct ServerTarget {
    pub addr: ServerAddr,
    pub password: Option<String>,
}

#[derive(Clone, Debug)]
pub struct LaunchRequest {
    pub install: GameInstall,
    pub steam_exe: Option<PathBuf>,
    pub method: LaunchMethod,
    pub flags: LaunchFlags,
    pub player_name: String,
    pub server: Option<ServerTarget>,
    pub mod_paths: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub method: LaunchMethod,
    pub preview: String,
}

impl LaunchPlan {
    pub fn build(request: &LaunchRequest) -> Result<Self> {
        let game_args = game_arguments(request);
        // Joining a server always runs the game directly: `steam -applaunch 221100`
        // hands control to the official launcher, which drops `-connect`/`-port`.
        let method = if request.server.is_some() {
            LaunchMethod::Direct
        } else {
            request.method
        };
        match method {
            LaunchMethod::Steam => {
                let steam = request.steam_exe.clone().ok_or_else(|| {
                    Error::not_found(
                        "Steam executable not found; set the Steam folder in Settings",
                    )
                })?;
                let mut args = vec!["-applaunch".to_string(), request.install.app_id.to_string()];
                args.extend(game_args);
                let preview = util::command_line(&steam, &args);
                Ok(Self {
                    program: steam,
                    args,
                    cwd: request.install.root.clone(),
                    method: LaunchMethod::Steam,
                    preview,
                })
            }
            LaunchMethod::Direct => {
                let program = if request.flags.use_battleye {
                    request
                        .install
                        .battleye_launcher()
                        .unwrap_or_else(|| request.install.executable())
                } else {
                    request.install.executable()
                };
                let preview = util::command_line(&program, &game_args);
                Ok(Self {
                    program,
                    args: game_args,
                    cwd: request.install.root.clone(),
                    method: LaunchMethod::Direct,
                    preview,
                })
            }
        }
    }

    pub fn spawn(&self) -> Result<u32> {
        let mut command = Command::new(&self.program);
        command.args(&self.args);
        if self.cwd.is_dir() {
            command.current_dir(&self.cwd);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            if self.method == LaunchMethod::Steam {
                command.creation_flags(CREATE_NO_WINDOW);
            }
        }
        command
            .stdin(Stdio::null())
            .spawn()
            .map(|child| child.id())
            .map_err(|e| {
                Error::Io(std::io::Error::new(
                    e.kind(),
                    format!("failed to start {}: {e}", self.program.display()),
                ))
            })
    }
}

pub fn game_arguments(request: &LaunchRequest) -> Vec<String> {
    let mut args = Vec::new();

    if !request.mod_paths.is_empty() {
        let joined = request
            .mod_paths
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join(";");
        args.push(format!("-mod={joined}"));
    }

    let name = request.player_name.trim();
    if !name.is_empty() {
        args.push(format!("-name={name}"));
    }
    if !request.flags.profile_dir.trim().is_empty() {
        args.push(format!("-profiles={}", request.flags.profile_dir.trim()));
    }
    if !request.flags.battleye_path.trim().is_empty() {
        args.push(format!("-BEpath={}", request.flags.battleye_path.trim()));
    }

    if let Some(server) = &request.server {
        args.push(format!("-connect={}", server.addr.host));
        args.push(format!("-port={}", server.addr.port));
        if let Some(password) = server.password.as_ref().filter(|p| !p.is_empty()) {
            args.push(format!("-password={password}"));
        }
    }

    args.extend(request.flags.switches());
    args.extend(parse_extra_args(&request.flags.extra));
    args
}

/// Split a user supplied string into arguments, honouring double quotes.
pub fn parse_extra_args(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut has_content = false;
    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                has_content = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_content {
                    out.push(std::mem::take(&mut current));
                    has_content = false;
                }
            }
            c => {
                current.push(c);
                has_content = true;
            }
        }
    }
    if has_content {
        out.push(current);
    }
    out
}

/// Open a URL with the platform handler (used for `steam://` workshop links).
pub fn open_external(url: &str) -> Result<()> {
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", "", url]);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        command.arg(url);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = Command::new("xdg-open");
        command.arg(url);
        command
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| Error::Http(format!("cannot open {url}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install() -> GameInstall {
        GameInstall {
            app_id: 221100,
            name: "DayZ".into(),
            root: PathBuf::from(r"C:\Games\DayZ"),
            library: PathBuf::from(r"C:\Games\Steam"),
            ..Default::default()
        }
    }

    fn request() -> LaunchRequest {
        LaunchRequest {
            install: install(),
            steam_exe: Some(PathBuf::from(r"C:\Steam\steam.exe")),
            method: LaunchMethod::Steam,
            flags: LaunchFlags {
                nosplash: true,
                no_pause: true,
                do_logs: true,
                new_errors_are_warnings: true,
                extra: "-dologs2 -foo=\"bar baz\"".into(),
                ..Default::default()
            },
            player_name: "Survivor".into(),
            server: Some(ServerTarget {
                addr: ServerAddr::new("203.0.113.10", 2302),
                password: None,
            }),
            mod_paths: vec![
                PathBuf::from(r"C:\Steam\steamapps\workshop\content\221100\1559212036"),
                PathBuf::from(r"C:\Steam\steamapps\workshop\content\221100\1564026768"),
            ],
        }
    }

    #[test]
    fn builds_steam_plan() {
        let mut request = request();
        request.server = None;
        let plan = LaunchPlan::build(&request).unwrap();
        assert_eq!(plan.program, PathBuf::from(r"C:\Steam\steam.exe"));
        assert_eq!(plan.args[0], "-applaunch");
        assert_eq!(plan.args[1], "221100");
        assert!(plan.args.contains(&"-name=Survivor".to_string()));
        assert!(plan
            .args
            .iter()
            .any(|a| a.starts_with("-mod=") && a.contains(';')));
        assert!(plan.preview.contains("-applaunch 221100"));
    }

    #[test]
    fn builds_direct_plan_with_battleye_preference() {
        let mut request = request();
        request.method = LaunchMethod::Direct;
        let plan = LaunchPlan::build(&request).unwrap();
        assert_eq!(
            plan.program,
            PathBuf::from(r"C:\Games\DayZ").join("DayZ_x64.exe")
        );
        assert_eq!(plan.method, LaunchMethod::Direct);
    }

    #[test]
    fn splits_quoted_extra_args() {
        assert_eq!(
            parse_extra_args(r#"-a  -b="hello world" -c"#),
            vec!["-a", "-b=hello world", "-c"]
        );
        assert!(parse_extra_args("   ").is_empty());
    }

    #[test]
    fn password_only_when_present() {
        let mut request = request();
        request.server.as_mut().unwrap().password = Some("secret".into());
        assert!(game_arguments(&request).contains(&"-password=secret".to_string()));
        request.server.as_mut().unwrap().password = Some(String::new());
        assert!(!game_arguments(&request)
            .iter()
            .any(|a| a.starts_with("-password=")));
    }

    #[test]
    fn requires_steam_executable_for_steam_mode() {
        let mut request = request();
        request.server = None;
        request.steam_exe = None;
        assert!(LaunchPlan::build(&request).is_err());
        request.method = LaunchMethod::Direct;
        assert!(LaunchPlan::build(&request).is_ok());
    }

    #[test]
    fn joining_a_server_always_runs_the_game_directly() {
        let mut request = request();
        request.method = LaunchMethod::Steam;
        let plan = LaunchPlan::build(&request).unwrap();
        assert_eq!(plan.method, LaunchMethod::Direct);
        assert_eq!(
            plan.program,
            PathBuf::from(r"C:\Games\DayZ").join("DayZ_x64.exe")
        );
        assert!(plan.args.contains(&"-connect=203.0.113.10".to_string()));
        assert!(plan.args.contains(&"-port=2302".to_string()));
        assert!(!plan.args.iter().any(|a| a == "-applaunch"));
    }
}
