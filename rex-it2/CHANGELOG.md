# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-08

### Added
- Initial release of rex-it2
- `it2` shim for Claude Code teammate protocol in Rex
- Variant B command delivery via shell `source` loader
- `rex-it2 claude` launcher with automatic `--teammate-mode iterm2`
- `rex-it2 init` for zsh, bash, fish shell functions
- `rex-it2 doctor` with OK/WARN/FAIL verification
- Private command state in `$TMPDIR/rex-it2-<uid>` with 0700/0600 permissions
- Logging via `REX_IT2_LOG` with safe argument handling

### Security
- State directory symlink and permission validation
- Command file symlink rejection
- Atomic file publication via rename
- No command text in logs or argv