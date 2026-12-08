use crate::{
    Error, Result, claude,
    rex::{self, Rex},
};
use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Default)]
struct Checks {
    failed: bool,
}
impl Checks {
    fn ok(&self, message: &str) {
        println!("OK {message}");
    }
    fn warn(&self, message: &str) {
        println!("WARN {message}");
    }
    fn fail(&mut self, message: &str) {
        self.failed = true;
        println!("FAIL {message}");
    }
}

fn last_line(bytes: &[u8]) -> Option<&str> {
    std::str::from_utf8(bytes)
        .ok()?
        .lines()
        .map(str::trim)
        .rfind(|s| !s.is_empty())
}

fn login_it2(checks: &mut Checks) {
    let Some(shell) = env::var_os("SHELL").filter(|s| !s.is_empty()) else {
        checks.warn("login it2: SHELL is unset; login discovery is unverified");
        return;
    };
    let output = Command::new(shell)
        .args(["-lc", "command -v it2"])
        .stdin(Stdio::null())
        .output();
    let Ok(output) = output else {
        checks.warn("login it2: cannot start SHELL; login discovery is unverified");
        return;
    };
    if !output.status.success() {
        checks.fail("login it2: not found; put the package's it2 symlink first in the login PATH");
        return;
    }
    let Some(path) = last_line(&output.stdout) else {
        checks.warn("login it2: discovery output is unreadable or empty; check command -v it2 in a login shell");
        return;
    };
    if env::current_exe().is_ok_and(|this| {
        rex::executable(Path::new(path)) && claude::same_executable(Path::new(path), &this)
    }) {
        checks.ok("login it2: resolves to this package's executable");
    } else {
        checks.fail("login it2: another command shadows this package; put the package's it2 symlink first in the login PATH");
    }
}

fn backend_markers(path: &Path) -> std::io::Result<bool> {
    let mut file = File::open(path)?;
    let markers: [&[u8]; 2] = [b"Created new pane:", b"ITermBackend"];
    let mut found = [false; 2];
    let mut buffer = vec![0u8; 64 * 1024 + 16];
    let mut tail = 0;
    loop {
        let count = file.read(&mut buffer[tail..])?;
        if count == 0 {
            return Ok(found.iter().all(|v| *v));
        }
        let end = tail + count;
        for (marker, present) in markers.iter().zip(&mut found) {
            *present |= buffer[..end].windows(marker.len()).any(|s| s == *marker);
        }
        if found.iter().all(|v| *v) {
            return Ok(true);
        }
        tail = end.min(16);
        buffer.copy_within(end - tail..end, 0);
    }
}

fn claude_checks(checks: &mut Checks) {
    let Ok(path) = claude::find_executable() else {
        checks.fail("Claude CLI: not found in PATH; install Claude Code before using the launcher");
        return;
    };
    match Command::new(&path)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
    {
        Ok(output) if output.status.success() => {
            if let Some(version) = last_line(&output.stdout)
                .filter(|v| v.len() <= 200 && !v.chars().any(char::is_control))
            {
                checks.ok(&format!("Claude CLI version: {version}"));
            } else {
                checks.warn("Claude CLI: version output could not be verified");
            }
        }
        _ => checks.fail("Claude CLI: --version failed; check the Claude installation"),
    }
    match fs::canonicalize(path).and_then(|path| backend_markers(&path)) {
        Ok(true) => checks.ok("Claude backend: Created new pane: and ITermBackend markers are present; runtime compatibility still needs e2e"),
        Ok(false) => checks.warn("Claude backend: expected markers are missing; compatibility is unverified"),
        Err(_) => checks.warn("Claude backend: executable cannot be read; compatibility is unverified"),
    }
}

fn settings_checks(checks: &Checks) {
    let Some(home) = env::var_os("HOME") else {
        checks.warn("teammateMode: HOME is unset; use rex-it2 claude to select iterm2");
        return;
    };
    let path = PathBuf::from(home).join(".claude/settings.json");
    let value = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice::<serde_json::Value>(&bytes).ok(),
        Err(_) => None,
    };
    match value.as_ref().and_then(|v| v.get("teammateMode")).and_then(|v| v.as_str()) {
        Some("iterm2") => checks.ok("teammateMode: user settings select iterm2"),
        Some("tmux" | "in-process") => checks.warn("teammateMode: settings select another backend; use rex-it2 claude without an explicit mode override"),
        _ => checks.warn("teammateMode: setting is unset or unreadable; use rex-it2 claude to select iterm2"),
    }
}

pub fn run() -> Result<()> {
    let mut checks = Checks::default();
    let block = env::var("REX_BLOCK").ok().filter(|b| !b.is_empty());
    if block.is_some() {
        checks.ok("Rex environment: REX_BLOCK is set");
    } else {
        checks.fail("Rex environment: REX_BLOCK is missing; open a new Rex block");
    }
    match Rex::discover() {
        Ok(rex) => match rex.list() {
            Ok(bytes) => {
                checks.ok("Rex CLI: block ls succeeded");
                if let Some(block) = block {
                    if std::str::from_utf8(&bytes)
                        .is_ok_and(|s| s.lines().any(|id| id.trim() == block))
                    {
                        checks.ok("Rex block: current ID is listed");
                    } else {
                        checks.fail("Rex block: current ID is not listed; open a new Rex block");
                    }
                }
            }
            Err(_) => checks.fail("Rex CLI: block ls failed; check the Rex server"),
        },
        Err(_) => checks.fail("Rex CLI: not found; set REX_BIN_DIR or add rex to PATH"),
    }
    login_it2(&mut checks);
    claude_checks(&mut checks);
    settings_checks(&checks);
    let shell = env::var_os("SHELL").map(PathBuf::from);
    let probe = if shell
        .as_deref()
        .and_then(Path::file_name)
        .is_some_and(|s| s == "zsh")
    {
        "whence -f claude"
    } else {
        "type claude"
    };
    checks.warn(&format!("init: parent shell function is unverified; run {probe} there and confirm it calls rex-it2 claude"));
    if checks.failed {
        Err(Error::runtime("doctor found FAIL results"))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_uses_last_nonempty_trimmed_line() {
        assert_eq!(
            last_line(b"startup noise\n /path with spaces/it2 \n\n"),
            Some("/path with spaces/it2")
        );
        assert_eq!(last_line(b" \n"), None);
        assert_eq!(last_line(&[0xff]), None);
    }
}
