#!/usr/bin/env bash
# scripts/update-homebrew-formula.sh
# Updates version and SHA-256 checksums in packaging/homebrew/mulk.rb from a
# release dist directory containing *.tar.gz.sha256 files.
set -euo pipefail

if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
  echo "Usage: $0 <version> <dist-dir> [formula-path]" >&2
  exit 2
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${1#v}"
DIST_DIR="$2"
FORMULA_PATH="${3:-$ROOT_DIR/packaging/homebrew/mulk.rb}"

read_sha256() {
  local target="$1"
  local file="${DIST_DIR}/mulk-${VERSION}-${target}.tar.gz.sha256"
  if [ ! -f "$file" ]; then
    echo "update-homebrew-formula: missing checksum file: $file" >&2
    exit 1
  fi
  local hash
  hash="$(awk '{print $1; exit}' "$file")"
  if [[ ! "$hash" =~ ^[0-9a-fA-F]{64}$ ]]; then
    echo "update-homebrew-formula: invalid SHA-256 in $file: '$hash'" >&2
    exit 1
  fi
  printf '%s' "$hash" | tr '[:upper:]' '[:lower:]'
}

SHA_MAC_ARM="$(read_sha256 "aarch64-apple-darwin")"
SHA_LINUX_X64="$(read_sha256 "x86_64-unknown-linux-gnu")"
SHA_LINUX_ARM="$(read_sha256 "aarch64-unknown-linux-gnu")"

mkdir -p "$(dirname "$FORMULA_PATH")"
cat > "$FORMULA_PATH" <<EOF
class Mulk < Formula
  desc "Memory-safe systems language for robotics, real-time and zero-trust code"
  homepage "https://github.com/mulklang/mulk"
  version "${VERSION}"
  license any_of: ["Apache-2.0", "MIT"]

  on_macos do
    on_arm do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "${SHA_MAC_ARM}"
    end
    on_intel do
      odie "No prebuilt Mulk release for Intel macOS yet; build from source: https://github.com/mulklang/mulk#option-3--build-from-source-any-platform-with-rust"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "${SHA_LINUX_X64}"
    end
    on_arm do
      url "https://github.com/mulklang/mulk/releases/download/v#{version}/mulk-#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "${SHA_LINUX_ARM}"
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
EOF

if command -v ruby >/dev/null 2>&1; then
  ruby -c "$FORMULA_PATH" >/dev/null
fi

echo "Updated Homebrew formula: $FORMULA_PATH (version=$VERSION)"
