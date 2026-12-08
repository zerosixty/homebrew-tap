use crate::{Error, Result, log_event, rex::Rex};
use std::env;
use std::ffi::CString;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

fn state_error() -> Error {
    Error::runtime("unsafe or unavailable command state; check TMPDIR ownership and permissions")
}

struct State {
    dir: File,
    path: PathBuf,
}

impl State {
    fn open() -> Result<Self> {
        // SAFETY: geteuid has no arguments or preconditions.
        let uid = unsafe { libc::geteuid() };
        let path = env::temp_dir().join(format!("rex-it2-{uid}"));
        if !path.is_absolute() {
            return Err(Error::runtime("TMPDIR must be an absolute path"));
        }
        match DirBuilder::new().mode(0o700).create(&path) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(_) => return Err(state_error()),
        }
        let dir = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&path)
            .map_err(|_| state_error())?;
        let m = dir.metadata().map_err(|_| state_error())?;
        if !m.is_dir() || m.uid() != uid || m.mode() & 0o777 != 0o700 {
            return Err(state_error());
        }
        Ok(Self { dir, path })
    }

    fn create(&self, name: &str) -> Result<File> {
        let name = CString::new(name).map_err(|_| state_error())?;
        // SAFETY: name is NUL terminated, dir is an open directory, and the
        // returned descriptor is adopted once by File below.
        let fd = unsafe {
            libc::openat(
                self.dir.as_raw_fd(),
                name.as_ptr(),
                libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                0o600,
            )
        };
        if fd < 0 {
            return Err(Error::runtime(
                "cannot create private command state; a run may already be pending",
            ));
        }
        // SAFETY: openat returned a new owned descriptor.
        let file = unsafe { File::from_raw_fd(fd) };
        // A restrictive umask must not produce an unusable state file.
        file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))
            .map_err(|_| state_error())?;
        self.check_file(&file)?;
        Ok(file)
    }

    fn check_file(&self, file: &File) -> Result<()> {
        let m = file.metadata().map_err(|_| state_error())?;
        // SAFETY: geteuid has no arguments or preconditions.
        if !m.is_file()
            || m.uid() != unsafe { libc::geteuid() }
            || m.mode() & 0o777 != 0o600
            || m.nlink() != 1
        {
            return Err(state_error());
        }
        Ok(())
    }

    fn exists(&self, name: &str) -> Result<bool> {
        let name = CString::new(name).map_err(|_| state_error())?;
        // O_NONBLOCK prevents a substituted FIFO from hanging the shim.
        // SAFETY: name and dir meet openat's requirements.
        let fd = unsafe {
            libc::openat(
                self.dir.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::NotFound {
                return Ok(false);
            }
            return Err(state_error());
        }
        // SAFETY: openat returned a new owned descriptor.
        let file = unsafe { File::from_raw_fd(fd) };
        self.check_file(&file)?;
        Ok(true)
    }

    fn remove(&self, name: &str) -> Result<()> {
        let name = CString::new(name).map_err(|_| state_error())?;
        // SAFETY: unlinkat is relative to our owned directory and never follows
        // a final symlink. Names are generated internally, without slashes.
        if unsafe { libc::unlinkat(self.dir.as_raw_fd(), name.as_ptr(), 0) } == 0
            || std::io::Error::last_os_error().kind() == std::io::ErrorKind::NotFound
        {
            Ok(())
        } else {
            Err(state_error())
        }
    }

    fn publish(&self, name: &str, content: &[u8]) -> Result<()> {
        if self.exists(name)? {
            return Err(Error::runtime("command state already exists for this pane"));
        }
        let staged = format!("{}.tmp", token()?);
        let mut file = self.create(&staged)?;
        let result = (|| {
            file.write_all(content)
                .and_then(|_| file.sync_all())
                .map_err(|_| state_error())?;
            let from = CString::new(staged.as_str()).map_err(|_| state_error())?;
            let to = CString::new(name).map_err(|_| state_error())?;
            // SAFETY: both names are internal basenames in our open directory.
            if unsafe {
                libc::renameat(
                    self.dir.as_raw_fd(),
                    from.as_ptr(),
                    self.dir.as_raw_fd(),
                    to.as_ptr(),
                )
            } != 0
            {
                return Err(state_error());
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = self.remove(&staged);
        }
        result
    }

    fn quoted_path(&self, name: &str) -> Result<String> {
        let path = self.path.join(name);
        let path = path
            .to_str()
            .ok_or_else(|| Error::runtime("TMPDIR must be valid UTF-8"))?;
        if path.contains(['\n', '\r']) {
            return Err(Error::runtime("TMPDIR must not contain newlines"));
        }
        Ok(quote(path))
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn token() -> Result<String> {
    let mut random = [0u8; 16];
    File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut random))
        .map_err(|_| state_error())?;
    Ok(hex(&random))
}

fn names(id: &str, token: &str) -> [String; 3] {
    let encoded = hex(id.as_bytes());
    [
        format!("{encoded}-{token}.cmd"),
        format!("{encoded}-{token}.source"),
        format!("{encoded}.lock"),
    ]
}

pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

struct Pending<'a> {
    state: &'a State,
    names: [String; 3],
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        for name in &self.names {
            let _ = self.state.remove(name);
        }
    }
}

pub fn run(rex: &Rex, id: &str, command: &str) -> Result<()> {
    log_event("it2", &format!("run command_bytes={}", command.len()));
    let state = State::open()?;
    let files = names(id, &token()?);
    // Keep an exclusive lock across publication, terminal delivery, and reading.
    let _lock = state.create(&files[2])?;
    let pending = Pending {
        state: &state,
        names: files,
    };
    let cmd = state.quoted_path(&pending.names[0])?;
    let loader = state.quoted_path(&pending.names[1])?;
    let source = format!(" source {loader}");
    if source.len() >= 1024 {
        return Err(Error::runtime(
            "TMPDIR path is too long for safe terminal delivery",
        ));
    }
    // Only the POSIX shell reads the supplied command. The source loader uses
    // syntax shared by zsh, bash and fish, then replaces the interactive shell.
    state.publish(
        &pending.names[0],
        format!("/bin/rm -f -- {cmd} {loader} || exit 1\n{command}\n").as_bytes(),
    )?;
    state.publish(
        &pending.names[1],
        format!("exec /bin/sh {cmd}\n").as_bytes(),
    )?;
    rex.send(id, &source)?;
    rex.enter(id)?;
    let start = Instant::now();
    while state.exists(&pending.names[0])? {
        if start.elapsed() >= Duration::from_secs(10) {
            return Err(Error::runtime(
                "pane did not read its command within 10 seconds; command state removed",
            ));
        }
        thread::sleep(Duration::from_millis(25));
    }
    if !state.exists(&pending.names[2])? {
        return Err(Error::runtime("pane closed during command delivery"));
    }
    log_event("it2", "run delivered; teammate result=unknown");
    // Files are already removed by /bin/sh before the supplied command runs.
    drop(pending);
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
    let cleanup = State::open().and_then(|state| {
        let encoded = hex(id.as_bytes());
        for entry in fs::read_dir(&state.path).map_err(|_| state_error())? {
            let name = entry.map_err(|_| state_error())?.file_name();
            let Some(name) = name.to_str() else { continue };
            if name == format!("{encoded}.lock")
                || name
                    .strip_prefix(&format!("{encoded}-"))
                    .is_some_and(|tail| {
                        tail.strip_suffix(".cmd")
                            .or_else(|| tail.strip_suffix(".source"))
                            .is_some_and(|token| {
                                token.len() == 32 && token.bytes().all(|c| c.is_ascii_hexdigit())
                            })
                    })
            {
                state.remove(name)?;
            }
        }
        Ok(())
    });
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

    #[test]
    fn names_encode_every_byte() {
        let names = names("block:../x", "token");
        assert!(
            names
                .iter()
                .all(|n| !n.contains('/') && !n.starts_with('.'))
        );
        assert_ne!(
            self::names("block:a", "token"),
            self::names("block_a", "token")
        );
    }
}
