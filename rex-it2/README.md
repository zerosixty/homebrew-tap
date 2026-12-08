# rex-it2

Claude Code teammate panes in [Rex](https://www.superlogical.com/rex).

## Installation

```bash
brew install zerosixty/tap/rex-it2
```

After installation, add to your shell rc-file (zsh/bash/fish):

```bash
eval "$(rex-it2 init zsh)"  # or bash, fish
```

Open a new Rex tab and run `claude`. The first named teammate opens to the right of the leader, each subsequent one below the previous. When teammates stop, their panes close automatically.

## Usage

```bash
# In a Rex tab:
claude                    # Start Claude with teammate support

# Inside Claude, ask it to start named teammates.
```

The leader can end its turn while teammates work. Their messages arrive in a later turn. Ask Claude to stop the teammates after their messages have arrived.

### Your own claude function

If your rc-file already defines a `claude` function for Rex, call `command rex-it2 claude "$@"` inside it instead of adding the `init` line. The launcher keeps the environment your function sets, and teammate panes get the same `TERM_PROGRAM` as the leader.

### Replacing an older it2 script

Remove any other `it2` that comes before Homebrew's in your login shell's PATH. Until then, `rex-it2 doctor` reports FAIL for `login it2`.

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
- The launcher keeps your `TERM_PROGRAM`. Claude does not pass `TERM_PROGRAM` to teammates, so the shim sets the leader's value in each teammate pane.
- Claude's command for a teammate goes through a private file. It never appears in terminal input, Rex arguments or the log.
- Teammate messages are delivered through Claude's inbox, not through panes.
- Set `REX_IT2_LOG=<file>` to log event names, times and byte counts. The log never contains command text.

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

From `rex-it2/`: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.

The live end-to-end test needs Rex, Claude Code and an installed `rex-it2`, so a plain `cargo test` skips it. Run it from any Rex pane:

```bash
cargo test --test live -- --ignored --nocapture
```

It opens a background tab, starts Claude with two teammates, and checks the pane layout, message delivery and pane cleanup. It needs no input. On failure it keeps the tab open and prints the command that closes it.

## License

MIT. Independent of Anthropic, Superlogical, and iTerm2. Inspired by [wezcld](https://github.com/afewyards/wezcld).