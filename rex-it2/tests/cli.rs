use std::fs::{self, DirBuilder};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture {
    root: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "rex-it2-tests-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        DirBuilder::new().mode(0o700).create(&root).unwrap();
        fs::create_dir(root.join("bin")).unwrap();
        fs::create_dir(root.join("tmp with 'quotes")).unwrap();
        fs::create_dir(root.join("home")).unwrap();
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rex"),
            root.join("bin/rex"),
        )
        .unwrap();
        fs::set_permissions(root.join("bin/rex"), fs::Permissions::from_mode(0o755)).unwrap();
        symlink(env!("CARGO_BIN_EXE_rex-it2"), root.join("it2")).unwrap();
        Self { root }
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(self.root.join("it2"));
        cmd.env_clear()
            .env("HOME", self.root.join("home"))
            .env("PATH", "/usr/bin:/bin")
            .env("TMPDIR", self.tmp())
            .env("REX_BLOCK", "block:leader")
            .env("ITERM_SESSION_ID", "rex:block:leader")
            .env("TERM_PROGRAM", "rex")
            .env("REX_BIN_DIR", self.root.join("bin"))
            .env("FIXTURE_LOG", self.root.join("argv"))
            .env("FIXTURE_SOURCE", self.root.join("source"))
            .stdin(Stdio::null());
        cmd
    }

    fn call(&self, args: &[&str]) -> Output {
        self.command().args(args).output().unwrap()
    }
    fn tmp(&self) -> PathBuf {
        self.root.join("tmp with 'quotes")
    }
    fn state(&self) -> PathBuf {
        // SAFETY: geteuid has no arguments or preconditions.
        self.tmp()
            .join(format!("rex-it2-{}", unsafe { libc::geteuid() }))
    }
    fn argv(&self) -> Vec<Vec<String>> {
        let b = fs::read(self.root.join("argv")).unwrap_or_default();
        b.split(|b| *b == 0)
            .fold(vec![vec![]], |mut calls, bytes| {
                if bytes.is_empty() {
                    if !calls.last().unwrap().is_empty() {
                        calls.push(vec![]);
                    }
                } else {
                    calls
                        .last_mut()
                        .unwrap()
                        .push(String::from_utf8(bytes.to_vec()).unwrap());
                }
                calls
            })
            .into_iter()
            .filter(|v| !v.is_empty())
            .collect()
    }
    fn assert_empty_state(&self) {
        if self.state().exists() {
            assert!(fs::read_dir(self.state()).unwrap().next().is_none());
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}
fn ok(out: Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn session_contract_uses_separate_rex_arguments() {
    let f = Fixture::new();
    assert!(ok(f.call(&["session", "list"])).contains("block:leader"));
    assert_eq!(
        ok(f.call(&["session", "split", "-s", "block:leader", "-v"])),
        "Created new pane: block:new\n"
    );
    ok(f.call(&["session", "split"]));
    ok(f.call(&["session", "send", "-s", "block:new", "\u{15}"]));
    ok(f.call(&["session", "close", "-f", "-s", "block:new"]));
    assert_eq!(
        f.argv(),
        vec![
            vec!["block", "ls", "-A", "-q", "--short=false"],
            vec![
                "split",
                "-b",
                "block:leader",
                "--split=right",
                "--focus=false",
                "--json"
            ],
            vec!["split", "--split=below", "--focus=false", "--json"],
            vec!["send", "-b", "block:new", "--", "\u{15}"],
            vec!["block", "close", "block:new"]
        ]
    );
    f.assert_empty_state();
}

#[test]
fn invalid_json_and_rex_errors_are_failures() {
    let f = Fixture::new();
    for json in [
        "not-json",
        "{}",
        r#"{"block_ids":[null]}"#,
        r#"{"block_ids":["bad\noutput"]}"#,
    ] {
        let out = f
            .command()
            .env("FIXTURE_SPLIT_JSON", json)
            .args(["session", "split"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
    }
    let out = f
        .command()
        .env("FIXTURE_FAIL", "split")
        .args(["session", "split"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("supplied-secret"));
    assert_eq!(f.call(&["session", "unknown"]).status.code(), Some(2));
}

#[test]
fn shell_delivery_preserves_quotes_and_hides_command() {
    let f = Fixture::new();
    let result = f.root.join("result with spaces");
    let escaped = result.to_str().unwrap().replace('\'', "'\\''");
    let command = format!(
        "printf '%s' 'supplied-secret and \"quotes\"' > '{escaped}' # {}",
        "x".repeat(4096)
    );
    let log = f.root.join("safe.log");
    ok(f.command()
        .env("FIXTURE_EXEC_SOURCE", "1")
        .env("REX_IT2_LOG", &log)
        .args(["session", "run", "-s", "block:new", &command])
        .output()
        .unwrap());
    assert_eq!(
        fs::read_to_string(result).unwrap(),
        "supplied-secret and \"quotes\""
    );
    let argv = fs::read_to_string(f.root.join("argv")).unwrap();
    let log = fs::read_to_string(log).unwrap();
    assert!(!argv.contains("supplied-secret"));
    assert!(!log.contains("supplied-secret"));
    assert!(log.contains("command_bytes="));
    assert!(log.contains("teammate result=unknown"));
    f.assert_empty_state();
}

#[test]
fn send_and_enter_errors_remove_private_state() {
    let f = Fixture::new();
    for step in ["send", "send-key"] {
        let out = f
            .command()
            .env("FIXTURE_FAIL", step)
            .args(["session", "run", "-s", "block:new", "supplied-secret"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(!String::from_utf8_lossy(&out.stderr).contains("supplied-secret"));
        f.assert_empty_state();
    }
}

#[test]
fn state_directory_symlink_and_wrong_permissions_are_rejected() {
    let f = Fixture::new();
    let other = f.root.join("other");
    fs::create_dir(&other).unwrap();
    symlink(&other, f.state()).unwrap();
    assert_eq!(
        f.call(&["session", "run", "-s", "block:new", "echo private"])
            .status
            .code(),
        Some(1)
    );
    assert!(fs::read_dir(&other).unwrap().next().is_none());
    fs::remove_file(f.state()).unwrap();
    fs::create_dir(f.state()).unwrap();
    fs::set_permissions(f.state(), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        f.call(&["session", "run", "-s", "block:new", "echo private"])
            .status
            .code(),
        Some(1)
    );
}

#[test]
fn command_state_symlink_is_not_followed() {
    let f = Fixture::new();
    DirBuilder::new().mode(0o700).create(f.state()).unwrap();
    let target = f.root.join("keep");
    fs::write(&target, "original").unwrap();
    // Hex encoding of the pane ID block:new.
    symlink(&target, f.state().join("626c6f636b3a6e6577.lock")).unwrap();
    assert_eq!(
        f.call(&["session", "run", "-s", "block:new", "echo private"])
            .status
            .code(),
        Some(1)
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), "original");
}

#[test]
fn close_removes_pending_files_even_if_rex_fails() {
    let f = Fixture::new();
    DirBuilder::new().mode(0o700).create(f.state()).unwrap();
    for suffix in ["cmd", "source"] {
        fs::write(
            f.state()
                .join(format!("626c6f636b3a6e6577-{}.{suffix}", "a".repeat(32))),
            "private",
        )
        .unwrap();
    }
    fs::write(f.state().join("626c6f636b3a6e6577.lock"), "private").unwrap();
    let out = f
        .command()
        .env("FIXTURE_FAIL", "block")
        .args(["session", "close", "-f", "-s", "block:new"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    f.assert_empty_state();
}

#[test]
fn unread_command_times_out_and_is_removed() {
    let f = Fixture::new();
    let start = std::time::Instant::now();
    let out = f.call(&["session", "run", "-s", "block:new", "supplied-secret"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(start.elapsed() >= std::time::Duration::from_secs(10));
    assert!(String::from_utf8_lossy(&out.stderr).contains("within 10 seconds"));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("supplied-secret"));
    f.assert_empty_state();
}

#[test]
fn close_before_read_removes_private_files() {
    use std::time::{Duration, Instant};
    let f = Fixture::new();
    let mut child = f
        .command()
        .args(["session", "run", "-s", "block:new", "supplied-secret"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !f.root.join("source").exists() && start.elapsed() < Duration::from_secs(2) {
        // Rex has not read the loader. Wait until both files have been published.
        if f.state().exists()
            && fs::read_dir(f.state())
                .unwrap()
                .filter_map(|e| e.ok())
                .any(|e| e.path().extension().is_some_and(|s| s == "source"))
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(start.elapsed() < Duration::from_secs(2));
    for entry in fs::read_dir(f.state()).unwrap() {
        assert_eq!(
            fs::metadata(entry.unwrap().path())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
    ok(f.call(&["session", "close", "-f", "-s", "block:new"]));
    assert!(!child.wait().unwrap().success());
    f.assert_empty_state();
}

#[test]
fn outside_rex_never_launches_rex_or_another_it2() {
    let f = Fixture::new();
    fs::write(
        f.root.join("bin/it2"),
        "#!/bin/sh\nprintf called > \"$HOME/other-it2-called\"\n",
    )
    .unwrap();
    fs::set_permissions(f.root.join("bin/it2"), fs::Permissions::from_mode(0o755)).unwrap();
    for value in [None, Some(""), Some("iterm2:other")] {
        let mut cmd = f.command();
        cmd.env("PATH", f.root.join("bin"));
        match value {
            Some(v) => {
                cmd.env("ITERM_SESSION_ID", v);
            }
            None => {
                cmd.env_remove("ITERM_SESSION_ID");
            }
        }
        let out = cmd.args(["session", "list"]).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("only in Rex"));
    }
    assert!(f.argv().is_empty());
    assert!(!f.root.join("home/other-it2-called").exists());
}

#[test]
fn missing_rex_and_spawn_error_do_not_succeed() {
    let f = Fixture::new();
    fs::remove_file(f.root.join("bin/rex")).unwrap();
    let out = f
        .command()
        .env("PATH", "")
        .args(["session", "list"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    fs::write(f.root.join("bin/rex"), "#!/missing-interpreter\n").unwrap();
    fs::set_permissions(f.root.join("bin/rex"), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(f.call(&["session", "list"]).status.code(), Some(1));
}
