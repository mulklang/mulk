#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${MULK_VERSION:-0.1.0-alpha.6}"
OUT_DIR="$ROOT_DIR/dist"
STAGE_ONLY=0
SKIP_BUILD=0
TARGET=""

UNAME_M="$(uname -m)"
case "$UNAME_M" in
  x86_64|amd64)  ARCH="amd64" ;;
  aarch64|arm64) ARCH="arm64" ;;
  *)             ARCH="$UNAME_M" ;;
esac

for arg in "$@"; do
  case "$arg" in
    --arch=*)     ARCH="${arg#--arch=}" ;;
    --version=*)  VERSION="${arg#--version=}" ;;
    --target=*)   TARGET="${arg#--target=}" ;;
    --out-dir=*)  OUT_DIR="${arg#--out-dir=}" ;;
    --stage-only) STAGE_ONLY=1 ;;
    --skip-build) SKIP_BUILD=1 ;;
    -h|--help)
      cat <<'EOF'
Usage: scripts/build-deb.sh [--arch=amd64|arm64] [--version=0.1.0-alpha.6] [--target=TRIPLE] [--out-dir=dist] [--stage-only] [--skip-build]
Builds a clean Ubuntu/Debian .deb package containing mulk, mulk-lsp, and std/.
EOF
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 1
      ;;
  esac
done

DEB_VERSION="$(printf '%s' "$VERSION" | tr '-' '~')"
if [ -n "$TARGET" ]; then
  CARGO_TARGET_ARGS=(--target "$TARGET")
  BIN_DIR="$ROOT_DIR/stage0/target/$TARGET/release"
else
  CARGO_TARGET_ARGS=()
  BIN_DIR="$ROOT_DIR/stage0/target/release"
fi

if [ "$SKIP_BUILD" -eq 0 ]; then
  cargo build --manifest-path "$ROOT_DIR/stage0/Cargo.toml" --release --workspace "${CARGO_TARGET_ARGS[@]}"
fi

# File name uses only characters GitHub keeps in release asset names (it rewrites `~` to `.`,
# which broke `sha256sum -c` against our .sha256 files). The control `Version:` keeps `~` so
# dpkg still orders pre-releases before the final release.
FILE_VERSION="$(printf '%s' "$VERSION" | tr -c 'A-Za-z0-9._-' '-')"
PKG_BASENAME="mulk_${FILE_VERSION}_${ARCH}"
STAGE_DIR="$OUT_DIR/${PKG_BASENAME}_root"
DEB_PATH="$OUT_DIR/${PKG_BASENAME}.deb"

rm -rf "$STAGE_DIR"
mkdir -p \
  "$STAGE_DIR/DEBIAN" \
  "$STAGE_DIR/usr/local/bin" \
  "$STAGE_DIR/usr/local/share/mulk" \
  "$STAGE_DIR/usr/local/share/doc/mulk"

cp "$BIN_DIR/mulk" "$STAGE_DIR/usr/local/bin/mulk"
cp "$BIN_DIR/mulk-lsp" "$STAGE_DIR/usr/local/bin/mulk-lsp"
chmod 755 "$STAGE_DIR/usr/local/bin/mulk" "$STAGE_DIR/usr/local/bin/mulk-lsp"

cp -R "$ROOT_DIR/std" "$STAGE_DIR/usr/local/share/mulk/std"
cp -R "$ROOT_DIR/compiler" "$STAGE_DIR/usr/local/share/mulk/compiler"
cp "$ROOT_DIR/LICENSE-APACHE" "$ROOT_DIR/LICENSE-MIT" "$ROOT_DIR/README.md" "$ROOT_DIR/docs.md" "$STAGE_DIR/usr/local/share/doc/mulk/"

INSTALLED_KB="$(du -sk "$STAGE_DIR/usr" | awk '{print $1}')"

cat > "$STAGE_DIR/DEBIAN/control" <<EOF
Package: mulk
Version: ${DEB_VERSION}
Section: devel
Priority: optional
Architecture: ${ARCH}
Maintainer: Mulk Authors <maintainers@mulk.dev>
Installed-Size: ${INSTALLED_KB}
Depends: libc6, ca-certificates, libsqlite3-0, libssl3 | libssl3t64 | libssl1.1
Recommends: clang | gcc
Homepage: https://mulk.dev
Description: Mulk systems, AI, and production server programming language toolchain
 Zero-runtime-bloat ahead-of-time compiler (mulk), Language Server (mulk-lsp),
 and full cloud-agnostic standard library (std) with native TLS 1.3, HTTP,
 PostgreSQL, SQLite, Redis, MongoDB, OIDC/JWKS, and OTLP telemetry.
EOF
chmod 644 "$STAGE_DIR/DEBIAN/control"

if [ "$STAGE_ONLY" -eq 1 ]; then
  echo "Staged Debian root: $STAGE_DIR"
  exit 0
fi

rm -f "$DEB_PATH"
if command -v dpkg-deb >/dev/null 2>&1; then
  dpkg-deb --build --root-owner-group "$STAGE_DIR" "$DEB_PATH"
else
  # Portable ar+tar fallback when packaging from macOS/BSD hosts
  WORK_TMP="$(mktemp -d)"
  trap 'rm -rf "$WORK_TMP"' EXIT
  printf "2.0\n" > "$WORK_TMP/debian-binary"
  tar -czf "$WORK_TMP/control.tar.gz" -C "$STAGE_DIR/DEBIAN" .
  tar --exclude=./DEBIAN -czf "$WORK_TMP/data.tar.gz" -C "$STAGE_DIR" usr
  ar rcs "$DEB_PATH" "$WORK_TMP/debian-binary" "$WORK_TMP/control.tar.gz" "$WORK_TMP/data.tar.gz"
fi

if command -v sha256sum >/dev/null 2>&1; then
  (cd "$OUT_DIR" && sha256sum "${PKG_BASENAME}.deb" > "${PKG_BASENAME}.deb.sha256")
else
  (cd "$OUT_DIR" && shasum -a 256 "${PKG_BASENAME}.deb" > "${PKG_BASENAME}.deb.sha256")
fi

rm -rf "$STAGE_DIR"
echo "Created package : $DEB_PATH"
echo "Created checksum: ${DEB_PATH}.sha256"
