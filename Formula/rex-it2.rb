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
    bin.install "rex-it2"
    bin.install_symlink "rex-it2" => "it2"
  end

  def caveats
    <<~EOS
      Add the line for your shell to its rc-file:
        zsh:  eval "$(rex-it2 init zsh)"
        bash: eval "$(rex-it2 init bash)"
        fish: rex-it2 init fish | source

      Then open a new Rex tab and run `claude`.

      Verify with:
        rex-it2 doctor
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/rex-it2 --version")
  end
end
