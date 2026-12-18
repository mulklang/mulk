#!/usr/bin/env bash
set -euo pipefail

# Mulk Installer (macOS & Linux)
# Supports:
#   curl -fsSL https://raw.githubusercontent.com/mulklang/mulk/master/scripts/install.sh | bash
#   ./scripts/install.sh --local dist/mulk-0.1.0-alpha.6-aarch64-apple-darwin.tar.gz
#   ./scripts/install.sh --from-source

INSTALL_DIR="${MULK_INSTALL:-$HOME/.mulk}"
REPO="${MULK_REPO:-mulklang/mulk}"
VERSION="${MULK_VERSION:-latest}"
LOCAL_ARCHIVE=""
FROM_SOURCE=0
MODIFY_PATH="${MULK_NO_MODIFY_PATH:-0}"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --local)
      LOCAL_ARCHIVE="${2:-}"
      shift 2
      ;;
    --from-source)
      FROM_SOURCE=1
      shift 1
      ;;
    --prefix)
      INSTALL_DIR="${2:-}"
      shift 2
      ;;
    --no-modify-path)
      MODIFY_PATH=1
      shift 1
      ;;
    *)
      echo "error: unknown option '$1'" >&2
      echo "usage: install.sh [--prefix <dir>] [--no-modify-path] [--local <archive.tar.gz> | --from-source]" >&2
      exit 1
      ;;
  esac
done

detect_target() {
  local os arch
  os="$(uname -s | tr '[:upper:]' '[:lower:]')"
  arch="$(uname -m)"
  case "${os}:${arch}" in
    darwin:arm64|darwin:aarch64) echo "aarch64-apple-darwin" ;;
    darwin:x86_64)               echo "x86_64-apple-darwin" ;;
    linux:x86_64|linux:amd64)    echo "x86_64-unknown-linux-gnu" ;;
    linux:aarch64|linux:arm64)   echo "aarch64-unknown-linux-gnu" ;;
    *)
      echo "error: unsupported OS/architecture '${os}/${arch}'" >&2
      exit 1
      ;;
  esac
}

verify_sha256() {
  local archive="$1"
  local checksum_file="$2"
  local required="${3:-optional}"
  if [ ! -s "$checksum_file" ]; then
    if [ "$required" = "required" ]; then
      echo "error: no SHA-256 checksum for $archive; refusing to install an unverified download" >&2
      exit 1
    fi
    return 0
  fi
  local expected actual
  expected="$(awk '{print $1}' "$checksum_file")"
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$archive" | awk '{print $1}')"
  else
    actual="$(shasum -a 256 "$archive" | awk '{print $1}')"
  fi
  if [ "$expected" != "$actual" ]; then
    echo "error: SHA-256 mismatch for $archive (expected $expected, got $actual)" >&2
    exit 1
  fi
  echo "Verified SHA-256 checksum ($actual)."
}

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

if [ "$FROM_SOURCE" -eq 1 ]; then
  SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
  REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
  OUT_DIST="$TMP_DIR/dist"
  "$REPO_ROOT/scripts/build-release-archive.sh" "source" "$(detect_target)" "$OUT_DIST"
  LOCAL_ARCHIVE="$(find "$OUT_DIST" -maxdepth 1 -name '*.tar.gz' | head -n 1)"
fi

if [ -n "$LOCAL_ARCHIVE" ]; then
  ARCHIVE_PATH="$LOCAL_ARCHIVE"
  verify_sha256 "$ARCHIVE_PATH" "${ARCHIVE_PATH}.sha256"
else
  TARGET="$(detect_target)"
  if [ "$VERSION" = "latest" ]; then
    VERSION="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
    if [ -z "$VERSION" ]; then
      echo "error: failed to detect latest release tag for ${REPO}; pass MULK_VERSION=v0.1.0-alpha.6 or --local" >&2
      exit 1
    fi
  fi
  BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
  TAG_VER="${VERSION#v}"
  ARCHIVE_NAME="mulk-${TAG_VER}-${TARGET}.tar.gz"
  ARCHIVE_PATH="$TMP_DIR/$ARCHIVE_NAME"
  curl -fsSL "${BASE_URL}/${ARCHIVE_NAME}" -o "$ARCHIVE_PATH"
  curl -fsSL "${BASE_URL}/${ARCHIVE_NAME}.sha256" -o "${ARCHIVE_PATH}.sha256" || true
  verify_sha256 "$ARCHIVE_PATH" "${ARCHIVE_PATH}.sha256" required
fi

EXTRACT_DIR="$TMP_DIR/extract"
mkdir -p "$EXTRACT_DIR"
tar -xzf "$ARCHIVE_PATH" -C "$EXTRACT_DIR"

PKG_ROOT="$(find "$EXTRACT_DIR" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
if [ -z "$PKG_ROOT" ] || [ ! -x "$PKG_ROOT/bin/mulk" ] || [ ! -x "$PKG_ROOT/bin/mulk-lsp" ]; then
  echo "error: invalid Mulk release archive layout (missing bin/mulk or bin/mulk-lsp)" >&2
  exit 1
fi

rm -f "${INSTALL_DIR:?}/bin/mulk" "${INSTALL_DIR:?}/bin/mulk-lsp"
rm -rf "${INSTALL_DIR:?}/share/mulk"
mkdir -p "$INSTALL_DIR/bin" "$INSTALL_DIR/share/mulk"
cp "$PKG_ROOT/bin/mulk" "$INSTALL_DIR/bin/mulk"
cp "$PKG_ROOT/bin/mulk-lsp" "$INSTALL_DIR/bin/mulk-lsp"
chmod 755 "$INSTALL_DIR/bin/mulk" "$INSTALL_DIR/bin/mulk-lsp"
cp -R "$PKG_ROOT/share/mulk/std" "$INSTALL_DIR/share/mulk/std"
if [ -d "$PKG_ROOT/share/mulk/compiler" ]; then
  cp -R "$PKG_ROOT/share/mulk/compiler" "$INSTALL_DIR/share/mulk/compiler"
fi

if [ "$FROM_SOURCE" -eq 1 ] && [ -d "${REPO_ROOT:-}/editors/vscode-mulk" ]; then
  mkdir -p "$INSTALL_DIR/share/mulk/editors"
  rm -rf "${INSTALL_DIR:?}/share/mulk/editors/vscode-mulk"
  cp -R "$REPO_ROOT/editors/vscode-mulk" "$INSTALL_DIR/share/mulk/editors/vscode-mulk"
  for ext_root in "$HOME/.antigravity-ide/extensions" "$HOME/.vscode/extensions" "$HOME/.cursor/extensions"; do
    if [ -d "$ext_root" ]; then
      # Copy directly into the IDE extensions directory (not a symlink escaping it)
      # so Electron asset loaders (`vscode-file:`) render icon.png and mulk-activity.svg reliably.
      rm -rf "${ext_root:?}/mulk-lang"
      cp -R "$INSTALL_DIR/share/mulk/editors/vscode-mulk" "$ext_root/mulk-lang"
      if [ -f "$ext_root/extensions.json" ] && command -v python3 >/dev/null 2>&1; then
        python3 - "$ext_root/extensions.json" "$ext_root/mulk-lang/package.json" <<'PY' 2>/dev/null || true
import json, sys
ej_path, pkg_path = sys.argv[1], sys.argv[2]
with open(pkg_path, encoding="utf-8") as f:
    ver = json.load(f).get("version", "")
with open(ej_path, encoding="utf-8") as f:
    items = json.load(f)
if isinstance(items, list) and ver:
    changed = False
    for it in items:
        if isinstance(it, dict) and it.get("identifier", {}).get("id") == "mulklang.mulk-lang":
            if it.get("version") != ver:
                it["version"] = ver
                changed = True
    if changed:
        with open(ej_path, "w", encoding="utf-8") as f:
            json.dump(items, f, separators=(",", ":"))
PY
      fi
      echo "Installed IDE extension -> $ext_root/mulk-lang"
    fi
  done
fi

cat > "$INSTALL_DIR/env" << EOF
# Mulk environment setup
export MULK_HOME="$INSTALL_DIR"
case ":\${PATH}:" in
  *:"$INSTALL_DIR/bin":*) ;;
  *) export PATH="$INSTALL_DIR/bin:\$PATH" ;;
esac
EOF

append_path_line() {
  local rc_file="$1"
  local line="$2"
  mkdir -p "$(dirname "$rc_file")"
  touch "$rc_file"
  if grep -Fq "$INSTALL_DIR/bin" "$rc_file" 2>/dev/null || grep -Fq "$INSTALL_DIR/env" "$rc_file" 2>/dev/null; then
    return 1
  fi
  printf '\n# Mulk\n%s\n' "$line" >> "$rc_file"
  return 0
}

UPDATED_FILES=()
if [ "$MODIFY_PATH" != "1" ]; then
  SHELL_NAME="$(basename "${SHELL:-}")"
  POSIX_SNIPPET="[ -f \"$INSTALL_DIR/env\" ] && . \"$INSTALL_DIR/env\""

  case "$SHELL_NAME" in
    zsh)
      ZSH_RC="${ZDOTDIR:-$HOME}/.zshrc"
      if append_path_line "$ZSH_RC" "$POSIX_SNIPPET"; then
        UPDATED_FILES+=("$ZSH_RC")
      fi
      ;;
    bash)
      BASH_TARGET="$HOME/.bashrc"
      if [ "$(uname -s)" = "Darwin" ] && [ -f "$HOME/.bash_profile" ] && [ ! -f "$HOME/.bashrc" ]; then
        BASH_TARGET="$HOME/.bash_profile"
      fi
      if append_path_line "$BASH_TARGET" "$POSIX_SNIPPET"; then
        UPDATED_FILES+=("$BASH_TARGET")
      fi
      ;;
    fish)
      FISH_RC="${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish"
      FISH_SNIPPET="set -gx MULK_HOME \"$INSTALL_DIR\"; fish_add_path \"$INSTALL_DIR/bin\""
      if append_path_line "$FISH_RC" "$FISH_SNIPPET"; then
        UPDATED_FILES+=("$FISH_RC")
      fi
      ;;
    *)
      PROFILE_RC="$HOME/.profile"
      if append_path_line "$PROFILE_RC" "$POSIX_SNIPPET"; then
        UPDATED_FILES+=("$PROFILE_RC")
      fi
      ;;
  esac
fi

echo ""
echo "Mulk installed successfully to: $INSTALL_DIR"
echo "  mulk     -> $INSTALL_DIR/bin/mulk"
echo "  mulk-lsp -> $INSTALL_DIR/bin/mulk-lsp"
echo "  std      -> $INSTALL_DIR/share/mulk/std"
if [ -d "$INSTALL_DIR/share/mulk/compiler" ]; then
  echo "  compiler -> $INSTALL_DIR/share/mulk/compiler"
fi
echo ""
if [ "$MODIFY_PATH" = "1" ]; then
  echo "Skipped modifying shell profile (--no-modify-path). Run to enable in your shell:"
  echo "  source \"$INSTALL_DIR/env\""
elif [ "${#UPDATED_FILES[@]}" -gt 0 ]; then
  echo "Updated shell profile:"
  for f in "${UPDATED_FILES[@]}"; do
    echo "  $f"
  done
  echo ""
  echo "Restart your terminal or run:"
  echo "  source \"${UPDATED_FILES[0]}\""
else
  echo "PATH already configured in your shell profile."
  echo "To load immediately in the current shell, run:"
  echo "  source \"$INSTALL_DIR/env\""
fi
