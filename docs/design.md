# Command delivery in Rex

This document explains the command delivery choice and records local verification.

## Use the interactive panel environment

The shim uses variant B. It opens an ordinary Rex shell, then types the short
line ` exec /bin/sh '<file>'`. `/bin/sh` reads the private file, which deletes
itself and then runs the POSIX command supplied by Claude. The command itself
stays out of terminal input.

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

Each pane gets one file, `rex-it2-<hex of the pane ID>.sh`, in TMPDIR. It is
created with `create_new` and mode 0600, so an existing file or symlink is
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
shim therefore exports the leader's TERM_PROGRAM in the command file. With the
`init` function both values are the same, so nothing changes.

## Process test coverage

Process tests run the shim against a fixture Rex CLI. They cover the exact Rex
arguments, invalid split output, Rex errors, quoting of a 4096-byte command,
the typed line in zsh and bash, the leader's TERM_PROGRAM, refusal of an
existing command file, cleanup after send errors, an unread command's timeout,
and close of a pane that already closed. The command text is absent from the
log and from the Rex arguments recorded by the fixture.

## Launcher and shell init verification

Process tests confirm that the launcher preserves user arguments and
`TERM_PROGRAM`, respects both forms of `--teammate-mode`, and leaves the original
environment and arguments intact outside Rex. Links to the shim are skipped when
finding Claude, including hard links. The release launcher prints Claude Code
2.1.337's version in a Rex block.

A fresh zsh in Rex shows the generated function through `whence -f claude`.
Fresh zsh and bash processes verify argument forwarding and the `TERM_PROGRAM`
guard. Their syntax checks pass, and both shells run the typed `exec /bin/sh` line. Fish init and loader execution remain unverified because fish is
not installed.

## Temporary dev installation

The existing shim was inspected and copied to an exclusive backup before
replacement. Both dev names resolve to the release binary in the login zsh PATH,
and `it2 session list` succeeds with the Rex session ID set. Permanent shell
startup files are unchanged. Backup contents are verified by SHA-256.

After the final live e2e, the `rex-it2` dev link was removed and the original
`it2` was restored from its backup. `cmp` confirms that the restored file and
both backups are identical, and the login zsh resolves `it2` to it again. Until
Homebrew installs the package, doctor reports FAIL for `login it2` on this
machine, and the live e2e cannot run there.

## Doctor verification

Doctor on the dev installation reports the current Rex block, successful listing,
package discovery in the login shell, Claude Code 2.1.337, and the backend markers
as OK. A login zsh with a foreign `it2` first in PATH produces FAIL and exit 1.
The ordinary dev installation exits 0 with WARN for the parent shell function,
which a child process cannot verify. Marker presence is only a static check.

Process tests also confirm WARN for missing backend markers and unknown settings,
and for settings that select tmux or in-process. WARN does not mean complete
compatibility. The dev links were restored from a verified backup when linting
failed, then reinstalled after the corrected build passed linting.

## Live e2e

`cargo test --test live -- --ignored --nocapture` passed on 2026-12-08 on the
final shim, with Rex 1.0.1 (API revision 31) and Claude Code 2.1.339 on macOS
arm64. The test opens a background tab, loads `rex-it2 init zsh`, starts Claude
with a fixed task and two named teammates, and reads files and Rex state rather
than the screen.

- A new tab shows the init function with `whence -f claude`:
  `command rex-it2 claude "$@"`.
- Both teammates have `backendType` `iterm2` and a `tmuxPaneId` of the form
  `block:<id>`, and `it2 session list` shows both.
- The first teammate opened right of the leader and the second below the first.
  The layout rects were [0, 0, 0.5, 1] for the leader, then [0.5, 0, 0.5, 0.5]
  and [0.5, 0.5, 0.5, 0.5].
- Both teammates got the leader's TERM_PROGRAM.
- Both teammates' messages reached the leader before the first `session close`,
  the last one 8.7 to 10.0 seconds before it in the runs on the final shim.
- Both panes were gone from the pane list 0.07 to 1.07 seconds after the first
  close. There were two close calls, and every `it2` call exited 0.
- No command files were left in TMPDIR.

The first live runs found that `session close` failed with Rex exit status 3
when a teammate pane had already closed itself. Close now treats a pane that is
no longer listed as closed.

Two details differ from the plan. The work directory is under `target/tmp`
rather than a `mkdtemp` directory, so teammates write inside the trusted
project. Delivery is read from the leader's session transcript rather than its
inbox file, because Claude empties the inbox once the leader reads it.

Fish remains unverified.
