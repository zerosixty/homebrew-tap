# rex-it2

Opens Claude Code teammates as panes in [Rex](https://www.superlogical.com/rex).

Claude Code agent teams can show each teammate in its own terminal pane, but only in tmux or iTerm2. rex-it2 does the same in Rex: each named teammate gets its own Rex pane next to the leader, and the pane closes when the teammate stops.

## Installation

```bash
brew install zerosixty/tap/rex-it2
```

Add the line for your shell to its rc-file:

```bash
eval "$(rex-it2 init zsh)"    # zsh
eval "$(rex-it2 init bash)"   # bash
rex-it2 init fish | source    # fish
```

Open a new Rex tab and check the setup:

```bash
rex-it2 doctor
```

If doctor reports that another `it2` comes first in your PATH, remove that one.

## Usage

Run `claude` in a Rex tab and ask it to start named teammates. The first teammate opens to the right of the leader, and each next one opens below the previous one.

The leader can end its turn while teammates work, and their messages arrive in a later turn. Ask Claude to stop the teammates after their messages have arrived. Their panes then close.

If your rc-file already defines its own `claude` function for Rex, call `command rex-it2 claude "$@"` inside it instead of adding the `init` line.

## How it works

Claude Code drives iTerm2 panes through a command named `it2`. This package installs its own `it2`, which does the same with Rex panes, and a `claude` launcher that turns that mode on inside Rex. It runs only on macOS, where Rex runs, and assumes iTerm2 is not installed.

Technical details are in [docs/reference.md](../docs/reference.md) and [docs/design.md](../docs/design.md).

## License

MIT. Independent of Anthropic, Superlogical, and iTerm2. Inspired by [wezcld](https://github.com/afewyards/wezcld).
