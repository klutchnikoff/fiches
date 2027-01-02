//! Lightweight Git-style dispatcher for `fiches`.
//!
//! - `fiches` (no subcommand) or `fiches tui ...` -> `fiches-tui`
//! - `fiches mcp ...` -> `fiches-mcp`
//! - `fiches <subcommand> ...` or `--help` / `--version` -> `fiches-cli`

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Tui,
    Cli,
    Mcp,
}

impl Target {
    fn binary_name(self) -> &'static str {
        match self {
            Self::Tui => "fiches-tui",
            Self::Cli => "fiches-cli",
            Self::Mcp => "fiches-mcp",
        }
    }
}

fn route(args: &[OsString]) -> (Target, Vec<OsString>) {
    let mut i = 0;
    while i < args.len() {
        let Some(s) = args[i].to_str() else {
            return (Target::Cli, args.to_vec());
        };
        if s == "--" {
            break;
        }
        if matches!(s, "-h" | "--help" | "-V" | "--version") {
            return (Target::Cli, args.to_vec());
        }
        if matches!(s, "--library" | "--mailto") {
            i += 2;
            continue;
        }
        if s.starts_with("--library=") || s.starts_with("--mailto=") || s.starts_with('-') {
            i += 1;
            continue;
        }
        return match s {
            "tui" => {
                let mut forwarded = args[..i].to_vec();
                forwarded.extend_from_slice(&args[i + 1..]);
                (Target::Tui, forwarded)
            }
            "mcp" => {
                let mut forwarded = args[..i].to_vec();
                forwarded.extend_from_slice(&args[i + 1..]);
                (Target::Mcp, forwarded)
            }
            _ => (Target::Cli, args.to_vec()),
        };
    }
    (Target::Tui, args.to_vec())
}

fn resolve_binary(name: &str) -> PathBuf {
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join(name);
        if sibling.is_file() {
            return sibling;
        }
        let sibling_exe = dir.join(format!("{name}.exe"));
        if sibling_exe.is_file() {
            return sibling_exe;
        }
    }
    PathBuf::from(name)
}

fn exec_target(binary: &OsStr, args: &[OsString]) -> ExitCode {
    let mut command = Command::new(binary);
    command.args(args);

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let err = command.exec();
        eprintln!(
            "error: failed to launch {}: {err}",
            binary.to_string_lossy()
        );
        ExitCode::FAILURE
    }

    #[cfg(not(unix))]
    {
        match command.status() {
            Ok(status) => status
                .code()
                .and_then(|c| u8::try_from(c).ok())
                .map_or(ExitCode::FAILURE, ExitCode::from),
            Err(err) => {
                eprintln!(
                    "error: failed to launch {}: {err}",
                    binary.to_string_lossy()
                );
                ExitCode::FAILURE
            }
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let (target, forwarded) = route(&args);
    let binary = resolve_binary(target.binary_name());
    exec_target(binary.as_os_str(), &forwarded)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn routes_empty_and_tui_flags_to_tui() {
        assert_eq!(route(&os(&[])), (Target::Tui, os(&[])));
        assert_eq!(
            route(&os(&["--library", "/tmp/lib"])),
            (Target::Tui, os(&["--library", "/tmp/lib"]))
        );
        assert_eq!(
            route(&os(&["--library=/tmp/lib", "tui"])),
            (Target::Tui, os(&["--library=/tmp/lib"]))
        );
    }

    #[test]
    fn routes_mcp_and_strips_subcommand() {
        assert_eq!(
            route(&os(&["--library", "/tmp/lib", "mcp", "--stdio"])),
            (Target::Mcp, os(&["--library", "/tmp/lib", "--stdio"]))
        );
    }

    #[test]
    fn routes_subcommands_and_meta_flags_to_cli() {
        assert_eq!(
            route(&os(&["sync", "--project", "Paper"])),
            (Target::Cli, os(&["sync", "--project", "Paper"]))
        );
        assert_eq!(
            route(&os(&["--library", "/tmp/lib", "doctor"])),
            (Target::Cli, os(&["--library", "/tmp/lib", "doctor"]))
        );
        assert_eq!(route(&os(&["--help"])), (Target::Cli, os(&["--help"])));
        assert_eq!(
            route(&os(&["--version"])),
            (Target::Cli, os(&["--version"]))
        );
    }
}
