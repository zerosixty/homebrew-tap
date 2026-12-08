use std::fs::{self, DirBuilder};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

mod common;
use common::{compiled_fixture, compiled_no_markers_fixture};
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
        fs::copy(compiled_fixture(), root.join("bin/rex")).unwrap();
        fs::set_permissions(root.join("bin/rex"), fs::Permissions::from_mode(0o755)).unwrap();
        symlink(env!("CARGO_BIN_EXE_rex-it2"), root.join("it2")).unwrap();
        Self { root }
    }

    fn command(&self) -> Command {
        self.base(&self.root.join("it2"))
    }

    fn base(&self, program: &Path) -> Command {
        let mut cmd = Command::new(program);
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
    fn launcher(&self) -> Command {
        let dir = self.root.join("Claude with spaces");
        if !dir.exists() {
            fs::create_dir(&dir).unwrap();
            fs::copy(compiled_fixture(), dir.join("claude")).unwrap();
            fs::set_permissions(dir.join("claude"), fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut cmd = self.base(Path::new(env!("CARGO_BIN_EXE_rex-it2")));
        cmd.env(
            "PATH",
            std::env::join_paths([
                self.root.join("bin"),
                dir,
                PathBuf::from("/usr/bin"),
                PathBuf::from("/bin"),
            ])
            .unwrap(),
        )
        .env("CLAUDE_FIXTURE_LOG", self.root.join("claude-argv"))
        .env("CLAUDE_FIXTURE_ENV", self.root.join("claude-env"))
        .env("UNRELATED", "unchanged 'value' with spaces");
        cmd
    }

    fn doctor(&self) -> Command {
        let mut cmd = self.launcher();
        let shell = self.root.join("login shell");
        fs::copy(compiled_fixture(), &shell).unwrap();
        fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();
        if !self.root.join("bin/it2").exists() {
            symlink(env!("CARGO_BIN_EXE_rex-it2"), self.root.join("bin/it2")).unwrap();
        }
        fs::create_dir_all(self.root.join("home/.claude")).unwrap();
        fs::write(
            self.root.join("home/.claude/settings.json"),
            r#"{"teammateMode":"iterm2"}"#,
        )
        .unwrap();
        cmd.env("SHELL", shell)
            .env("FIXTURE_LOGIN_PATH", self.root.join("bin"))
            .arg("doctor");
        cmd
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
    if !out.status.success() {
        eprintln!("STDOUT: {}", String::from_utf8_lossy(&out.stdout));
        eprintln!("STDERR: {}", String::from_utf8_lossy(&out.stderr));
    }
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn nul_fields(path: &Path) -> Vec<Vec<u8>> {
    let mut fields: Vec<_> = fs::read(path)
        .unwrap()
        .split(|b| *b == 0)
        .map(|s| s.to_vec())
        .collect();
    assert_eq!(fields.pop(), Some(vec![]));
    fields
}

#[test]
fn doctor_reports_verified_facts_and_parent_shell_warning() {
    let f = Fixture::new();
    let out = ok(f.doctor().output().unwrap());
    assert!(!out.contains("FAIL"));
    assert!(out.contains("OK login it2: resolves to this package"));
    assert!(out.contains("OK Claude CLI version: fixture Claude"));
    assert!(out.contains("markers are present; runtime compatibility still needs e2e"));
    assert!(out.contains("WARN init: parent shell function is unverified"));
}

#[test]
fn doctor_rejects_foreign_login_it2() {
    let f = Fixture::new();
    let mut cmd = f.doctor();
    let foreign = f.root.join("foreign login path");
    fs::create_dir(&foreign).unwrap();
    fs::copy(compiled_fixture(), foreign.join("it2")).unwrap();
    fs::set_permissions(foreign.join("it2"), fs::Permissions::from_mode(0o755)).unwrap();
    let out = cmd.env("FIXTURE_LOGIN_PATH", foreign).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stdout)
            .contains("FAIL login it2: another command shadows this package")
    );
}

#[test]
fn doctor_marks_missing_markers_and_unknown_settings_as_warnings() {
    let f = Fixture::new();
    for settings in [
        r#"{"teammateMode":"tmux"}"#,
        r#"{"teammateMode":"in-process"}"#,
        "{bad",
        "{}",
    ] {
        let mut cmd = f.doctor();
        fs::write(f.root.join("home/.claude/settings.json"), settings).unwrap();
        // Replace claude binary with a minimal one that supports --version
        // but doesn't contain marker strings.
        fs::copy(
            compiled_no_markers_fixture(),
            f.root.join("Claude with spaces/claude"),
        )
        .unwrap();
        let out = ok(cmd.output().unwrap());
        assert!(!out.contains("FAIL"));
        assert!(out.contains("WARN Claude backend: expected markers are missing"));
        assert!(out.contains("WARN teammateMode:"));
    }
}

#[test]
fn doctor_reports_missing_rex_environment_as_failure() {
    let f = Fixture::new();
    let out = f.doctor().env_remove("REX_BLOCK").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("FAIL Rex environment:"));
}

#[test]
fn launcher_preserves_args_env_and_exec_exit_status() {
    let f = Fixture::new();
    let log = f.root.join("launcher.log");
    let out = f
        .launcher()
        .env("TERM_PROGRAM", "personal-terminal-value")
        .env("REX_IT2_LOG", &log)
        .env("CLAUDE_FIXTURE_EXIT", "23")
        .args(["claude", "--print", "prompt with 'quotes'"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(23));
    assert_eq!(
        nul_fields(&f.root.join("claude-argv")),
        [
            b"--teammate-mode".to_vec(),
            b"iterm2".to_vec(),
            b"--print".to_vec(),
            b"prompt with 'quotes'".to_vec()
        ]
    );
    assert_eq!(
        nul_fields(&f.root.join("claude-env")),
        [
            b"personal-terminal-value".to_vec(),
            b"rex:block:leader".to_vec(),
            b"unchanged 'value' with spaces".to_vec()
        ]
    );
    let log = fs::read_to_string(log).unwrap();
    assert!(log.contains("handoff result=unknown"));
    assert!(!log.contains("exit=0") && !log.contains("prompt with"));
}

#[test]
fn launcher_respects_user_modes_and_outside_rex_environment() {
    let f = Fixture::new();
    for args in [
        vec!["--teammate-mode", "in-process", "--print", "prompt"],
        vec!["--teammate-mode=tmux", "--print", "prompt"],
    ] {
        let mut cmd = f.launcher();
        cmd.arg("claude").args(&args);
        ok(cmd.output().unwrap());
        assert_eq!(
            nul_fields(&f.root.join("claude-argv")),
            args.iter()
                .map(|a| a.as_bytes().to_vec())
                .collect::<Vec<_>>()
        );
    }
    for value in [None, Some("")] {
        let mut cmd = f.launcher();
        match value {
            Some(v) => {
                cmd.env("REX_BLOCK", v);
            }
            None => {
                cmd.env_remove("REX_BLOCK");
            }
        }
        ok(cmd
            .env("ITERM_SESSION_ID", "original:session")
            .env("TERM_PROGRAM", "original-terminal")
            .args(["claude", "--print", "original prompt"])
            .output()
            .unwrap());
        assert_eq!(
            nul_fields(&f.root.join("claude-argv")),
            [b"--print".to_vec(), b"original prompt".to_vec()]
        );
        let environment = nul_fields(&f.root.join("claude-env"));
        assert_eq!(environment[0], b"original-terminal");
        assert_eq!(environment[1], b"original:session");
    }
}

#[test]
fn launcher_skips_self_links_and_preserves_non_utf8_arguments() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let f = Fixture::new();
    symlink(env!("CARGO_BIN_EXE_rex-it2"), f.root.join("bin/claude")).unwrap();
    let arg = OsString::from_vec(vec![b'x', 0xff, b'y']);
    ok(f.launcher().arg("claude").arg(&arg).output().unwrap());
    assert_eq!(
        nul_fields(&f.root.join("claude-argv"))[2],
        [b'x', 0xff, b'y']
    );
    fs::remove_file(f.root.join("bin/claude")).unwrap();
    fs::hard_link(env!("CARGO_BIN_EXE_rex-it2"), f.root.join("bin/claude")).unwrap();
    ok(f.launcher().args(["claude", "prompt"]).output().unwrap());
}

#[test]
fn launcher_reports_exec_error_without_faking_success() {
    let f = Fixture::new();
    let mut cmd = f.launcher();
    fs::write(f.root.join("bin/claude"), "#!/missing-interpreter\n").unwrap();
    fs::set_permissions(f.root.join("bin/claude"), fs::Permissions::from_mode(0o755)).unwrap();
    let log = f.root.join("exec-error.log");
    let out = cmd
        .env("REX_IT2_LOG", &log)
        .args(["claude", "supplied-secret"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("supplied-secret"));
    let log = fs::read_to_string(log).unwrap();
    assert!(log.contains("handoff result=unknown") && log.contains("exec failed"));
    assert!(!log.contains("exit=0") && !log.contains("supplied-secret"));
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
fn close_of_a_pane_that_already_closed_succeeds() {
    let f = Fixture::new();
    let close = |id: &str| {
        f.command()
            .env("FIXTURE_CLOSE_NOT_FOUND", "1")
            .args(["session", "close", "-f", "-s", id])
            .output()
            .unwrap()
    };
    // block:new is not in the fixture's block list, so it is already gone.
    ok(close("block:new"));
    // block:other is still listed, so a failed close stays a failure.
    assert_eq!(close("block:other").status.code(), Some(1));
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
fn source_loader_runs_posix_command_from_zsh_and_bash() {
    let f = Fixture::new();
    for shell in ["/bin/zsh", "/bin/bash"] {
        let result = f.root.join("posix-result");
        let escaped = result.to_str().unwrap().replace('\'', "'\\''");
        let command = format!("value='POSIX value'; printf '%s' \"$value\" > '{escaped}'");
        ok(f.command()
            .env("FIXTURE_EXEC_SOURCE", "1")
            .env("FIXTURE_SOURCE_SHELL", shell)
            .args(["session", "run", "-s", "block:new", &command])
            .output()
            .unwrap());
        assert_eq!(fs::read_to_string(result).unwrap(), "POSIX value");
        f.assert_empty_state();
    }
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
