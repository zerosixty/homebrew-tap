# rex-it2

Split panes for Claude Code [agent teams](https://code.claude.com/docs/en/agent-teams) in [Rex](https://www.superlogical.com/rex).

With agent teams, one Claude Code session, the lead, starts teammates that work in parallel and message each other. Claude Code can give each teammate its own [split pane](https://code.claude.com/docs/en/agent-teams#choose-a-display-mode), but only in tmux or iTerm2. In other terminals the teammates run inside the lead's terminal. rex-it2 adds split panes to Rex: each teammate opens as a Rex pane next to the lead, and the pane closes when the teammate stops.

## Install

```bash
brew install zerosixty/tap/rex-it2 && it2 init
```

`it2 init` updates `~/.claude/settings.json` and keeps everything else in it:

- It sets `teammateMode` to `iterm2`, the split-pane mode that rex-it2 serves.
- It sets `env.ITERM_SESSION_ID`. Without it, Claude Code does not use that mode. Any value works.
- It asks before turning on agent teams with `env.CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS`, because they are experimental and off by default.

Without Homebrew, this installs `it2` to `~/.local/bin` and runs `it2 init`:

```bash
curl -fsSL https://raw.githubusercontent.com/zerosixty/homebrew-tap/master/install.sh | sh
```

Requires macOS, Rex and Claude Code. Tested with Rex 1.0.1 and Claude Code 2.1.339.

## Usage

Start `claude` in a Rex tab and ask it to create an agent team or to spawn named teammates. The first teammate opens to the right of the lead, and each next one opens below the previous one.

The lead can end its turn while teammates work, and their messages arrive in a later turn. Ask the lead to shut the teammates down after their messages have arrived. Their panes then close.

## How it works

In split-pane mode on iTerm2, Claude Code opens and controls teammate panes through iTerm2's `it2` command. rex-it2 installs its own `it2`, which does the same with Rex panes through the Rex CLI. It therefore assumes iTerm2 itself is not installed.

Technical details are in [docs/reference.md](docs/reference.md) and [docs/design.md](docs/design.md).

## License

MIT. Independent of Anthropic, Superlogical, and iTerm2. Inspired by [wezcld](https://github.com/afewyards/wezcld).
