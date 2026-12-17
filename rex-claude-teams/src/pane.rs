use crate::{Error, Result, log_event, rex::Rex};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

/// How long `run` waits for the new pane's shell to read its command. The typed
/// line waits in the terminal until the shell's startup files have finished.
fn read_timeout() -> Duration {
    // Debug builds let process tests use a short timeout.
    #[cfg(debug_assertions)]
    if let Some(ms) = env::var("REX_CLAUDE_TEAMS_TEST_READ_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return Duration::from_millis(ms);
    }
    Duration::from_secs(60)
}

/// The private command file for one pane. Pane IDs are unique and Claude runs
/// one command in each new pane, so the name needs no random part.
fn command_file(id: &str) -> PathBuf {
    let hex: String = id.bytes().map(|b| format!("{b:02x}")).collect();
    env::temp_dir().join(format!("rex-claude-teams-{hex}.sh"))
}

pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Removes the command file when `run` returns, on every path.
struct Pending<'a>(&'a Path);

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0);
    }
}

pub fn run(rex: &Rex, id: &str, command: &str) -> Result<()> {
    let path = command_file(id);
    let quoted = path
        .to_str()
        .filter(|p| path.is_absolute() && !p.contains(['\n', '\r']))
        .map(quote)
        .ok_or_else(|| Error::runtime("TMPDIR must be an absolute UTF-8 path without newlines"))?;
    // The carriage return at the end is the Enter key.
    let line = format!(" exec /bin/sh {quoted}\r");
    if line.len() >= 1024 {
        return Err(Error::runtime(
            "TMPDIR path is too long for safe terminal delivery",
        ));
    }
    // Claude does not pass TERM_PROGRAM to teammates. Use the leader's value, so
    // a leader started with its own TERM_PROGRAM behaves the same in every pane.
    let terminal = env::var("TERM_PROGRAM")
        .map(|t| format!("export TERM_PROGRAM={}\n", quote(&t)))
        .unwrap_or_default();
    let script = format!("/bin/rm -f -- {quoted} || exit 1\n{terminal}{command}\n");
    // create_new refuses an existing file or symlink, and 0600 keeps it private.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .map_err(|_| {
            Error::runtime(
                "cannot create the private command file; a run may already be pending for this pane",
            )
        })?;
    let _pending = Pending(&path);
    file.write_all(script.as_bytes())
        .map_err(|_| Error::runtime("cannot write the private command file"))?;
    drop(file);
    // The pane's shell replaces itself with /bin/sh, which deletes the file and
    // runs Claude's POSIX command. Only this short line goes through the terminal.
    rex.send(id, &line)?;
    let start = Instant::now();
    let timeout = read_timeout();
    while fs::exists(&path).map_err(|_| Error::runtime("cannot check the private command file"))? {
        if start.elapsed() >= timeout {
            return Err(Error::runtime(format!(
                "pane did not read its command within {} seconds; command removed",
                timeout.as_secs()
            )));
        }
        thread::sleep(Duration::from_millis(25));
    }
    log_event("run delivered; teammate result=unknown");
    Ok(())
}

pub fn close(rex: &Rex, id: &str) -> Result<()> {
    // A teammate pane closes by itself when its Claude exits, often just before
    // Claude asks to close it. A pane that is no longer listed counts as closed.
    let result = rex.close(id).or_else(|error| match rex.list() {
        Ok(list)
            if !list
                .split(|&b| b == b'\n')
                .any(|line| line == id.as_bytes()) =>
        {
            Ok(())
        }
        _ => Err(error),
    });
    // A run that was killed while it waited leaves its command file behind.
    let cleanup = match fs::remove_file(command_file(id)) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            Err(Error::runtime("cannot remove the private command file"))
        }
        _ => Ok(()),
    };
    result.and(cleanup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_handles_spaces_and_apostrophes() {
        assert_eq!(quote("a b'c"), "'a b'\\''c'");
        assert_eq!(quote(""), "''");
    }
}
