mod claude;
mod doctor;
mod init;
mod it2;
mod pane;
mod rex;

use std::env;
use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;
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

// Only callers' fixed event names and lengths belong here, never command text.
fn log_event(role: &str, event: &str) {
    let Some(path) = env::var_os("REX_IT2_LOG") else {
        return;
    };
    let Ok(mut file) = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    else {
        return;
    };
    let Ok(meta) = file.metadata() else { return };
    // SAFETY: geteuid has no arguments or preconditions.
    if !meta.is_file()
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.mode() & 0o777 != 0o600
        || meta.nlink() != 1
    {
        return;
    }
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let _ = writeln!(file, "{time} role={role} {event}");
}

fn dispatch(args: &[OsString]) -> Result<()> {
    if args == [OsString::from("--version")] {
        println!("rex-it2 {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let role = env::args_os().next().unwrap_or_default();
    if Path::new(&role)
        .file_name()
        .is_some_and(|name| name == "it2")
    {
        return it2::run(args);
    }
    match args.first().and_then(|a| a.to_str()) {
        Some("claude") => claude::launch(&args[1..]).map_err(Error::runtime),
        Some("init") if args.len() == 2 => {
            print!(
                "{}",
                init::render(args[1].to_str().unwrap_or("")).map_err(Error::usage)?
            );
            Ok(())
        }
        Some("doctor") if args.len() == 1 => doctor::run(),
        Some("--help" | "help") | None => {
            println!(
                "rex-it2: Claude teammate panes in Rex\n\nUsage: rex-it2 claude [ARGS...]\n       rex-it2 init zsh|bash|fish\n       rex-it2 doctor\n       rex-it2 --version\n\nInvoke the it2 symlink for session commands."
            );
            Ok(())
        }
        _ => Err(Error::usage("unknown command; use rex-it2 --help")),
    }
}

fn main() {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let role = if env::args_os()
        .next()
        .is_some_and(|p| Path::new(&p).file_name().is_some_and(|n| n == "it2"))
    {
        "it2"
    } else {
        "rex-it2"
    };
    log_event(role, "start");
    match dispatch(&args) {
        Ok(()) => log_event(role, "exit=0"),
        Err(error) => {
            eprintln!("rex-it2: {}", error.message);
            log_event(role, &format!("exit={}", error.code));
            std::process::exit(error.code);
        }
    }
}
