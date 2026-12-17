use std::fs::{self, DirBuilder};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// Compiles the fixture Rex CLI once per run into Cargo's test scratch
/// directory. The stable name keeps old builds from piling up.
fn fixture_rex() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let output = dir.join("fixture-rex");
        let staged = dir.join(format!("fixture-rex-{}", std::process::id()));
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rex.rs");
        let status = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .args(["--edition=2024", "-o"])
            .arg(&staged)
            .arg(source)
            .status()
            .unwrap();
        assert!(status.success(), "fixture compilation failed");
        fs::rename(&staged, &output).unwrap();
        output
    })
}

struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "rex-claude-teams-tests-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        DirBuilder::new().mode(0o700).create(&root).unwrap();
        fs::create_dir(root.join("bin")).unwrap();
        fs::create_dir(root.join("tmp with 'quotes")).unwrap();
        fs::copy(fixture_rex(), root.join("bin/rex")).unwrap();
        fs::set_permissions(root.join("bin/rex"), fs::Permissions::from_mode(0o755)).unwrap();
        Self { root }
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_it2"));
        cmd.env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("TMPDIR", self.tmp())
            .env("REX_BLOCK", "block:leader")
            .env("TERM_PROGRAM", "rex")
            .env("REX_BIN_DIR", self.root.join("bin"))
            .env("FIXTURE_LOG", self.root.join("argv"))
            .stdin(Stdio::null());
        cmd
    }

    fn call(&self, args: &[&str]) -> Output {
        self.command().args(args).output().unwrap()
    }

    fn tmp(&self) -> PathBuf {
        self.root.join("tmp with 'quotes")
    }

    /// The shim's command file for a pane: rex-claude-teams-<hex of the ID>.sh.
    fn command_file(&self, id: &str) -> PathBuf {
        let hex: String = id.bytes().map(|b| format!("{b:02x}")).collect();
        self.tmp().join(format!("rex-claude-teams-{hex}.sh"))
    }

    /// The recorded Rex calls, one argument list per call.
    fn argv(&self) -> Vec<Vec<String>> {
        let bytes = fs::read(self.root.join("argv")).unwrap_or_default();
        let mut calls = vec![vec![]];
        for field in bytes.split(|b| *b == 0) {
            if !field.is_empty() {
                calls
                    .last_mut()
                    .unwrap()
                    .push(String::from_utf8(field.to_vec()).unwrap());
            } else if !calls.last().unwrap().is_empty() {
                calls.push(vec![]);
            }
        }
        calls.retain(|call| !call.is_empty());
        calls
    }

    /// TMPDIR holds only what the shim creates, so it must end up empty.
    fn assert_empty_tmpdir(&self) {
        let left: Vec<_> = fs::read_dir(self.tmp())
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert!(left.is_empty(), "files left in TMPDIR: {left:?}");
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
            vec![
                "split",
                "-b",
                "block:leader",
                "--split=below",
                "--focus=false",
                "--json"
            ],
            vec!["send", "-b", "block:new", "--", "\u{15}"],
            vec!["block", "close", "block:new"]
        ]
    );
    f.assert_empty_tmpdir();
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
    // Rex never receives the command, so its error message is shown as is.
    assert!(String::from_utf8_lossy(&out.stderr).contains("fixture failure"));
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
        .env("REX_CLAUDE_TEAMS_LOG", &log)
        .args(["session", "run", "-s", "block:new", &command])
        .output()
        .unwrap());
    assert_eq!(
        fs::read_to_string(result).unwrap(),
        "supplied-secret and \"quotes\""
    );
    // One Rex call types the line and its Enter. It names only the command file.
    let file = f.command_file("block:new");
    let quoted = file.to_str().unwrap().replace('\'', "'\\''");
    let line = format!(" exec /bin/sh '{quoted}'\r");
    assert_eq!(f.argv(), vec![vec!["send", "-b", "block:new", "--", &line]]);
    let log = fs::read_to_string(log).unwrap();
    assert!(!log.contains("supplied-secret"));
    assert!(log.contains("command_bytes="));
    assert!(log.contains("teammate result=unknown"));
    f.assert_empty_tmpdir();
}

#[test]
fn send_error_removes_private_state() {
    let f = Fixture::new();
    let out = f
        .command()
        .env("FIXTURE_FAIL", "send")
        .args(["session", "run", "-s", "block:new", "supplied-secret"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("supplied-secret"));
    f.assert_empty_tmpdir();
}

#[test]
fn existing_command_file_or_symlink_is_not_followed() {
    let f = Fixture::new();
    let target = f.root.join("keep");
    fs::write(&target, "original").unwrap();
    symlink(&target, f.command_file("block:new")).unwrap();
    assert_eq!(
        f.call(&["session", "run", "-s", "block:new", "echo private"])
            .status
            .code(),
        Some(1)
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), "original");
    assert!(f.argv().is_empty());
}
#[test]
fn close_removes_a_left_command_file_even_if_rex_fails() {
    let f = Fixture::new();
    fs::write(f.command_file("block:new"), "private").unwrap();
    let out = f
        .command()
        .env("FIXTURE_FAIL", "block")
        .args(["session", "close", "-f", "-s", "block:new"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    f.assert_empty_tmpdir();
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
    let out = f
        .command()
        .env("REX_CLAUDE_TEAMS_TEST_READ_TIMEOUT_MS", "300")
        .args(["session", "run", "-s", "block:new", "supplied-secret"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("did not read its command"));
    assert!(!stderr.contains("supplied-secret"));
    f.assert_empty_tmpdir();
}
#[test]
fn outside_rex_never_launches_rex_or_another_it2() {
    let f = Fixture::new();
    fs::write(
        f.root.join("bin/it2"),
        "#!/bin/sh\nprintf called > \"$0.called\"\n",
    )
    .unwrap();
    fs::set_permissions(f.root.join("bin/it2"), fs::Permissions::from_mode(0o755)).unwrap();
    for value in [None, Some(""), Some("-bad")] {
        let mut cmd = f.command();
        cmd.env("PATH", f.root.join("bin"));
        match value {
            Some(v) => cmd.env("REX_BLOCK", v),
            None => cmd.env_remove("REX_BLOCK"),
        };
        let out = cmd.args(["session", "list"]).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("only inside Rex"));
    }
    assert!(f.argv().is_empty());
    assert!(!f.root.join("bin/it2.called").exists());
}

#[test]
fn split_without_a_rex_pane_id_uses_the_leader_pane() {
    let f = Fixture::new();
    // A fixed ITERM_SESSION_ID such as "rex:x" makes Claude pass -s x.
    ok(f.call(&["session", "split", "-v", "-s", "x"]));
    ok(f.call(&["session", "split", "-v"]));
    let leader = vec![
        "split",
        "-b",
        "block:leader",
        "--split=right",
        "--focus=false",
        "--json",
    ];
    assert_eq!(f.argv(), vec![leader.clone(), leader]);
}

fn init(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_it2"))
        .env_clear()
        .env("HOME", home)
        .arg("init")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn settings(home: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(home.join(".claude/settings.json")).unwrap()).unwrap()
}

#[test]
fn init_yes_creates_settings_and_is_idempotent() {
    let f = Fixture::new();
    let home = f.root.join("home");
    assert!(ok(init(&home, &["--yes"])).contains(
        "set teammateMode, env.CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS and env.ITERM_SESSION_ID"
    ));
    let first = fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    let value = settings(&home);
    assert_eq!(value["teammateMode"], "iterm2");
    assert_eq!(value["env"]["ITERM_SESSION_ID"], "rex");
    assert_eq!(value["env"]["CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS"], "1");
    assert!(ok(init(&home, &[])).contains("already has"));
    assert_eq!(
        fs::read_to_string(home.join(".claude/settings.json")).unwrap(),
        first
    );
}

#[test]
fn rex_claude_teams_symlink_runs_init() {
    let f = Fixture::new();
    let home = f.root.join("home");
    let name = f.root.join("bin/rex-claude-teams");
    symlink(env!("CARGO_BIN_EXE_it2"), &name).unwrap();
    let out = Command::new(&name)
        .env_clear()
        .env("HOME", &home)
        .args(["init", "--yes"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(ok(out).contains("set teammateMode"));
    assert_eq!(settings(&home)["teammateMode"], "iterm2");
}

#[test]
fn init_without_a_terminal_does_not_turn_agent_teams_on() {
    let f = Fixture::new();
    let home = f.root.join("home");
    let out = ok(init(&home, &[]));
    assert!(out.contains("set teammateMode and env.ITERM_SESSION_ID"));
    assert!(out.contains("Run rex-claude-teams init in a terminal"));
    assert!(
        settings(&home)["env"]
            .get("CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS")
            .is_none()
    );
    // A second run changes nothing and still says why teammates will not open.
    assert!(ok(init(&home, &[])).contains("Agent teams are off"));
    fs::write(
        home.join(".claude/settings.json"),
        r#"{"env":{"CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS":"0"}}"#,
    )
    .unwrap();
    ok(init(&home, &[]));
    assert_eq!(
        settings(&home)["env"]["CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS"],
        "0"
    );
    ok(init(&home, &["--yes"]));
    assert_eq!(
        settings(&home)["env"]["CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS"],
        "1"
    );
}

#[test]
fn init_keeps_other_settings_order_and_an_existing_session_id() {
    let f = Fixture::new();
    let home = f.root.join("home");
    fs::create_dir_all(home.join(".claude")).unwrap();
    let path = home.join(".claude/settings.json");
    fs::write(
        &path,
        r#"{"zeta":1,"teammateMode":"tmux","env":{"B":"2","ITERM_SESSION_ID":"mine"},"alpha":[true]}"#,
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    assert!(
        ok(init(&home, &["--yes"]))
            .contains("set teammateMode and env.CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS\n")
    );
    let text = fs::read_to_string(&path).unwrap();
    let keys: Vec<_> = ["zeta", "teammateMode", "env", "alpha"]
        .iter()
        .map(|k| text.find(&format!("\"{k}\"")).unwrap())
        .collect();
    assert!(keys.windows(2).all(|w| w[0] < w[1]), "{text}");
    let value = settings(&home);
    assert_eq!(value["teammateMode"], "iterm2");
    assert_eq!(value["env"]["ITERM_SESSION_ID"], "mine");
    assert_eq!(value["env"]["B"], "2");
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o640
    );
}

#[test]
fn init_writes_through_a_symlink_and_refuses_invalid_json() {
    let f = Fixture::new();
    let home = f.root.join("home");
    fs::create_dir_all(home.join(".claude")).unwrap();
    let real = f.root.join("dotfiles-settings.json");
    fs::write(&real, "{}").unwrap();
    symlink(&real, home.join(".claude/settings.json")).unwrap();
    ok(init(&home, &["--yes"]));
    assert!(
        fs::symlink_metadata(home.join(".claude/settings.json"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(
        fs::read_to_string(&real)
            .unwrap()
            .contains("ITERM_SESSION_ID")
    );
    for bad in ["{bad", "[1]", r#"{"env":"x"}"#] {
        fs::write(&real, bad).unwrap();
        assert_eq!(init(&home, &["--yes"]).status.code(), Some(1));
        assert_eq!(fs::read_to_string(&real).unwrap(), bad);
    }
    let left: Vec<_> = fs::read_dir(&f.root)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert!(!left.iter().any(|n| {
        n.to_string_lossy()
            .contains(".settings.json.rex-claude-teams-")
    }));
}

#[test]
fn version_works_anywhere() {
    let f = Fixture::new();
    for args in [&["--version"][..], &["app", "version"]] {
        let out = f
            .command()
            .env_remove("REX_BLOCK")
            .args(args)
            .output()
            .unwrap();
        assert!(ok(out).starts_with("rex-claude-teams "));
    }
}

#[test]
fn teammate_gets_the_leader_terminal_program() {
    let f = Fixture::new();
    let result = f.root.join("terminal");
    let escaped = result.to_str().unwrap().replace('\'', "'\\''");
    let command = format!("printf '%s' \"$TERM_PROGRAM\" > '{escaped}'");
    for (leader, expected) in [
        (Some("leader terminal"), "leader terminal"),
        (None, "pane-default"),
    ] {
        let mut cmd = f.command();
        cmd.env("FIXTURE_EXEC_SOURCE", "1");
        match leader {
            Some(value) => cmd.env("TERM_PROGRAM", value),
            None => cmd.env_remove("TERM_PROGRAM"),
        };
        ok(cmd
            .args(["session", "run", "-s", "block:new", &command])
            .output()
            .unwrap());
        assert_eq!(fs::read_to_string(&result).unwrap(), expected);
        f.assert_empty_tmpdir();
    }
}

#[test]
fn typed_line_runs_posix_command_from_zsh_and_bash() {
    let f = Fixture::new();
    // Linux systems often lack zsh; run the shells that exist.
    for shell in ["/bin/zsh", "/bin/bash"]
        .into_iter()
        .filter(|s| Path::new(s).exists())
    {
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
        f.assert_empty_tmpdir();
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
