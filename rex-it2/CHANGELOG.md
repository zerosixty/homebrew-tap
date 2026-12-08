# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-08

### Added
- `it2` shim for Claude Code's iTerm2 teammate backend in Rex
- Command delivery through a private file and a short typed `exec /bin/sh` line
- `rex-it2 claude` launcher that adds `--teammate-mode iterm2` in Rex
- `rex-it2 init` for zsh, bash and fish
- `rex-it2 doctor` with OK/WARN/FAIL results
- Teammate panes get the leader's `TERM_PROGRAM`
- `REX_IT2_LOG` event log without command text
- Live end-to-end test: `cargo test --test live -- --ignored --nocapture`

### Security
- The command file is created exclusively with mode 0600, never through an existing file or symlink, and deletes itself before the command runs
- Claude's command never appears in terminal input, Rex arguments or the log
