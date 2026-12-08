# rex-it2

Claude Code agent teams in [Rex](https://www.superlogical.com/rex). Each teammate opens as a Rex pane next to the leader, and the pane closes when the teammate stops.

## Install

```bash
brew install zerosixty/tap/rex-it2 && it2 init
```

`it2 init` adds two keys to `~/.claude/settings.json` and leaves everything else in it as it was:

```json
{
  "teammateMode": "iterm2",
  "env": { "ITERM_SESSION_ID": "rex" }
}
```

Claude Code uses this teammate mode only when `ITERM_SESSION_ID` is set, and any value works. Nothing else needs to be set up.

Without Homebrew, this installs `it2` to `~/.local/bin` and runs `it2 init`:

```bash
curl -fsSL https://raw.githubusercontent.com/zerosixty/homebrew-tap/master/install.sh | sh
```

Requires macOS with [Rex](https://www.superlogical.com/rex) and Claude Code. Tested with Rex 1.0.1 and Claude Code 2.1.339.

## Usage

Run `claude` in a Rex tab and ask it to start named teammates. The first teammate opens to the right of the leader, and each next one opens below the previous one.

The leader can end its turn while teammates work, and their messages arrive in a later turn. Ask Claude to stop the teammates after their messages have arrived. Their panes then close.

## How it works

Claude Code's iTerm2 teammate mode opens and controls panes through a command named `it2`. This package installs its own `it2`, which does the same with Rex panes through the Rex CLI. It runs only on macOS inside Rex and assumes iTerm2 is not installed.

Technical details are in [docs/reference.md](docs/reference.md) and [docs/design.md](docs/design.md).

## License

MIT. Independent of Anthropic, Superlogical, and iTerm2. Inspired by [wezcld](https://github.com/afewyards/wezcld).
