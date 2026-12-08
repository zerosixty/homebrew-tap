use crate::{log_event, rex};
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn same_executable(left: &Path, right: &Path) -> bool {
    match (fs::metadata(left), fs::metadata(right)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

pub fn find_executable() -> Result<PathBuf, String> {
    let this = env::current_exe().map_err(|_| "cannot identify rex-it2 executable")?;
    let cwd = env::current_dir().map_err(|_| "cannot resolve current directory")?;
    if let Some(path) = env::var_os("PATH") {
        for dir in env::split_paths(&path) {
            let candidate = cwd.join(dir).join("claude");
            if rex::executable(&candidate) && !same_executable(&candidate, &this) {
                return Ok(candidate);
            }
        }
    }
    Err("Claude CLI not found in PATH (links to rex-it2 are skipped)".into())
}

fn launch_args(args: &[OsString], in_rex: bool) -> Vec<OsString> {
    let explicit_mode = args
        .iter()
        .take_while(|a| a.as_os_str() != OsStr::new("--"))
        .any(|a| a == "--teammate-mode" || a.as_encoded_bytes().starts_with(b"--teammate-mode="));
    let mut result = Vec::new();
    if in_rex && !explicit_mode {
        result.extend([OsString::from("--teammate-mode"), OsString::from("iterm2")]);
    }
    result.extend_from_slice(args);
    result
}

pub fn launch(args: &[OsString]) -> Result<(), String> {
    let claude = find_executable()?;
    let block = env::var_os("REX_BLOCK").filter(|b| !b.is_empty());
    let mut command = Command::new(claude);
    command.args(launch_args(args, block.is_some()));
    if let Some(block) = block {
        let mut session = OsString::from("rex:");
        session.push(block);
        command.env("ITERM_SESSION_ID", session);
    }
    log_event("claude", "handoff result=unknown");
    let error = command.exec();
    log_event("claude", "exec failed");
    Err(format!("could not exec Claude CLI ({})", error.kind()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn mode_is_added_only_in_rex() {
        let args = strings(&["--print", "a b 'c'"]);
        assert_eq!(launch_args(&args, false), args);
        assert_eq!(
            launch_args(&args, true),
            strings(&["--teammate-mode", "iterm2", "--print", "a b 'c'"])
        );
    }

    #[test]
    fn explicit_modes_and_separator_are_preserved() {
        for args in [
            strings(&["--teammate-mode", "in-process"]),
            strings(&["--teammate-mode=tmux"]),
        ] {
            assert_eq!(launch_args(&args, true), args);
        }
        assert_eq!(
            launch_args(&strings(&["--", "--teammate-mode=prompt"]), true),
            strings(&["--teammate-mode", "iterm2", "--", "--teammate-mode=prompt"])
        );
    }
}
