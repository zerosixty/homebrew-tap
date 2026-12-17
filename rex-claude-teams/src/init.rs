//! `rex-claude-teams init` adds the Claude Code settings that rex-claude-teams needs.

use crate::{Error, Result};
use serde_json::{Map, Value};
use std::env;
use std::fs;
use std::io::{self, BufRead, ErrorKind, IsTerminal};
use std::path::PathBuf;

const TEAMS: &str = "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS";

/// Asks a yes or no question on the terminal. Returns None without a terminal.
fn ask(question: &str) -> Option<bool> {
    let stdin = io::stdin();
    if !stdin.is_terminal() {
        return None;
    }
    eprint!("{question} [Y/n] ");
    let mut answer = String::new();
    stdin.lock().read_line(&mut answer).ok()?;
    Some(matches!(
        answer.trim().to_lowercase().as_str(),
        "" | "y" | "yes"
    ))
}

pub fn run(yes: bool) -> Result<()> {
    let home = env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .ok_or_else(|| Error::runtime("HOME is not set"))?;
    let path = PathBuf::from(home).join(".claude/settings.json");
    let shown = path.display().to_string();
    let original = match fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(_) => return Err(Error::runtime(format!("cannot read {shown}"))),
    };
    let mut settings = match original.as_deref().map(str::trim) {
        None | Some("") => Map::new(),
        Some(text) => match serde_json::from_str(text) {
            Ok(Value::Object(map)) => map,
            _ => {
                return Err(Error::runtime(format!(
                    "{shown} is not a JSON object; fix it and run rex-claude-teams init again"
                )));
            }
        },
    };
    let mut changes = Vec::new();
    if settings.get("teammateMode").and_then(Value::as_str) != Some("iterm2") {
        settings.insert("teammateMode".into(), "iterm2".into());
        changes.push("teammateMode");
    }
    let Value::Object(vars) = settings
        .entry("env")
        .or_insert_with(|| Value::Object(Map::new()))
    else {
        return Err(Error::runtime(format!(
            "\"env\" in {shown} is not an object; fix it and run rex-claude-teams init again"
        )));
    };
    // Agent teams are an experimental Claude Code feature that is off by
    // default. It changes Claude beyond this package, so ask first.
    let mut teams_note = None;
    if vars.get(TEAMS).and_then(Value::as_str) != Some("1") {
        let question = "Claude Code agent teams are off, and rex-claude-teams works only with them. Turn them on?";
        match if yes { Some(true) } else { ask(question) } {
            Some(true) => {
                vars.insert(TEAMS.into(), "1".into());
                changes.push("env.CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS");
            }
            Some(false) => {
                teams_note =
                    Some("Agent teams stay off. Run rex-claude-teams init --yes to turn them on.")
            }
            None => {
                teams_note = Some(
                    "Agent teams are off. Run rex-claude-teams init in a terminal to be asked, or rex-claude-teams init --yes to turn them on.",
                )
            }
        }
    }
    // Claude Code uses its iTerm2 teammate mode only when this is set. Any value
    // works, so a value that is already there stays.
    if !vars.contains_key("ITERM_SESSION_ID") {
        vars.insert("ITERM_SESSION_ID".into(), "rex".into());
        changes.push("env.ITERM_SESSION_ID");
    }
    if changes.is_empty() {
        match teams_note {
            Some(note) => println!("{note}"),
            None => println!("{shown} already has the settings rex-claude-teams needs"),
        }
        return Ok(());
    }
    let mut text = serde_json::to_string_pretty(&Value::Object(settings))
        .map_err(|_| Error::runtime("cannot encode the settings"))?;
    text.push('\n');
    // Write through a symlinked settings file instead of replacing the link.
    let target = if original.is_some() {
        fs::canonicalize(&path).map_err(|_| Error::runtime(format!("cannot resolve {shown}")))?
    } else {
        let dir = path.parent().expect("settings path has a parent");
        fs::create_dir_all(dir)
            .map_err(|_| Error::runtime(format!("cannot create {}", dir.display())))?;
        path.clone()
    };
    let staged = target.with_file_name(format!(
        ".settings.json.rex-claude-teams-{}",
        std::process::id()
    ));
    let written = fs::write(&staged, text)
        .and_then(|()| match fs::metadata(&target) {
            Ok(meta) => fs::set_permissions(&staged, meta.permissions()),
            Err(_) => Ok(()),
        })
        .and_then(|()| fs::rename(&staged, &target));
    if written.is_err() {
        let _ = fs::remove_file(&staged);
        return Err(Error::runtime(format!("cannot write {shown}")));
    }
    let (last, rest) = changes.split_last().expect("changes is not empty");
    let list = if rest.is_empty() {
        (*last).to_owned()
    } else {
        format!("{} and {last}", rest.join(", "))
    };
    println!("Updated {shown}: set {list}");
    match teams_note {
        Some(note) => println!("{note}"),
        None => println!("New Claude Code sessions will open teammates as Rex panes."),
    }
    Ok(())
}
