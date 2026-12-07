class Mulk < Formula
  desc "One-sight bare-metal programming language for Robotics, Physical AI, and Zero-Trust Security"
  homepage "https://mulklang.org"
  version "0.1.0-alpha.2"
  license any_of: ["Apache-2.0", "MIT"]

  on_macos do
    on_arm do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-aarch64-apple-darwin.tar.gz"
    end
    on_intel do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-x86_64-apple-darwin.tar.gz"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-x86_64-unknown-linux-gnu.tar.gz"
    end
    on_arm do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-aarch64-unknown-linux-gnu.tar.gz"
    end
  end

  def install
    bin.install "bin/mulk"
    bin.install "bin/mulk-lsp"
    (pkgshare/"std").install Dir["share/mulk/std/*"]
  end

  test do
    system "#{bin}/mulk", "version"
    system "#{bin}/mulk", "init", "hello_brew"
    system "#{bin}/mulk", "check", "hello_brew/src/main.mlk"
  end
end
