class RexClaudeTeams < Formula
  desc "Claude Code teammate panes in Rex"
  homepage "https://github.com/zerosixty/homebrew-tap"
  license "MIT"

  depends_on :macos

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/zerosixty/homebrew-tap/releases/download/rex-claude-teams-v0.2.0/rex-claude-teams-aarch64-apple-darwin.tar.gz"
      sha256 "7ff1f01897f4aac440d9d7a373f79a39b4388946f6b6870d491a91d3ba5168fb"
    else
      url "https://github.com/zerosixty/homebrew-tap/releases/download/rex-claude-teams-v0.2.0/rex-claude-teams-x86_64-apple-darwin.tar.gz"
      sha256 "34c406132926508d4921c19f298a3cd32190c3380c757d0fbaa4adb0cad86bca"
    end
  end

  def install
    bin.install "it2"
    # Claude Code calls it2. People run the same binary as rex-claude-teams.
    bin.install_symlink "it2" => "rex-claude-teams"
  end

  def caveats
    <<~EOS
      Run this once to add the Claude Code settings rex-claude-teams needs:
        rex-claude-teams init
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/rex-claude-teams --version")
  end
end
