use std::io::Write;
use std::process::{Command, Stdio};

fn script(shell: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_rex-it2"))
        .args(["init", shell])
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn available_shells_parse_init_and_create_functions_only_in_rex() {
    for (name, path) in [("zsh", "/bin/zsh"), ("bash", "/bin/bash")] {
        let source = script(name);
        let mut child = Command::new(path)
            .arg("-n")
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(source.as_bytes())
            .unwrap();
        assert!(child.wait().unwrap().success());
        for (term, expected) in [("rex", true), ("other", false), ("", false)] {
            let out = Command::new(path)
                .args(["-f", "-c", &format!("{source}\ntypeset -f claude")])
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("TERM_PROGRAM", term)
                .output()
                .unwrap();
            assert_eq!(out.status.success(), expected);
            if expected {
                assert!(String::from_utf8_lossy(&out.stdout).contains("rex-it2 claude"));
            } else {
                assert!(out.stdout.is_empty());
            }
        }
        // Give the child a private PATH without changing the parent shell.
        use std::os::unix::fs::PermissionsExt;
        let temp = std::env::temp_dir().join(format!("rex-it2-init-{}-{name}", std::process::id()));
        std::fs::create_dir(&temp).unwrap();
        let stub = temp.join("rex-it2");
        std::fs::write(&stub, "#!/bin/sh\nprintf '<%s>\\n' \"$@\"\n").unwrap();
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        let test = format!("{source}\nclaude 'a b' \"c'd\" ''");
        let out = Command::new(path)
            .args(["-f", "-c", &test])
            .env_clear()
            .env(
                "PATH",
                std::env::join_paths([temp.clone(), "/bin".into()]).unwrap(),
            )
            .env("TERM_PROGRAM", "rex")
            .output()
            .unwrap();
        std::fs::remove_dir_all(&temp).unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            "<claude>\n<a b>\n<c'd>\n<>\n"
        );
    }
}

#[test]
fn invalid_init_shell_is_usage_error() {
    let out = Command::new(env!("CARGO_BIN_EXE_rex-it2"))
        .args(["init", "unknown"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
}
