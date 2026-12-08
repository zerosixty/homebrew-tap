class RexIt2 < Formula
  desc "Claude Code teammate panes in Rex"
  homepage "https://github.com/zerosixty/homebrew-tap"
  version "0.1.0"
  license "MIT"

  depends_on :macos

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/zerosixty/homebrew-tap/releases/download/rex-it2-v0.1.0/rex-it2-aarch64-apple-darwin.tar.gz"
      sha256 "bdb3987c8e42fc5e9d1691954cce690fd7a304d77e857e9c77bd8b6de000504a"
    else
      url "https://github.com/zerosixty/homebrew-tap/releases/download/rex-it2-v0.1.0/rex-it2-x86_64-apple-darwin.tar.gz"
      sha256 "4f47e4c0f785eabcdb14e077ed6ad4fc587c8a925992dd8881cf3f771b6b3b38"
    end
  end

  def install
    bin.install "it2"
  end

  def caveats
    <<~EOS
      Run this once to add the Claude Code settings rex-it2 needs:
        it2 init
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/it2 --version")
  end
end
