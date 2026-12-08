use crate::{Error, Result};
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

pub fn find() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("REX_BIN_DIR") {
        let path = PathBuf::from(dir).join("rex");
        if executable(&path) {
            return Ok(path);
        }
    }
    if let Some(path) = env::var_os("PATH") {
        for dir in env::split_paths(&path) {
            let path = dir.join("rex");
            if executable(&path) {
                return Ok(path);
            }
        }
    }
    if let Some(home) = env::var_os("HOME") {
        let path = PathBuf::from(home).join("Library/Application Support/com.superlogical.rex/RexServer/Versions/Current/Rex Server.app/Contents/MacOS/rex");
        if executable(&path) {
            return Ok(path);
        }
    }
    Err(Error::runtime(
        "Rex CLI not found; set REX_BIN_DIR or add rex to PATH",
    ))
}

pub struct Rex {
    path: PathBuf,
}

impl Rex {
    pub fn discover() -> Result<Self> {
        Ok(Self { path: find()? })
    }

    pub fn call<S: AsRef<OsStr>>(&self, args: &[S]) -> Result<Vec<u8>> {
        let output = Command::new(&self.path)
            .args(args)
            .output()
            .map_err(|_| Error::runtime("could not start Rex CLI"))?;
        if !output.status.success() {
            // Rex gets pane IDs, Ctrl-U and the short exec line, never Claude's
            // command, so its error message is safe to show.
            let stderr = String::from_utf8_lossy(&output.stderr);
            let reason = stderr
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or("no error message");
            return Err(Error::runtime(format!(
                "Rex CLI failed (exit {}): {}",
                output
                    .status
                    .code()
                    .map_or_else(|| "signal".into(), |c| c.to_string()),
                reason.trim_start_matches("Error: ")
            )));
        }
        Ok(output.stdout)
    }

    pub fn list(&self) -> Result<Vec<u8>> {
        self.call(&["block", "ls", "-A", "-q", "--short=false"])
    }

    pub fn split(&self, target: Option<&str>, vertical: bool) -> Result<String> {
        let args = split_args(target, vertical);
        split_id(&self.call(&args)?)
    }

    pub fn send(&self, id: &str, text: &str) -> Result<()> {
        self.call(&["send", "-b", id, "--", text]).map(|_| ())
    }

    pub fn enter(&self, id: &str) -> Result<()> {
        self.call(&["send-key", "-b", id, "enter"]).map(|_| ())
    }

    pub fn close(&self, id: &str) -> Result<()> {
        self.call(&["block", "close", id]).map(|_| ())
    }
}

fn split_args(target: Option<&str>, vertical: bool) -> Vec<String> {
    let mut args = vec!["split".into()];
    if let Some(id) = target {
        args.extend(["-b".into(), id.into()]);
    }
    args.extend([
        if vertical {
            "--split=right"
        } else {
            "--split=below"
        }
        .into(),
        "--focus=false".into(),
        "--json".into(),
    ]);
    args
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b':' | b'-' | b'_'))
}

fn split_id(bytes: &[u8]) -> Result<String> {
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::runtime("Rex split returned invalid JSON"))?;
    value
        .get("block_ids")
        .and_then(|v| v.as_array())
        .and_then(|v| v.first())
        .and_then(|v| v.as_str())
        .filter(|id| valid_id(id))
        .map(str::to_owned)
        .ok_or_else(|| Error::runtime("Rex split JSON has no valid block_ids[0]"))
}
