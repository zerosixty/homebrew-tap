# Command delivery in Rex

This document explains the command delivery choice and records local verification.

## Use the interactive panel environment

The shim uses variant B. It opens an ordinary Rex shell, then sends a short
`source` command for a private loader. The loader executes `/bin/sh` to run the
POSIX command supplied by Claude. The command itself stays out of terminal input.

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

## Private command state

The state directory is `$TMPDIR/rex-it2-<uid>` with mode 0700 and the current
user as owner. Directory operations use an open descriptor. Files are created
exclusively with mode 0600, and symlinks are rejected rather than followed.
Complete files are published by atomic rename. `libc` supplies the Unix descriptor
operations and effective user ID, while `serde_json` parses Rex responses.

Each delivery has a random filename and an exclusive pane lock, so delayed input
cannot read a later delivery's command. The source loader replaces the panel
shell with `/bin/sh`. The command file removes itself and the loader before
executing the supplied command. `run` waits for reading for up to 10 seconds,
then removes unread state on timeout. Send errors and `session close` also clean
up state. A successful `run` confirms delivery, not the teammate's exit status.

## Production shim verification

The release binary was invoked through an `it2` symlink without a TTY on
2026-12-08. Listing contained the leader's full block ID. Split, Ctrl-U, and run
were sent without a startup pause, and `rex capture` confirmed the full 4096-byte
payload. `TERM_PROGRAM` matched the ordinary Rex panel. Closing a panel running
`sleep 60` took 0.030 seconds, and a completed command also closed its own panel.

Private state was empty after reading, failed input delivery, and closing.
Process tests also cover an unread command's timeout and close before reading.
The command text was absent from the log and from the Rex argv recorded by the
fixture. Test panels and private snapshots were removed.

## Launcher and shell init verification

Process tests confirm that the launcher preserves user arguments and
`TERM_PROGRAM`, respects both forms of `--teammate-mode`, and leaves the original
environment and arguments intact outside Rex. Links to the shim are skipped when
finding Claude, including hard links. The release launcher prints Claude Code
2.1.337's version in a Rex block.

A fresh zsh in Rex shows the generated function through `whence -f claude`.
Fresh zsh and bash processes verify argument forwarding and the `TERM_PROGRAM`
guard. Their syntax checks pass, and both shells execute the source loader's
POSIX command. Fish init and loader execution remain unverified because fish is
not installed.

## Temporary dev installation

The existing shim was inspected and copied to an exclusive backup before
replacement. Both dev names resolve to the release binary in the login zsh PATH,
and `it2 session list` succeeds with the Rex session ID set. Permanent shell
startup files are unchanged. Backup contents are verified by SHA-256.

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

## Verification status

The fresh-session teammate e2e and final restoration of the temporary dev
installation are pending. Fish remains unverified.
