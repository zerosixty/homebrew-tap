//! `it2 init` adds the two Claude Code settings that rex-it2 needs.

use crate::{Error, Result};
use serde_json::{Map, Value};
use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

pub fn run() -> Result<()> {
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
                    "{shown} is not a JSON object; fix it and run it2 init again"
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
            "\"env\" in {shown} is not an object; fix it and run it2 init again"
        )));
    };
    // Claude Code uses its iTerm2 teammate mode only when this is set. Any value
    // works, so a value that is already there stays.
    if !vars.contains_key("ITERM_SESSION_ID") {
        vars.insert("ITERM_SESSION_ID".into(), "rex".into());
        changes.push("env.ITERM_SESSION_ID");
    }
    if changes.is_empty() {
        println!("{shown} already has the settings rex-it2 needs");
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
    let staged = target.with_file_name(format!(".settings.json.rex-it2-{}", std::process::id()));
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
    println!("Updated {shown}: set {}", changes.join(" and "));
    println!("New Claude Code sessions will open teammates as Rex panes.");
    Ok(())
}
