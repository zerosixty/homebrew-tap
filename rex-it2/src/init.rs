pub fn render(shell: &str) -> Result<String, String> {
    match shell {
        "zsh" | "bash" => Ok("if [ \"${TERM_PROGRAM-}\" = rex ]; then\n  claude() {\n    command rex-it2 claude \"$@\"\n  }\nfi\n".into()),
        "fish" => Ok("if set -q TERM_PROGRAM; and test \"$TERM_PROGRAM\" = rex\n  function claude\n    command rex-it2 claude $argv\n  end\nend\n".into()),
        _ => Err("init requires zsh, bash, or fish".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_uses_path_and_preserves_arguments() {
        for shell in ["zsh", "bash", "fish"] {
            let script = render(shell).unwrap();
            assert!(script.contains("command rex-it2 claude"));
            assert!(script.contains("TERM_PROGRAM"));
            assert!(!script.contains("Cellar"));
            assert!(!script.contains("export"));
        }
        assert!(render("unknown").is_err());
    }
}
