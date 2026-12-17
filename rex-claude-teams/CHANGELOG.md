# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-17

### Added
- `rex-claude-teams` command, a second name for the `it2` binary, so setup is now `rex-claude-teams init`. `it2 init` still works

### Changed
- The package is now called rex-claude-teams instead of rex-it2. To switch an installed rex-it2, run `brew install zerosixty/tap/rex-claude-teams && brew upgrade rex-claude-teams` once. A plain `brew upgrade` skips it, because Homebrew does not carry trust over to a new name
- `REX_IT2_LOG` and `REX_IT2_BIN_DIR` are now `REX_CLAUDE_TEAMS_LOG` and `REX_CLAUDE_TEAMS_BIN_DIR`
- `it2 session run` types its line and Enter with one Rex call instead of two, so a line can no longer stay typed but not submitted
- The x86_64 binary needs macOS 11 or later instead of 10.12, like the arm64 binary

## [0.1.1] - 2026-12-08

### Added
- `it2 init` offers to turn on Claude Code agent teams (`CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS`), and `it2 init --yes` turns them on without asking
- `install.sh` installs the latest release on macOS without Homebrew

## [0.1.0] - 2026-12-08

### Added
- `it2` command for Claude Code's iTerm2 teammate mode that opens, fills and closes Rex panes
- `it2 init` adds the two Claude Code settings, keeping the rest of the file and its order
- Splits the leader's pane when Claude names no Rex pane, so no shell setup is needed
- Teammate panes get the leader's `TERM_PROGRAM`
- `REX_IT2_LOG` event log without command text
- Live end-to-end test: `cargo test --test live -- --ignored --nocapture`

### Security
- Claude's command for a teammate goes through a file created exclusively with mode 0600, never through an existing file or symlink, and the file deletes itself before the command runs
- The command never appears in terminal input, Rex arguments or the log
