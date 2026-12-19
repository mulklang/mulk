class Mulk < Formula
  desc "Memory-safe systems language for robotics, real-time and zero-trust code"
  homepage "https://github.com/mulklang/mulk"
  version "0.1.0-alpha.6"
  license any_of: ["Apache-2.0", "MIT"]

  on_macos do
    on_arm do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "a1afeb4ff09c2e7ef424d1be8b00f0476e4ab3c9c8dd82d634fda87e48ac3a9f"
    end
    on_intel do
      odie "No prebuilt Mulk release for Intel macOS yet; build from source: https://github.com/mulklang/mulk#option-3--build-from-source-any-platform-with-rust"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "204c94342b1603b97d6af5261880b2d627e8c0f5bf8f60c2159a18a5540f283a"
    end
    on_arm do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "8876b89b9d8bf94dbe4d72b0cd0f24fde620d9c7a3a70c0a904cfd0358af8267"
    end
  end

  def install
    bin.install "bin/mulk"
    bin.install "bin/mulk-lsp"
    (share/"mulk/std").install Dir["share/mulk/std/*"]
    (share/"mulk/compiler").install Dir["share/mulk/compiler/*"] if Dir.exist?("share/mulk/compiler")
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/mulk --version")
    system bin/"mulk", "new", "hello_brew"
    system bin/"mulk", "check", "hello_brew/src/main.mlk"
  end
end
