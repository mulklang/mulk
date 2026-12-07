#!/usr/bin/env bash
set -euo pipefail

# Mulk Uninstaller (macOS & Linux)
# Usage:
#   ./scripts/uninstall.sh
#   ./scripts/uninstall.sh --prefix /custom/dir
#   ./scripts/uninstall.sh --dry-run

INSTALL_DIR="${MULK_INSTALL:-$HOME/.mulk}"
DRY_RUN=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --prefix)
      INSTALL_DIR="${2:-}"
      shift 2
      ;;
    --prefix=*)
      INSTALL_DIR="${1#--prefix=}"
      shift 1
      ;;
    --dry-run)
      DRY_RUN=1
      shift 1
      ;;
    --yes|-y)
      shift 1
      ;;
    *)
      echo "error: unknown option '$1'" >&2
      echo "usage: uninstall.sh [--prefix <dir>] [--dry-run] [--yes]" >&2
      exit 1
      ;;
  esac
done

REMOVED=0

remove_item() {
  local target="$1"
  if [ ! -e "$target" ] && [ ! -L "$target" ]; then
    return 0
  fi
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "[dry-run] would remove $target"
  elif [ -L "$target" ]; then
    rm -f "$target"
    echo "removed symlink $target"
  else
    rm -rf "$target"
    echo "removed $target"
  fi
  REMOVED=$((REMOVED + 1))
}

# Remove installed Mulk prefix safely
if [ -e "$INSTALL_DIR" ]; then
  if [ "$(basename "$INSTALL_DIR")" = ".mulk" ]; then
    remove_item "$INSTALL_DIR"
  else
    remove_item "$INSTALL_DIR/bin/mulk"
    remove_item "$INSTALL_DIR/bin/mulk-lsp"
    remove_item "$INSTALL_DIR/share/mulk"
    remove_item "$INSTALL_DIR/env"
  fi
fi

# Remove cargo-installed binaries if present
CARGO_BIN_DIR="${CARGO_HOME:-$HOME/.cargo}/bin"
remove_item "$CARGO_BIN_DIR/mulk"
remove_item "$CARGO_BIN_DIR/mulk-lsp"

# Remove official Mulk IDE extension links if present
remove_item "$HOME/.antigravity-ide/extensions/mulk-lang"
remove_item "$HOME/.vscode/extensions/mulk-lang"
remove_item "$HOME/.cursor/extensions/mulk-lang"

# Remove local build cache if present
remove_item ".mulk-cache"

# Clean shell profiles idempotently
clean_rc() {
  local rc_file="$1"
  [ -f "$rc_file" ] || return 0
  if ! grep -Eq '(# Mulk$|# MulkLang$|/\.mulk/env|/\.mulk/bin|MULK_HOME=|'"$INSTALL_DIR"'/env|'"$INSTALL_DIR"'/bin)' "$rc_file"; then
    return 0
  fi
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "[dry-run] would clean Mulk PATH entries from $rc_file"
    REMOVED=$((REMOVED + 1))
    return 0
  fi

  local tmp_rc
  tmp_rc="$(mktemp)"
  awk -v pfx="$INSTALL_DIR" '
    { lines[NR] = $0 }
    END {
      n = 0
      for (i = 1; i <= NR; i++) {
        line = lines[i]
        trimmed = line
        gsub(/^[[:space:]]+|[[:space:]]+$/, "", trimmed)
        is_mulk = (trimmed == "# Mulk" || trimmed == "# MulkLang" || trimmed == "# Mulk environment setup" ||
                   index(line, "MULK_HOME=") > 0 || index(line, "/.mulk/env") > 0 || index(line, "/.mulk/bin") > 0 ||
                   index(line, pfx "/env") > 0 || index(line, pfx "/bin") > 0)
        if (is_mulk) {
          if ((trimmed == "# Mulk" || trimmed == "# MulkLang") && n > 0 && out[n] ~ /^[[:space:]]*$/) {
            n--
          }
          continue
        }
        n++
        out[n] = line
      }
      for (j = 1; j <= n; j++) {
        print out[j]
      }
    }
  ' "$rc_file" > "$tmp_rc"
  mv "$tmp_rc" "$rc_file"
  echo "cleaned shell profile $rc_file"
  REMOVED=$((REMOVED + 1))
}

for rc in \
  "${ZDOTDIR:-$HOME}/.zshrc" \
  "${ZDOTDIR:-$HOME}/.zshenv" \
  "${ZDOTDIR:-$HOME}/.zprofile" \
  "$HOME/.zshrc" \
  "$HOME/.bashrc" \
  "$HOME/.bash_profile" \
  "$HOME/.profile" \
  "${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish"; do
  clean_rc "$rc"
done

if [ "$REMOVED" -eq 0 ]; then
  echo "uninstall: no installed Mulk files or shell entries found"
elif [ "$DRY_RUN" -eq 1 ]; then
  echo "dry-run complete ($REMOVED item(s) matched)"
else
  echo "Mulk uninstalled cleanly ($REMOVED item(s) removed/updated)."
fi
