class RexIt2 < Formula
  desc "Claude Code teammate panes in Rex"
  homepage "https://github.com/zerosixty/homebrew-tap"
  version "0.1.0"
  license "MIT"

  depends_on :macos

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/zerosixty/homebrew-tap/releases/download/rex-it2-v0.1.0/rex-it2-aarch64-apple-darwin.tar.gz"
      sha256 "REPLACE_ARM64_SHA256"
    else
      url "https://github.com/zerosixty/homebrew-tap/releases/download/rex-it2-v0.1.0/rex-it2-x86_64-apple-darwin.tar.gz"
      sha256 "REPLACE_X86_64_SHA256"
    end
  end

  def install
    bin.install "it2"
  end

  def caveats
    <<~EOS
      Add these keys to ~/.claude/settings.json, merged with what is already there:
        "teammateMode": "iterm2",
        "env": { "ITERM_SESSION_ID": "rex" }
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/it2 --version")
  end
end
