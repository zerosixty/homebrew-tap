use crate::{
    Error, Result, init, log_event, pane,
    rex::{self, Rex},
};
use std::env;
use std::ffi::OsString;
use std::io::{self, Write};

#[derive(Debug, PartialEq)]
enum Session {
    List,
    Split {
        vertical: bool,
        target: Option<String>,
    },
    Send {
        target: String,
        text: String,
    },
    Run {
        target: String,
        command: String,
    },
    Close {
        target: String,
    },
    Version,
    Init {
        yes: bool,
    },
}

fn parse(args: &[String]) -> Result<Session> {
    if args == ["--version"] || args == ["app", "version"] {
        return Ok(Session::Version);
    }
    match args {
        [cmd] if cmd == "init" => return Ok(Session::Init { yes: false }),
        [cmd, flag] if cmd == "init" && flag == "--yes" => return Ok(Session::Init { yes: true }),
        _ => (),
    }
    if args.first().map(String::as_str) != Some("session") {
        return Err(Error::usage(
            "expected init, --version or an it2 session command",
        ));
    }
    let cmd = args
        .get(1)
        .map(String::as_str)
        .ok_or_else(|| Error::usage("missing session command"))?;
    if !matches!(cmd, "list" | "split" | "send" | "run" | "close") {
        return Err(Error::usage("unknown it2 session command"));
    }
    let mut vertical = false;
    let mut force = false;
    let mut target = None;
    let mut text = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "-v" if cmd == "split" && !vertical => vertical = true,
            "-f" if cmd == "close" && !force => force = true,
            "-s" if cmd != "list" && target.is_none() => {
                i += 1;
                let id = args
                    .get(i)
                    .filter(|id| rex::valid_id(id))
                    .ok_or_else(|| Error::usage("-s requires a valid pane ID"))?;
                target = Some(id.clone());
            }
            "--" if matches!(cmd, "send" | "run") => {
                i += 1;
                text = args.get(i).cloned();
                i += 1;
                break;
            }
            arg if !arg.starts_with('-') && matches!(cmd, "send" | "run") => {
                text = Some(arg.to_owned());
                i += 1;
                break;
            }
            _ => {
                return Err(Error::usage(
                    "unexpected flag or argument in it2 session command",
                ));
            }
        }
        i += 1;
    }
    if i != args.len() {
        return Err(Error::usage("session send/run requires one text argument"));
    }
    let required = || {
        target
            .clone()
            .ok_or_else(|| Error::usage("this session command requires -s ID"))
    };
    match cmd {
        "list" => Ok(Session::List),
        "split" => Ok(Session::Split { vertical, target }),
        "send" => Ok(Session::Send {
            target: required()?,
            text: text.ok_or_else(|| Error::usage("send requires text"))?,
        }),
        "run" => Ok(Session::Run {
            target: required()?,
            command: text
                .filter(|t| !t.is_empty())
                .ok_or_else(|| Error::usage("run requires a command"))?,
        }),
        "close" => Ok(Session::Close {
            target: required()?,
        }),
        _ => unreachable!(),
    }
}

pub fn run(args: &[OsString]) -> Result<()> {
    let args: Vec<String> = args
        .iter()
        .map(|arg| {
            arg.to_str()
                .map(str::to_owned)
                .ok_or_else(|| Error::usage("it2 arguments must be valid UTF-8"))
        })
        .collect::<Result<_>>()?;
    let command = parse(&args)?;
    match command {
        Session::Version => {
            println!("rex-claude-teams {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Session::Init { yes } => return init::run(yes),
        _ => (),
    }
    // Claude runs it2 from its own process, so REX_BLOCK is the leader's pane.
    let leader = env::var("REX_BLOCK")
        .ok()
        .filter(|id| rex::valid_id(id))
        .ok_or_else(|| Error::runtime("this it2 works only inside Rex panes"))?;
    let event = match &command {
        Session::List => "session list".to_owned(),
        Session::Split { vertical, .. } => format!("session split vertical={vertical}"),
        Session::Send { text, .. } => format!("session send text_bytes={}", text.len()),
        Session::Run { command, .. } => format!("session run command_bytes={}", command.len()),
        Session::Close { .. } => "session close".to_owned(),
        Session::Version | Session::Init { .. } => unreachable!(),
    };
    log_event(&event);
    let rex = Rex::discover()?;
    match command {
        Session::List => io::stdout()
            .write_all(&rex.list()?)
            .map_err(|_| Error::runtime("could not write pane list")),
        Session::Split { vertical, target } => {
            // Claude names the leader by the part of ITERM_SESSION_ID after the
            // first colon. If that is not a Rex pane ID, as with a fixed value in
            // Claude's settings, or if -s is missing, split the leader's own pane.
            let target = target
                .filter(|id| id.starts_with("block:"))
                .unwrap_or(leader);
            println!("Created new pane: {}", rex.split(&target, vertical)?);
            Ok(())
        }
        Session::Send { target, text } => rex.send(&target, &text),
        Session::Run { target, command } => pane::run(&rex, &target, &command),
        Session::Close { target } => pane::close(&rex, &target),
        Session::Version | Session::Init { .. } => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Session> {
        parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn flags_may_precede_text_in_either_order() {
        let expected = Session::Split {
            vertical: true,
            target: Some("block:leader".into()),
        };
        assert_eq!(
            p(&["session", "split", "-v", "-s", "block:leader"]).unwrap(),
            expected
        );
        assert_eq!(
            p(&["session", "split", "-s", "block:leader", "-v"]).unwrap(),
            expected
        );
        assert_eq!(
            p(&["session", "split"]).unwrap(),
            Session::Split {
                vertical: false,
                target: None
            }
        );
        assert!(p(&["session", "close", "-s", "block:a", "-f"]).is_ok());
        assert!(p(&["session", "close", "-f", "-s", "block:a"]).is_ok());
    }

    #[test]
    fn text_remains_one_argument() {
        assert_eq!(
            p(&["session", "send", "-s", "block:a", "\u{15}"]).unwrap(),
            Session::Send {
                target: "block:a".into(),
                text: "\u{15}".into()
            }
        );
        assert_eq!(
            p(&["session", "run", "-s", "block:a", "--", "-command"]).unwrap(),
            Session::Run {
                target: "block:a".into(),
                command: "-command".into()
            }
        );
        assert!(p(&["session", "run", "-s", "block:a", "a b 'c' ; echo x"]).is_ok());
    }

    #[test]
    fn invalid_commands_are_usage_errors() {
        for args in [
            vec![],
            vec!["session"],
            vec!["session", "unknown"],
            vec!["session", "send"],
            vec!["session", "split", "-s"],
            vec!["session", "list", "-v"],
            vec!["session", "run", "-s", "x", "one", "two"],
            vec!["session", "send", "-s", "x", "--"],
            vec!["session", "split", "-s", "../bad"],
        ] {
            assert_eq!(p(&args).unwrap_err().code, 2);
        }
    }
}
