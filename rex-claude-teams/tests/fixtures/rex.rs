//! A stand-in for the Rex CLI. Each call appends its arguments to FIXTURE_LOG,
//! each followed by NUL, and one more NUL ends the call.

use std::env;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::Command;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(env::var_os("FIXTURE_LOG").unwrap())
        .unwrap();
    for arg in &args {
        log.write_all(arg.as_bytes()).unwrap();
        log.write_all(&[0]).unwrap();
    }
    log.write_all(&[0]).unwrap();
    let first = args.first().map(String::as_str);
    if env::var("FIXTURE_FAIL").ok().as_deref() == first {
        eprintln!("Error: fixture failure");
        std::process::exit(7);
    }
    let exec_source = env::var("FIXTURE_EXEC_SOURCE").as_deref() == Ok("1");
    match (first, args.get(1).map(String::as_str)) {
        (Some("block"), Some("ls")) => println!("block:leader\nblock:other"),
        (Some("block"), Some("close")) if env::var_os("FIXTURE_CLOSE_NOT_FOUND").is_some() => {
            eprintln!("Error: block target not found");
            std::process::exit(3);
        }
        (Some("split"), _) => println!(
            "{}",
            env::var("FIXTURE_SPLIT_JSON")
                .unwrap_or_else(|_| r#"{"block_ids":["block:new"]}"#.into())
        ),
        (Some("send"), _) if exec_source => {
            // The line must end with Enter and hold no other line break. Run it as
            // a new pane's shell would, with the pane's own TERM_PROGRAM.
            let line = args[4]
                .strip_suffix('\r')
                .filter(|line| !line.contains(['\r', '\n']))
                .expect("the typed line must end with its only carriage return");
            let shell = env::var_os("FIXTURE_SOURCE_SHELL").unwrap_or_else(|| "/bin/sh".into());
            let error = Command::new(shell)
                .arg("-c")
                .arg(line)
                .env("TERM_PROGRAM", "pane-default")
                .exec();
            eprintln!("fixture shell exec failed: {error}");
            std::process::exit(1);
        }
        _ => (),
    }
}
