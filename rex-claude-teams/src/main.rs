//! An `it2` command for Claude Code's iTerm2 teammate mode that opens
//! teammate panes in Rex instead. People run the same binary under the name
//! `rex-claude-teams`, a symlink that the installers create.

mod init;
mod it2;
mod pane;
mod rex;

use std::env;
use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
struct Error {
    code: i32,
    message: String,
}

type Result<T> = std::result::Result<T, Error>;

impl Error {
    fn runtime(message: impl Into<String>) -> Self {
        Self {
            code: 1,
            message: message.into(),
        }
    }

    fn usage(message: impl Into<String>) -> Self {
        Self {
            code: 2,
            message: message.into(),
        }
    }
}

/// Appends an event to the file named by REX_CLAUDE_TEAMS_LOG. Only fixed event names
/// and lengths belong here, never command text.
fn log_event(event: &str) {
    let Some(path) = env::var_os("REX_CLAUDE_TEAMS_LOG") else {
        return;
    };
    let Ok(mut file) = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(path)
    else {
        return;
    };
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let _ = writeln!(file, "{time} {event}");
}

fn main() {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    log_event("start");
    match it2::run(&args) {
        Ok(()) => log_event("exit=0"),
        Err(error) => {
            eprintln!("rex-claude-teams: {}", error.message);
            log_event(&format!("exit={}", error.code));
            std::process::exit(error.code);
        }
    }
}
