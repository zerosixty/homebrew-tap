#!/bin/sh
# Installs rex-claude-teams on macOS without Homebrew:
#   curl -fsSL https://raw.githubusercontent.com/zerosixty/homebrew-tap/master/install.sh | sh
# Set REX_CLAUDE_TEAMS_BIN_DIR to install somewhere other than ~/.local/bin.
set -eu

repo=zerosixty/homebrew-tap
bin_dir=${REX_CLAUDE_TEAMS_BIN_DIR:-$HOME/.local/bin}

[ "$(uname -s)" = Darwin ] || { echo "rex-claude-teams: Rex runs on macOS only" >&2; exit 1; }
case "$(uname -m)" in
  arm64) arch=aarch64 ;;
  x86_64) arch=x86_64 ;;
  *) echo "rex-claude-teams: unsupported CPU $(uname -m)" >&2; exit 1 ;;
esac

asset="rex-claude-teams-$arch-apple-darwin.tar.gz"
url="https://github.com/$repo/releases/latest/download/$asset"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

curl -fsSL -o "$tmp/$asset" "$url"
curl -fsSL -o "$tmp/$asset.sha256" "$url.sha256"
(cd "$tmp" && shasum -a 256 -c "$asset.sha256" >/dev/null) || {
  echo "rex-claude-teams: the download does not match its checksum" >&2
  exit 1
}
tar -xzf "$tmp/$asset" -C "$tmp" it2
mkdir -p "$bin_dir"
install -m 0755 "$tmp/it2" "$bin_dir/it2"
# Claude Code calls it2. People run the same binary as rex-claude-teams.
ln -sf it2 "$bin_dir/rex-claude-teams"
echo "Installed $bin_dir/rex-claude-teams and $bin_dir/it2 ($("$bin_dir/it2" --version))"

# Under curl | sh the script is stdin, so ask on the terminal when there is one.
if (: </dev/tty) 2>/dev/null; then
  "$bin_dir/rex-claude-teams" init </dev/tty
else
  "$bin_dir/rex-claude-teams" init
fi

# Claude Code looks for it2 through the login shell.
found=$("${SHELL:-/bin/zsh}" -lc 'command -v it2' 2>/dev/null | tail -n 1 || true)
if [ "$found" != "$bin_dir/it2" ]; then
  echo "Your login shell finds it2 at: ${found:-nowhere}"
  echo "Put $bin_dir first in PATH in your shell's login files so Claude Code uses this it2."
fi
