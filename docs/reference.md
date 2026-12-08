# rex-it2 reference

Technical details for [rex-it2](../rex-it2/README.md). Design decisions and
verification records are in [design.md](design.md).

## Commands

| Command | Description |
|---------|-------------|
| `rex-it2 claude [ARGS...]` | Launch Claude with teammate mode (auto in Rex) |
| `rex-it2 init zsh\|bash\|fish` | Print shell function for rc-file |
| `rex-it2 doctor` | Verify installation and environment |
| `rex-it2 --version` | Print version |
| `it2 session ...` | Shim for Claude's it2 protocol (only works in Rex) |

## Contract

- `it2` works only inside Rex panes (`ITERM_SESSION_ID` with the `rex:` prefix). Elsewhere it exits with status 1 and starts nothing.
- The launcher adds `--teammate-mode iterm2` inside Rex unless you pass a mode yourself, sets `ITERM_SESSION_ID` to the Rex pane, and keeps the rest of your environment, including `TERM_PROGRAM`.
- Claude does not pass `TERM_PROGRAM` to teammates, so the shim sets the leader's value in each teammate pane.
- Claude's command for a teammate goes through a private file. It never appears in terminal input, Rex arguments or the log.
- Teammate messages are delivered through Claude's inbox, not through panes.

## Logging

Set `REX_IT2_LOG=<file>` to log event names, times and byte counts. The log never contains command text.

## Doctor Checks

`rex-it2 doctor` reports:
- Rex environment (REX_BLOCK, block listing)
- Login shell `it2` resolves to this package
- Claude CLI version and backend markers (ITermBackend, Created new pane:)
- `teammateMode` setting in `~/.claude/settings.json`
- Parent shell function (manual verification needed)

OK = confirmed, WARN = unverified/needs attention, FAIL = must fix.

## Limitations

- macOS only (Rex requirement)
- Fish init is untested
- Assumes iTerm2 is not installed: this package provides its own `it2` command
- The package does not modify your rc-files

## Development

From `rex-it2/`, run `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.

The live end-to-end test needs Rex, Claude Code and an installed `rex-it2`, so a plain `cargo test` skips it. Run it from any Rex pane:

```bash
cargo test --test live -- --ignored --nocapture
```

It opens a background tab, starts Claude with two teammates, and checks the pane layout, message delivery and pane cleanup. It needs no input. On failure it keeps the tab open and prints the command that closes it.
