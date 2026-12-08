class RexIt2 < Formula
  desc "Claude Code teammate panes in Rex"
  homepage "https://github.com/zerosixty/homebrew-tap"
  version "0.1.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/zerosixty/homebrew-tap/releases/download/rex-it2-v0.1.0/rex-it2-aarch64-apple-darwin.tar.gz"
      sha256 "REPLACE_ARM64_SHA256"
    else
      url "https://github.com/zerosixty/homebrew-tap/releases/download/rex-it2-v0.1.0/rex-it2-x86_64-apple-darwin.tar.gz"
      sha256 "REPLACE_X86_64_SHA256"
    end
  end

  license "MIT"

  def install
    bin.install "rex-it2"
    bin.install_symlink "rex-it2" => "it2"
  end

  def caveats
    <<~EOS
      Add to your shell rc-file (zsh/bash/fish):
        eval "$(rex-it2 init zsh)"

      Then open a new Rex block and run `claude`.

      Verify with:
        rex-it2 doctor
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/rex-it2 --version")
  end
end