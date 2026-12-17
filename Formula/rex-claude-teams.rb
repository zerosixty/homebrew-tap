class RexClaudeTeams < Formula
  desc "Claude Code teammate panes in Rex"
  homepage "https://github.com/zerosixty/homebrew-tap"
  license "MIT"
  revision 1

  depends_on :macos

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/zerosixty/homebrew-tap/releases/download/rex-it2-v0.1.1/rex-it2-aarch64-apple-darwin.tar.gz"
      sha256 "1612f157838770a029e787c3ac85fa08b2bc3f592859360c985c387d95b7c1be"
    else
      url "https://github.com/zerosixty/homebrew-tap/releases/download/rex-it2-v0.1.1/rex-it2-x86_64-apple-darwin.tar.gz"
      sha256 "e038a96bec1475f900fa46fb752a347abec62426ff3fedc1d1b722f08773a482"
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
