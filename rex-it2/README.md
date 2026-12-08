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

## Commands

| Command | Description |
|---------|-------------|
| `rex-it2 claude [ARGS...]` | Launch Claude with teammate mode (auto in Rex) |
| `rex-it2 init zsh\|bash\|fish` | Print shell function for rc-file |
| `rex-it2 doctor` | Verify installation and environment |
| `rex-it2 --version` | Print version |
| `it2 session ...` | Shim for Claude's it2 protocol (only works in Rex) |

## Contract

- Works only inside Rex panes (`ITERM_SESSION_ID` with `rex:` prefix)
- Preserves `TERM_PROGRAM` and link settings
- Does not add terminal settings to teammate environment
- Teammate messages delivered via Claude inbox, not panes
- In tests, finish the turn and receive messages from live teammates before stopping them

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
- Fish shell unverified (not installed on test machine)
- No terminal link config in teammate environment
- Package does not modify your rc-files automatically

## Development

From `rex-it2/`: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.

The live end-to-end test needs Rex, Claude Code and an installed `rex-it2`, so a plain `cargo test` skips it. Run it from any Rex pane:

```bash
cargo test --test live -- --ignored --nocapture
```

It opens a background tab, starts Claude with two teammates, and checks the pane layout, message delivery and pane cleanup. It needs no input. On failure it keeps the tab open and prints the command that closes it.

## License

MIT. Independent of Anthropic, Superlogical, and iTerm2. Inspired by [wezcld](https://github.com/afewyards/wezcld).