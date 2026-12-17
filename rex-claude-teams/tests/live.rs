//! Live end-to-end test of rex-claude-teams in Rex. A plain `cargo test` skips it. Run it from
//! any Rex pane on a machine where rex-claude-teams's `it2` is installed:
//!
//! ```text
//! cargo test --test live -- --ignored --nocapture
//! ```
//!
//! It opens a background tab in the current Rex session and starts plain Claude
//! there with only the settings that `rex-claude-teams init` writes and no shell setup, with
//! a fixed task that starts two named teammates. It needs no input. The
//! checks read files and Rex state, never Claude's screen: the team config, the
//! Rex layout, the leader's transcript, the REX_CLAUDE_TEAMS_LOG event log, and the
//! shim's private files in TMPDIR. On failure the tab stays open for inspection.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Check = Result<(), String>;

const EPS: f64 = 1e-6;
/// Some users start Claude with their own TERM_PROGRAM. Teammates must get it too.
const LEADER_TERMINAL: &str = "rex-claude-teams-e2e";
const SECOND: Duration = Duration::from_secs(1);
const POLL: Duration = Duration::from_millis(100);

struct Run {
    dir: PathBuf,
    log: File,
    start: Instant,
    checks: Vec<(String, bool)>,
}

impl Run {
    fn new() -> Self {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("live-e2e")
            .join(format!("{}-{}", now_ms() / 1000, random_hex(3)));
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .unwrap();
        let log = File::create(dir.join("live.log")).unwrap();
        Self {
            dir,
            log,
            start: Instant::now(),
            checks: Vec::new(),
        }
    }

    fn log(&mut self, message: impl AsRef<str>) {
        let line = format!(
            "{:6.1}s {}",
            self.start.elapsed().as_secs_f64(),
            message.as_ref()
        );
        println!("{line}");
        let _ = writeln!(self.log, "{line}");
    }

    fn check(&mut self, name: &str, ok: bool, detail: impl AsRef<str>) -> Check {
        let detail = detail.as_ref();
        let separator = if detail.is_empty() { "" } else { ": " };
        self.checks.push((name.to_owned(), ok));
        self.log(format!(
            "{} {name}{separator}{detail}",
            if ok { "OK  " } else { "FAIL" }
        ));
        if ok { Ok(()) } else { Err(name.to_owned()) }
    }
}

#[derive(Default)]
struct Tab {
    rex: Option<PathBuf>,
    window: Option<String>,
    blocks: Vec<(String, String)>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0; bytes];
    File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf))
        .unwrap();
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn quote(path: &Path) -> String {
    format!("'{}'", path.to_str().unwrap().replace('\'', "'\\''"))
}

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").expect("HOME is set"))
}

fn executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn which(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|path| executable(path))
}

/// The same search order as the shim uses.
fn find_rex() -> Option<PathBuf> {
    let bundled = "Library/Application Support/com.superlogical.rex/RexServer/Versions/Current/Rex Server.app/Contents/MacOS/rex";
    env::var_os("REX_BIN_DIR")
        .map(|dir| PathBuf::from(dir).join("rex"))
        .filter(|path| executable(path))
        .or_else(|| which("rex"))
        .or_else(|| Some(home().join(bundled)).filter(|path| executable(path)))
}

fn read_dir_paths(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect()
}

fn sh_env(
    program: impl AsRef<OsStr>,
    args: &[&str],
    vars: &[(&str, &str)],
) -> Result<String, String> {
    let program = program.as_ref();
    let name = Path::new(program)
        .file_name()
        .unwrap_or(program)
        .to_string_lossy();
    let out = Command::new(program)
        .args(args)
        .envs(vars.iter().copied())
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot start {name}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "{name} {} failed ({}): {}",
            args.first().unwrap_or(&""),
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn sh(program: impl AsRef<OsStr>, args: &[&str]) -> Result<String, String> {
    sh_env(program, args, &[])
}

fn version(program: &Path) -> String {
    sh(program, &["--version"]).map_or_else(|e| e, |out| out.trim().to_owned())
}

fn wait_for<T>(
    what: &str,
    timeout: Duration,
    interval: Duration,
    mut probe: impl FnMut() -> Option<T>,
) -> Result<T, String> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(value) = probe() {
            return Ok(value);
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "timed out after {}s waiting for {what}",
                timeout.as_secs()
            ));
        }
        sleep(interval);
    }
}

/// Parses the UTC timestamps in Claude's transcripts, such as
/// 2026-12-08T14:45:13.860Z, into Unix milliseconds.
fn iso_ms(value: &str) -> Option<i64> {
    let (date, time) = value.strip_suffix('Z')?.split_once('T')?;
    let date: Vec<i64> = date
        .split('-')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let (clock, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let clock: Vec<i64> = clock
        .split(':')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let (&[year, month, day], &[hour, minute, second]) = (date.as_slice(), clock.as_slice()) else {
        return None;
    };
    let millis: i64 = format!("{fraction:0<3}").get(..3)?.parse().ok()?;
    // Days since 1970-01-01 in the proleptic Gregorian calendar.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000 + millis)
}

fn teammate_prompt(token: &Path, terminal: &Path) -> String {
    let (path, terminal) = (quote(token), quote(terminal));
    format!(
        "Run exactly this one Bash command: pwd && printenv TERM_PROGRAM > {terminal} && \
         uuidgen > {path} && cat {path} . \
         Then send one message to team-lead with SendMessage that contains the pwd output \
         and the token that the command printed. Then stop and wait. Do nothing else."
    )
}

fn leader_prompt(a: &str, b: &str, dir: &Path) -> String {
    let prompt = |name: &str| {
        teammate_prompt(
            &dir.join(format!("{name}.token")),
            &dir.join(format!("{name}.term")),
        )
    };
    format!(
        "This is an automated end-to-end test of teammate panes. Follow these steps exactly \
         and do nothing else. Do not read or edit files and do not run commands yourself.\n\
         1. Spawn teammate \"{a}\" with the Agent tool: name \"{a}\", subagent_type \
         \"general-purpose\", description \"e2e teammate\", prompt: \"{pa}\"\n\
         2. Only after that Agent call has returned, spawn teammate \"{b}\" the same way: \
         name \"{b}\", subagent_type \"general-purpose\", description \"e2e teammate\", \
         prompt: \"{pb}\"\n\
         3. Then end your turn immediately. Do not sleep, poll or check on the teammates.\n\
         4. When messages from both {a} and {b} have arrived, shut both teammates down, \
         then end your turn.",
        pa = prompt(a),
        pb = prompt(b),
    )
}

/// The team whose config lists both teammates with Rex pane IDs.
fn find_team(since_ms: i64, names: [&str; 2]) -> Option<(String, BTreeMap<String, Value>)> {
    for dir in read_dir_paths(&home().join(".claude/teams")) {
        let config = dir.join("config.json");
        let Ok(modified) = fs::metadata(&config).and_then(|m| m.modified()) else {
            continue;
        };
        let modified = modified.duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
        let Ok(value) = serde_json::from_slice::<Value>(&fs::read(&config).unwrap_or_default())
        else {
            continue;
        };
        let members: BTreeMap<String, Value> = value["members"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| Some((m["name"].as_str()?.to_owned(), m.clone())))
            .collect();
        let ready = names.iter().all(|name| {
            members
                .get(*name)
                .and_then(|m| m["tmuxPaneId"].as_str())
                .is_some_and(|id| id.starts_with("block:"))
        });
        if modified >= since_ms - 5000 && ready {
            return Some((dir.file_name()?.to_string_lossy().into_owned(), members));
        }
    }
    None
}

fn message_text(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// The earliest time each teammate's token reached the leader, read from the
/// leader's session transcript. The inbox file is emptied once the leader reads
/// it, so it can miss a message. The transcript keeps each one with its time.
fn token_arrivals(team: &str, tokens: &BTreeMap<String, String>) -> BTreeMap<String, i64> {
    let session = team.strip_prefix("session-").unwrap_or(team);
    let mut found = BTreeMap::new();
    for project in read_dir_paths(&home().join(".claude/projects")) {
        for path in read_dir_paths(&project) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if !name.starts_with(session) || !name.ends_with(".jsonl") {
                continue;
            }
            let text = String::from_utf8_lossy(&fs::read(&path).unwrap_or_default()).into_owned();
            for entry in text
                .lines()
                .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            {
                let Some(at) = entry["timestamp"].as_str().and_then(iso_ms) else {
                    continue;
                };
                if entry["type"].as_str() != Some("user") {
                    continue;
                }
                let body = message_text(&entry["message"]["content"]).to_lowercase();
                for (teammate, token) in tokens {
                    let sender = format!("teammate_id=\"{}\"", teammate.to_lowercase());
                    if body.contains(&sender) && body.contains(&token.to_lowercase()) {
                        let earliest = found.entry(teammate.clone()).or_insert(at);
                        *earliest = (*earliest).min(at);
                    }
                }
            }
        }
    }
    found
}

/// Rects ([x, y, w, h]) of the layout leaves in the window that holds block.
fn leaf_rects(session: &Value, block: &str) -> BTreeMap<String, Vec<f64>> {
    fn walk(node: &Value, out: &mut BTreeMap<String, Vec<f64>>) {
        match node {
            Value::Object(map) => {
                if let (Some(Value::String(id)), Some(Value::Array(rect))) =
                    (map.get("block_id"), map.get("rect"))
                {
                    out.insert(id.clone(), rect.iter().filter_map(Value::as_f64).collect());
                }
                map.values().for_each(|value| walk(value, out));
            }
            Value::Array(items) => items.iter().for_each(|value| walk(value, out)),
            _ => (),
        }
    }
    for window in session["windows"].as_array().into_iter().flatten() {
        let mut leaves = BTreeMap::new();
        walk(&window["layers"], &mut leaves);
        if leaves.contains_key(block) {
            return leaves;
        }
    }
    BTreeMap::new()
}

fn scenario(run: &mut Run, tab: &mut Tab) -> Check {
    run.log(format!("work dir: {}", run.dir.display()));
    let rex_block = env::var("REX_BLOCK").unwrap_or_default();
    run.check(
        "running inside Rex",
        rex_block.starts_with("block:"),
        "REX_BLOCK is set",
    )?;
    let rex = find_rex().ok_or("rex CLI not found; set REX_BIN_DIR or add rex to PATH")?;
    tab.rex = Some(rex.clone());
    // To test a build before installing it, set REX_CLAUDE_TEAMS_E2E_IT2 to its path.
    // The test tab then gets a SHELL that makes Claude find that it2.
    let under_test = env::var("REX_CLAUDE_TEAMS_E2E_IT2").ok();
    let login_it2 = match &under_test {
        Some(path) => path.clone(),
        None => {
            // Claude looks for it2 the same way.
            let shell = env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
            let login = sh(&shell, &["-lc", "command -v it2"]).unwrap_or_default();
            login
                .lines()
                .map(str::trim)
                .rfind(|l| !l.is_empty())
                .unwrap_or("")
                .to_owned()
        }
    };
    let it2_version = if login_it2.is_empty() {
        "it2 not found".to_owned()
    } else {
        version(Path::new(&login_it2))
    };
    run.check(
        "it2 under test is rex-claude-teams",
        it2_version.starts_with("rex-claude-teams "),
        format!("{login_it2}: {it2_version}"),
    )?;
    // Claude gets exactly the settings that rex-claude-teams init writes, from a scratch HOME.
    let init_home = run.dir.join("home");
    sh_env(
        &login_it2,
        &["init", "--yes"],
        &[("HOME", init_home.to_str().unwrap())],
    )?;
    let settings = init_home.join(".claude/settings.json");
    run.log(format!(
        "rex-claude-teams init wrote: {}",
        fs::read_to_string(&settings)
            .unwrap_or_default()
            .split_whitespace()
            .collect::<String>()
    ));
    let shell_setting = match &under_test {
        Some(path) => {
            let script = run.dir.join("login-shell");
            fs::write(
                &script,
                format!(
                    "#!/bin/sh\nif [ \"$1\" = -lc ] && [ \"$2\" = 'command -v it2' ]; then printf '%s\\n' {}; exit 0; fi\nexec /bin/zsh \"$@\"\n",
                    quote(Path::new(path))
                ),
            )
            .map_err(|e| e.to_string())?;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
            format!(" SHELL={}", quote(&script))
        }
        None => String::new(),
    };
    let rex_version = sh(&rex, &["version"])
        .map_or_else(|e| e, |out| out.lines().next().unwrap_or("").to_owned());
    run.log(format!("rex version: {rex_version}"));
    if let Some(claude) = which("claude") {
        run.log(format!("claude version: {}", version(&claude)));
    }

    let suffix = random_hex(3);
    let (a, b) = (format!("e2e-a-{suffix}"), format!("e2e-b-{suffix}"));
    let token_paths: BTreeMap<String, PathBuf> = [&a, &b]
        .map(|name| (name.clone(), run.dir.join(format!("{name}.token"))))
        .into_iter()
        .collect();
    let it2_log = run.dir.join("it2.log");
    File::options()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(&it2_log)
        .map_err(|e| e.to_string())?;
    let prompt = run.dir.join("prompt.txt");
    fs::write(&prompt, leader_prompt(&a, &b, &run.dir)).map_err(|e| e.to_string())?;
    let tmpdir = run.dir.join("tmpdir.txt");

    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let created = sh(
        &rex,
        &[
            "window",
            "new",
            "rex-claude-teams-e2e",
            "-c",
            repo.to_str().unwrap(),
            "--focus=false",
            "--json",
        ],
    )?;
    let created: Value = serde_json::from_str(&created).map_err(|e| e.to_string())?;
    let window = created["window_id"]
        .as_str()
        .ok_or("window new: no window_id")?
        .to_owned();
    let leader = created["block_ids"][0]
        .as_str()
        .ok_or("window new: no block_ids")?
        .to_owned();
    tab.window = Some(window.clone());
    tab.blocks.push(("leader".into(), leader.clone()));
    run.log(format!("tab {window}, leader pane {leader}"));

    let mut last = String::new();
    wait_for("the new tab's shell prompt", 30 * SECOND, 5 * POLL, || {
        let screen = sh(&rex, &["capture", "-b", &leader, "--trim"]).unwrap_or_default();
        let screen = screen.trim().to_owned();
        let ready = !screen.is_empty() && screen == last;
        last = screen;
        ready.then_some(())
    })?;
    let type_line = |line: &str| -> Check {
        // One call types the line and Enter, as the shim does.
        sh(&rex, &["send", "-b", &leader, "--", &format!("{line}\r")]).map(|_| ())
    };
    // The shim keeps its private files in the TMPDIR of Claude's shell.
    type_line(&format!(
        " printf %s \"${{TMPDIR:-$(getconf DARWIN_USER_TEMP_DIR 2>/dev/null || echo /tmp)}}\" > {}",
        quote(&tmpdir)
    ))?;
    let temp_dir = wait_for("the tab's TMPDIR", 15 * SECOND, 2 * POLL, || {
        fs::read_to_string(&tmpdir)
            .ok()
            .filter(|t| !t.trim().is_empty())
    })?;
    let temp_dir = PathBuf::from(temp_dir.trim());

    let started = now_ms();
    // Plain Claude with only those settings and no shell setup.
    type_line(&format!(
        " unset ITERM_SESSION_ID; export TERM_PROGRAM={LEADER_TERMINAL} REX_CLAUDE_TEAMS_LOG={}{shell_setting}; command claude --settings {} --permission-mode default \"$(cat {})\"",
        quote(&it2_log),
        quote(&settings),
        quote(&prompt)
    ))?;
    run.log(format!("claude started with teammates {a} and {b}"));

    let (team, members) = wait_for(
        "both teammates in the team config",
        300 * SECOND,
        5 * POLL,
        || find_team(started, [&a, &b]),
    )?;
    let pane = |name: &str| members[name]["tmuxPaneId"].as_str().unwrap().to_owned();
    let (pane_a, pane_b) = (pane(&a), pane(&b));
    tab.blocks.push((a.clone(), pane_a.clone()));
    tab.blocks.push((b.clone(), pane_b.clone()));
    run.log(format!("team {team}: {a}={pane_a} {b}={pane_b}"));
    let backends = [&a, &b].map(|name| {
        members[name.as_str()]["backendType"]
            .as_str()
            .unwrap_or("none")
    });
    run.check(
        "teammates use the iterm2 backend with Rex pane IDs",
        backends == ["iterm2", "iterm2"],
        format!("backendType={backends:?}"),
    )?;

    let session_id = format!("rex:{leader}");
    let listed = || -> Option<BTreeSet<String>> {
        let out = sh_env(
            &login_it2,
            &["session", "list"],
            &[("ITERM_SESSION_ID", &session_id)],
        );
        Some(out.ok()?.split_whitespace().map(str::to_owned).collect())
    };
    let shown = listed();
    run.check(
        "it2 session list shows both teammate panes",
        shown.is_some_and(|ids| {
            [&leader, &pane_a, &pane_b]
                .iter()
                .all(|id| ids.contains(*id))
        }),
        "",
    )?;

    let layout = sh(&rex, &["session", "inspect", "--json"])?;
    let rects = leaf_rects(
        &serde_json::from_str(&layout).map_err(|e| e.to_string())?,
        &leader,
    );
    let (l, ra, rb) = (rects.get(&leader), rects.get(&pane_a), rects.get(&pane_b));
    run.log(format!("layout rects: leader={l:?} {a}={ra:?} {b}={rb:?}"));
    let (Some(l), Some(ra), Some(rb)) = (l, ra, rb) else {
        return run.check("all three panes are in the test tab", false, "");
    };
    run.check(
        "all three panes are in the test tab",
        [l, ra, rb].iter().all(|r| r.len() == 4),
        "",
    )?;
    run.check(
        "first teammate is right of the leader",
        ra[0] >= l[0] + l[2] - EPS && (ra[1] - l[1]).abs() < EPS,
        "",
    )?;
    run.check(
        "second teammate is below the first",
        (rb[0] - ra[0]).abs() < EPS && rb[1] >= ra[1] + ra[3] - EPS,
        "",
    )?;

    let mut tokens = BTreeMap::new();
    let received = wait_for(
        "both teammates' tokens in the leader transcript",
        300 * SECOND,
        5 * POLL,
        || {
            for (name, path) in &token_paths {
                if let Some(token) = fs::read_to_string(path)
                    .ok()
                    .filter(|t| !t.trim().is_empty())
                {
                    tokens.insert(name.clone(), token.trim().to_owned());
                }
            }
            let found = token_arrivals(&team, &tokens);
            (found.len() == 2).then_some(found)
        },
    )?;
    run.check(
        "leader received both teammates' tokens",
        true,
        format!("message times {received:?}"),
    )?;
    let terminals = [&a, &b].map(|name| {
        let path = run.dir.join(format!("{name}.term"));
        fs::read_to_string(path)
            .unwrap_or_default()
            .trim()
            .to_owned()
    });
    run.check(
        "teammates get the leader's TERM_PROGRAM",
        terminals.iter().all(|t| t == LEADER_TERMINAL),
        format!("{terminals:?}"),
    )?;
    let close_ms = wait_for("the first it2 session close", 300 * SECOND, POLL, || {
        let log = fs::read_to_string(&it2_log).ok()?;
        let line = log.lines().find(|l| l.ends_with(" session close"))?;
        line.split(' ').next()?.parse::<i64>().ok()
    })?;
    let last = *received.values().max().unwrap();
    run.check(
        "both messages arrived before the first pane close",
        last < close_ms,
        format!("last message {last}, first close {close_ms}"),
    )?;

    let mut gone = BTreeMap::new();
    wait_for("both teammate panes to close", 60 * SECOND, POLL, || {
        let current = listed()?;
        for (name, id) in [(&a, &pane_a), (&b, &pane_b)] {
            if !current.contains(id) {
                gone.entry(name.clone()).or_insert(now_ms() - close_ms);
            }
        }
        (gone.len() == 2).then_some(())
    })?;
    run.check(
        "teammate panes closed",
        true,
        format!("ms after first close: {gone:?}"),
    )?;

    // A pane that closes by itself can disappear before Claude asks to close it,
    // so wait for both close calls and for every call's exit line.
    let events = wait_for("two it2 session close calls", 30 * SECOND, POLL, || {
        let log = fs::read_to_string(&it2_log).ok()?;
        let events: Vec<String> = log.lines().map(str::to_owned).collect();
        let count = |pattern: &str| events.iter().filter(|e| e.contains(pattern)).count();
        let done = count(" session close") >= 2 && count(" exit=") == count(" start");
        done.then_some(events)
    })?;
    run.log(format!("it2 events:\n    {}", events.join("\n    ")));
    let closes = events
        .iter()
        .filter(|e| e.ends_with(" session close"))
        .count();
    let failures: Vec<&str> = events
        .iter()
        .filter(|e| e.contains(" exit=") && !e.ends_with(" exit=0"))
        .map(String::as_str)
        .collect();
    run.check(
        "two session close calls",
        closes == 2,
        format!("{closes} calls"),
    )?;
    run.check(
        "every it2 call exited 0",
        failures.is_empty(),
        failures.join("; "),
    )?;

    // Only this run's panes count, so runs in parallel do not see each other.
    let entries = fs::read_dir(&temp_dir).map_err(|e| format!("cannot read TMPDIR: {e}"))?;
    let ours = [&pane_a, &pane_b].map(|id| {
        let hex: String = id.bytes().map(|b| format!("{b:02x}")).collect();
        format!("rex-claude-teams-{hex}.sh")
    });
    let leftovers: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| ours.contains(name))
        .collect();
    run.check(
        "no private command files left",
        leftovers.is_empty(),
        leftovers.join(", "),
    )
}

fn teardown(run: &mut Run, tab: &Tab, passed: bool) {
    let (Some(rex), Some(window)) = (&tab.rex, &tab.window) else {
        return;
    };
    if passed {
        let _ = sh(rex, &["window", "close", window]);
        run.log("test tab closed");
        return;
    }
    for (name, block) in &tab.blocks {
        let screen = sh(rex, &["capture", "-b", block, "--trim"]).unwrap_or_default();
        let lines: Vec<&str> = screen.trim_end().lines().collect();
        let tail = lines[lines.len().saturating_sub(25)..].join("\n    ");
        run.log(format!("--- last lines of {name} ({block}):\n    {tail}"));
    }
    run.log(format!(
        "test tab kept open; close it with: rex window close {window}"
    ));
}

#[test]
#[ignore = "drives a live Rex session and Claude Code; see the module docs"]
fn teammates_open_and_close_as_rex_panes() {
    let mut run = Run::new();
    let mut tab = Tab::default();
    let result = scenario(&mut run, &mut tab);
    if let Err(error) = &result
        && run.checks.last().is_none_or(|(_, ok)| *ok)
    {
        run.log(format!("FAIL {error}"));
        run.checks.push((error.clone(), false));
    }
    teardown(&mut run, &tab, result.is_ok());
    println!("\nSummary:");
    for (name, ok) in &run.checks {
        println!("  {} {name}", if *ok { "OK  " } else { "FAIL" });
    }
    let verdict = if result.is_ok() { "PASS" } else { "FAIL" };
    let log = run.dir.join("live.log");
    run.log(format!("{verdict}; log: {}", log.display()));
    if let Err(error) = result {
        panic!("live e2e failed: {error}");
    }
}

#[test]
fn transcript_timestamps_parse_as_utc_milliseconds() {
    assert_eq!(iso_ms("2026-12-08T14:45:13.860Z"), Some(1_796_741_113_860));
    assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(iso_ms("2000-02-29T23:59:59.5Z"), Some(951_868_799_500));
    assert_eq!(iso_ms("2026-12-08 14:45"), None);
}
