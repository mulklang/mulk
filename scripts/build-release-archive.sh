#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${1:-0.1.0-alpha.6}"
OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"

case "${OS}:${ARCH}" in
  darwin:arm64|darwin:aarch64) DEFAULT_TARGET="aarch64-apple-darwin" ;;
  darwin:x86_64)               DEFAULT_TARGET="x86_64-apple-darwin" ;;
  linux:x86_64|linux:amd64)    DEFAULT_TARGET="x86_64-unknown-linux-gnu" ;;
  linux:aarch64|linux:arm64)   DEFAULT_TARGET="aarch64-unknown-linux-gnu" ;;
  *)                           DEFAULT_TARGET="${ARCH}-${OS}" ;;
esac

TARGET="${2:-$DEFAULT_TARGET}"
OUT_DIR="${3:-$ROOT_DIR/dist}"
PKG_NAME="mulk-${VERSION}-${TARGET}"
STAGE_DIR="$OUT_DIR/$PKG_NAME"
ARCHIVE_PATH="$OUT_DIR/${PKG_NAME}.tar.gz"

echo "Building Mulk release archive for ${TARGET} (${VERSION})..."
cargo build --manifest-path "$ROOT_DIR/stage0/Cargo.toml" --release --workspace

rm -rf "$STAGE_DIR"
mkdir -p "$STAGE_DIR/bin" "$STAGE_DIR/share/mulk" "$OUT_DIR"

cp "$ROOT_DIR/stage0/target/release/mulk" "$STAGE_DIR/bin/mulk"
cp "$ROOT_DIR/stage0/target/release/mulk-lsp" "$STAGE_DIR/bin/mulk-lsp"
chmod 755 "$STAGE_DIR/bin/mulk" "$STAGE_DIR/bin/mulk-lsp"

cp -R "$ROOT_DIR/std" "$STAGE_DIR/share/mulk/std"
cp -R "$ROOT_DIR/compiler" "$STAGE_DIR/share/mulk/compiler"
cp "$ROOT_DIR/LICENSE-APACHE" "$STAGE_DIR/LICENSE-APACHE"
cp "$ROOT_DIR/LICENSE-MIT" "$STAGE_DIR/LICENSE-MIT"
cp "$ROOT_DIR/README.md" "$STAGE_DIR/README.md"
cp "$ROOT_DIR/CHANGELOG.md" "$STAGE_DIR/CHANGELOG.md"
cp "$ROOT_DIR/ROADMAP.md" "$STAGE_DIR/ROADMAP.md"
cp "$ROOT_DIR/docs.md" "$STAGE_DIR/docs.md"

tar -czf "$ARCHIVE_PATH" -C "$OUT_DIR" "$PKG_NAME"

if command -v sha256sum >/dev/null 2>&1; then
  (cd "$OUT_DIR" && sha256sum "${PKG_NAME}.tar.gz" > "${PKG_NAME}.tar.gz.sha256")
else
  (cd "$OUT_DIR" && shasum -a 256 "${PKG_NAME}.tar.gz" > "${PKG_NAME}.tar.gz.sha256")
fi

rm -rf "$STAGE_DIR"
echo "Created archive : $ARCHIVE_PATH"
echo "Created checksum: ${ARCHIVE_PATH}.sha256"
