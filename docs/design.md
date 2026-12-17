# rex-claude-teams design

This document records why rex-claude-teams works the way it does and how it was
verified.

## Package shape

Claude Code opens teammates in panes only in its tmux and iTerm2 modes.
rex-claude-teams implements `it2`, the command the iTerm2 mode uses, on top of
the Rex CLI, and installs nothing else.

Probes with Claude Code 2.1.339 and Rex 1.0.1 on 2026-12-08 showed:

- In iTerm2 mode Claude refuses to start teammates unless `ITERM_SESSION_ID` is
  set: "this session is not running inside iTerm2". The `env` key in Claude's
  settings is enough, and any value works. Claude then calls
  `it2 session split -v` without `-s`, or with `-s` and the part of the value
  after the first colon. In both cases the shim splits the leader's pane, which
  it finds from `REX_BLOCK`, inherited from Claude's process.
- In tmux mode outside tmux, Claude does not refuse but starts its own hidden
  tmux server, `tmux -L claude-swarm-<pid>`. It did not run a `tmux` found in
  PATH, so a shim would have to replace the real `tmux` command. With the real
  tmux 3.8 it failed with "Could not determine pane count for swarm window". A
  tmux shim was rejected.
- Homebrew runs formula install steps in a sandbox that cannot read the home
  directory, and post-install steps in one that can write only Homebrew's own
  directories. The formula therefore cannot write shell or Claude settings, and
  `rex-claude-teams init` adds the Claude settings in one command after
  installation.
- Agent teams themselves are experimental and need
  `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`. Turning them on affects Claude beyond
  this package, so `rex-claude-teams init` asks on the terminal before it sets
  the variable.

An earlier version set `ITERM_SESSION_ID` with a `rex-it2 claude` launcher, a
shell function from `rex-it2 init`, and checked the setup with
`rex-it2 doctor`. Claude's `env` setting made all three unnecessary, so they
were removed. `rex-claude-teams init` uses `serde_json` with `preserve_order`, so
it does not reorder the user's settings.

## Names

Versions before 0.2.0 were called rex-it2. That name told how the package works
and not what it is for, so it became rex-claude-teams. Claude Code looks for a
command named `it2`, so the binary keeps that name. `rex-claude-teams` is a
symlink to it, made by the formula and by `install.sh`, so that people never
type `it2`. `it2 init` still works.

`formula_renames.json` maps the old formula name to the new one. A test with
Homebrew 7.0.21 on 2026-12-17 showed that the mapping alone does not move an
installed rex-it2, because tap trust does not follow a rename:

- `brew outdated` and `brew upgrade --dry-run` did not mention the package.
- `brew install zerosixty/tap/rex-claude-teams` trusted the new name but left the
  old installation in place.
- `brew upgrade rex-claude-teams` then migrated and upgraded it.

The changelog therefore gives both commands to people who have rex-it2.

## Command delivery

The shim uses variant B. It opens an ordinary Rex shell, then types the short
line ` exec /bin/sh '<file>'`. The line ends with a carriage return, which acts as
Enter, so one Rex call delivers it. `/bin/sh` reads the private file, which
deletes itself and then runs the POSIX command supplied by Claude. The command
itself stays out of terminal input.

Variant A cannot preserve the ordinary panel environment on the tested machine.
The comparison covers both the default login mode and `--interactive`, excluding
`REX_BLOCK`, `SHLVL`, `_`, `PWD`, and `OLDPWD`. Both modes differ from an ordinary
panel in PATH and session environment. Values and private snapshots are not
retained.

## Helper A verification

A minimal Rust `__pane` probe was tested against Rex 1.0.1, API revision 31, on
macOS arm64 on 2026-12-08. Both login and interactive modes ran a command with a
4096-byte payload, published immediately after split. Ctrl-U before publication
did not prevent execution. Both panes closed after the command finished.
Environment equivalence failed in both modes, so A is excluded.

All probe panes and private environment snapshots were removed after comparison.
The probe is a local build artifact rather than part of the package.

## Private command file

Each pane gets one file, `rex-claude-teams-<hex of the pane ID>.sh`, in TMPDIR.
It is created with `create_new` and mode 0600, so an existing file or symlink is
refused rather than followed. Pane IDs are unique and Claude runs one command in
each new pane, so the name needs no random part, and `session close` can remove a
file left by a `run` that was killed.

`run` waits up to 60 seconds for the file to disappear, because the typed line
waits until the new shell's startup files finish. On a timeout or a Rex error it
removes the file. A successful `run` confirms delivery, not the teammate's exit
status. If `session close` removed the file while `run` waited, `run` reports
delivery. Claude does not close a pane while its spawn is pending, and such a
pane is closing anyway. The code uses only std and `serde_json`, with no unsafe
blocks and no direct calls to system libraries.

## Teammate TERM_PROGRAM

Claude Code 2.1.339 builds the teammate command as `cd <dir> && env <Claude
variables> <absolute path to claude> <agent arguments>`. It does not set
TERM_PROGRAM, so a teammate gets the pane's own value even when the leader was
started with a different one. A live probe on 2026-12-08 confirmed this. The
shim therefore exports the leader's TERM_PROGRAM in the command file. Without an override both values are the same, so nothing changes.

Claude also builds the teammate command with an absolute path to its binary, so
shell functions named `claude` never run in teammate panes. Running the command
with `/bin/sh` instead of the pane's interactive shell therefore changes nothing
for the teammate.

## Process test coverage

Process tests run `it2` against a fixture Rex CLI. They cover the exact Rex
arguments, splitting the leader's pane when Claude names no Rex pane, invalid
split output, Rex errors, quoting of a 4096-byte command, the typed line in zsh
and bash, the leader's TERM_PROGRAM, refusal of an existing command file,
cleanup after send errors, an unread command's timeout, close of a pane that
already closed, refusal outside Rex, and `init` on a missing file, on an existing
file with other keys, on a symlinked file and on invalid JSON. They also cover
`init` through the `rex-claude-teams` symlink, and that `init` without a terminal
leaves agent teams off unless `--yes` is given. The question itself was checked
by hand in a Rex tab: Enter turned agent teams on. The command text is absent from the log
and from the Rex arguments recorded by the fixture.

## CI and release builds

CI and the release workflow run on Linux, because GitHub gave the 0.2.0 release
no macOS runner within 15 minutes. The release workflow builds both macOS
binaries with `cargo-zigbuild`. The Rust targets alone are not enough on Linux:
`cc` rejects the macOS options, and `rust-lld` finds no system library to link.
Zig brings a linker and stubs of that library. `MACOSX_DEPLOYMENT_TARGET` sets
macOS 11 as the oldest supported version, because this build otherwise asks for
macOS 15.

## Live e2e

`cargo test --test live -- --ignored --nocapture` passed on 2026-12-17 with Rex
1.0.1 (API revision 31) and Claude Code 2.1.351 on macOS arm64, against version
0.2.0 installed with `brew install zerosixty/tap/rex-claude-teams`, whose binary
was built on Linux. The test opens a background tab and starts plain Claude with
only the settings that `init` writes to a scratch HOME, passed with
`--settings`, and no shell setup. It reads files and Rex state rather than the
screen. 

- Both teammates have `backendType` `iterm2` and a `tmuxPaneId` of the form
  `block:<id>`, and `it2 session list` shows both.
- The first teammate opened right of the leader and the second below the first.
  The layout rects were [0, 0, 0.5, 1] for the leader, then [0.5, 0, 0.5, 0.5]
  and [0.5, 0.5, 0.5, 0.5].
- Both teammates got the leader's TERM_PROGRAM.
- Both teammates' messages reached the leader before the first `session close`,
  the last one 6.0 seconds before it.
- Both panes were gone from the pane list 0.05 seconds after the first close. There were two close calls, and every `it2` call exited 0.
- No command files were left in TMPDIR.

On 2026-12-08 the test also passed with Claude Code 2.1.339 against the `it2`
installed from the tap with `brew install zerosixty/tap/rex-it2`. Two runs of the
test in parallel that day, each with its own leader in its own background tab,
also passed on a release build. Each leader's teammates opened in its own tab,
while focus stayed in a third tab. A leader started from a
custom shell function that sets `ITERM_SESSION_ID` and `TERM_PROGRAM` itself
also worked with the installed `it2`, and its teammate got that
`TERM_PROGRAM`. The x86_64 release binary ran `--version` and `init` under
Rosetta; the live test ran on arm64 only.

The first live runs found that `session close` failed with Rex exit status 3
when a teammate pane had already closed itself. Close now treats a pane that is
no longer listed as closed.

Two details differ from the original plan. The work directory is under
`target/tmp` rather than a `mkdtemp` directory, so teammates write inside the
trusted project. Delivery is read from the leader's session transcript rather
than its inbox file, because Claude empties the inbox once the leader reads it.
