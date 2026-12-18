class Mulk < Formula
  desc "Memory-safe systems language for robotics, real-time and zero-trust code"
  homepage "https://github.com/mulklang/mulk"
  version "0.1.0-alpha.6"
  license any_of: ["Apache-2.0", "MIT"]

  on_macos do
    on_arm do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "890cb55afbbd84338a9551ca58ef733a1d699d657f04a43d87bf704ead3d59ef"
    end
    on_intel do
      odie "No prebuilt Mulk release for Intel macOS yet; build from source: https://github.com/mulklang/mulk#option-3--build-from-source-any-platform-with-rust"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "afdfc8ddbc1120e362a5311699480e7dc6e0e5dd0719c1a9c12bc8615df109f8"
    end
    on_arm do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "0e980c00f4b37d48781b70d3b920ad79055be922792a23695beb78e029c3519d"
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
