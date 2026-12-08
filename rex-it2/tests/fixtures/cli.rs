use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn write_args(path: &Path, args: &[String], append: bool, separator: bool) {
    let mut file = OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(path).unwrap();
    for arg in args { file.write_all(arg.as_bytes()).unwrap(); file.write_all(&[0]).unwrap(); }
    if separator { file.write_all(&[0]).unwrap(); }
}

fn rex(args: &[String]) -> i32 {
    write_args(Path::new(&env::var_os("FIXTURE_LOG").unwrap()), args, true, true);
    if env::var("FIXTURE_FAIL").ok().as_deref() == args.first().map(String::as_str) {
        eprintln!("fixture failed (private input must not be echoed) supplied-secret");
        return 7;
    }
    match args.first().map(String::as_str) {
        Some("block") if args.get(1).map(String::as_str) == Some("ls") => println!("block:leader\nblock:other"),
        Some("block") if args.get(1).map(String::as_str) == Some("close") && env::var_os("FIXTURE_CLOSE_NOT_FOUND").is_some() => {
            eprintln!("Error: block target not found");
            return 3;
        }
        Some("split") => println!("{}", env::var("FIXTURE_SPLIT_JSON").unwrap_or_else(|_| "{\"block_ids\":[\"block:new\"]}".into())),
        Some("send") if env::var("FIXTURE_EXEC_SOURCE").as_deref() == Ok("1") => {
            fs::write(env::var_os("FIXTURE_SOURCE").unwrap(), &args[4]).unwrap();
        }
        Some("send-key") if env::var("FIXTURE_EXEC_SOURCE").as_deref() == Ok("1") => {
            let source = fs::read_to_string(env::var_os("FIXTURE_SOURCE").unwrap()).unwrap();
            // Execute the actual generated loader. The fixture itself is Rust.
            let (shell, source) = match env::var_os("FIXTURE_SOURCE_SHELL") {
                Some(shell) => (shell, source),
                None => ("/bin/sh".into(), format!(". {}", source.strip_prefix(" source ").unwrap())),
            };
            let error = Command::new(shell).arg("-c").arg(source).exec();
            eprintln!("fixture shell exec failed: {error}");
            return 1;
        }
        _ => (),
    }
    0
}

fn claude(args: &[String]) -> i32 {
    if args.first().map(String::as_str) == Some("--version") {
        println!("fixture Claude 0.0");
        if env::var_os("FIXTURE_PRINT_MARKERS").is_some() {
            println!("Created new pane: ITermBackend");
        }
        return 0;
    }
    // Keep byte-for-byte OS arguments, including non-UTF-8 values.
    let mut file = fs::File::create(env::var_os("CLAUDE_FIXTURE_LOG").unwrap()).unwrap();
    for arg in env::args_os().skip(1) { file.write_all(arg.as_encoded_bytes()).unwrap(); file.write_all(&[0]).unwrap(); }
    let values = ["TERM_PROGRAM", "ITERM_SESSION_ID", "UNRELATED"].map(|key| env::var(key).unwrap_or_default());
    write_args(Path::new(&env::var_os("CLAUDE_FIXTURE_ENV").unwrap()), &values, false, false);
    env::var("CLAUDE_FIXTURE_EXIT").unwrap_or_else(|_| "0".into()).parse().unwrap()
}

fn login_shell(args: &[String]) -> i32 {
    if args != ["-lc", "command -v it2"] { return 64; }
    println!("fixture login startup output");
    let mut paths = vec![PathBuf::from(env::var_os("FIXTURE_LOGIN_PATH").unwrap())];
    paths.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    for dir in paths {
        let path = dir.join("it2");
        if fs::metadata(&path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) {
            println!("{}", path.display());
            return 0;
        }
    }
    1
}

fn main() {
    let program = PathBuf::from(env::args_os().next().unwrap());
    let args: Vec<_> = env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let code = match program.file_name().and_then(|n| n.to_str()) {
        Some("rex") => rex(&args),
        Some("claude") => claude(&args),
        Some("login shell") => login_shell(&args),
        _ => 77,
    };
    std::process::exit(code);
}
