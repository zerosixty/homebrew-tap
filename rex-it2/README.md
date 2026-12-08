# rex-it2

Claude Code teammate panes in [Rex](https://github.com/superlogical/rex).

## Installation

```bash
brew install zerosixty/tap/rex-it2
```

After installation, add to your shell rc-file (zsh/bash/fish):

```bash
eval "$(rex-it2 init zsh)"  # or bash, fish
```

Open a new Rex block and run `claude`. The first named teammate opens to the right of the leader, each subsequent one below the previous. When teammates stop, their panes close automatically.

## Usage

```bash
# In a Rex block:
claude                    # Start Claude with teammate support

# Inside Claude:
# Use /teammate to create named teammates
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

- Works only inside Rex blocks (`ITERM_SESSION_ID` with `rex:` prefix)
- Preserves `TERM_PROGRAM` and link settings
- Does not add terminal settings to teammate environment
- Teammate messages delivered via Claude inbox, not panes
- All e2e: finish turn, receive messages from live teammates, then stop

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

## License

MIT. Independent of Anthropic, Superlogical, and iTerm2. Inspired by [wezcld](https://github.com/afewyards/wezcld).