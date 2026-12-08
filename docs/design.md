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

## Verification status

Production shim verification, doctor checks, and the fresh-session teammate e2e
are pending. Fish syntax is unverified because fish is not installed.
