# rex-it2 reference

Technical details for [rex-it2](../README.md). Design decisions and verification
records are in [design.md](design.md).

## Setup

The package installs one command, `it2`. Claude Code needs three settings in
`~/.claude/settings.json`, and `it2 init` adds them:

- `"teammateMode": "iterm2"` selects the split-pane mode that drives panes
  through `it2`.
- `"env": { "ITERM_SESSION_ID": "rex" }` makes Claude treat the session as an
  iTerm2 session. Without it, Claude refuses that mode. Any value works, so
  `it2 init` keeps a value that is already there.
- `"env": { "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS": "1" }` turns on
  [agent teams](https://code.claude.com/docs/en/agent-teams), which are
  experimental and off by default. This changes Claude beyond rex-it2, so
  `it2 init` asks first. Without a terminal it does not ask and leaves agent
  teams off. `it2 init --yes` turns them on without asking.

`it2 init` keeps all other keys and their order and the file's permissions. It
writes through a symlinked settings file instead of replacing the link, refuses
a file that is not a JSON object, and changes nothing when the settings are
already there. Homebrew runs formula install and post-install steps in a sandbox
that cannot write the home directory, so the formula cannot do this itself.

`install.sh` installs the latest release without Homebrew. It picks the arm64
or x86_64 archive, checks it against the release's `.sha256` file, installs
`it2` to `~/.local/bin` or `$REX_IT2_BIN_DIR`, runs `it2 init` with the terminal as input so that it can ask, and warns when
the login shell finds a different `it2`.

Claude finds `it2` with `$SHELL -lc 'command -v it2'`, so Homebrew's `bin`
directory must be in the login shell's PATH and no other `it2` may come before
it.

## Commands

| Command | Behavior |
|---------|----------|
| `it2 session list` | Prints every Rex pane ID |
| `it2 session split [-v] [-s ID]` | Splits pane ID, or the leader's pane, to the right (`-v`) or below, and prints `Created new pane: ID` |
| `it2 session send -s ID TEXT` | Types TEXT into the pane |
| `it2 session run -s ID COMMAND` | Runs COMMAND in the new pane's shell |
| `it2 session close -f -s ID` | Closes the pane |
| `it2 init [--yes]` | Adds the Claude Code settings above |
| `it2 --version`, `it2 app version` | Prints the version |

Exit status 1 means a runtime error and 2 means an unsupported command.

## Behavior

- `init` and `--version` work anywhere. Session commands work only inside Rex
  panes, where `REX_BLOCK` is set. Claude
  runs `it2` from its own process, so `REX_BLOCK` is the leader's pane.
- `split` uses the pane given with `-s` when it is a Rex pane ID. Otherwise it
  splits the leader's pane, never the focused one.
- `run` writes COMMAND to a private file and types only a short
  `exec /bin/sh '<file>'` line into the pane. The file is created with mode 0600
  and deletes itself before COMMAND runs. COMMAND never appears in terminal
  input, Rex arguments or the log. `run` waits up to 60 seconds for the pane to
  read the file.
- Claude does not pass `TERM_PROGRAM` to teammates, so the teammate pane gets the
  leader's value.
- `close` succeeds when the pane has already closed by itself.
- Teammate messages go through Claude's inbox, not through panes.

## Logging

Set `REX_IT2_LOG=<file>` to log event names, times and byte counts. The log never
contains command text.

## Limitations

- macOS only, like Rex.
- Assumes iTerm2 is not installed, because this package provides its own `it2`.
- The `env` setting applies to every Claude session. Outside Rex, starting a
  teammate fails with the error "this it2 works only inside Rex panes".

## Development

From `rex-it2/`, run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`
and `cargo test`.

The live end-to-end test needs Rex and Claude Code, so a plain `cargo test` skips
it. Run it from any Rex pane:

```bash
cargo test --test live -- --ignored --nocapture
```

It tests the installed `it2`. To test a build first, set
`REX_IT2_E2E_IT2=target/release/it2`. The test opens a background tab, starts
Claude with only the settings above and a fixed task with two teammates, and
uses the settings that `it2 init` writes to a scratch HOME, and checks the pane layout, message delivery, `TERM_PROGRAM` and pane cleanup. It
needs no input. On failure it keeps the tab open and prints the command that
closes it.
