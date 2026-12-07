#!/usr/bin/env bash
# course/check_snippets.sh: docs-as-code gate for Mulk documentation.
# Every ```mlk / ```mulk block in the listed Markdown files must pass `mulk check`,
# unless its first line is `// fragment...` (a partial snippet) or `// Excerpt from the toolchain std`.
#
# Usage (from repo root):  bash course/check_snippets.sh [path/to/mulk] [files...]
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MULK="${1:-$ROOT/stage0/target/release/mulk}"; shift || true
FILES=("$@"); [ ${#FILES[@]} -eq 0 ] && FILES=("$ROOT/README.md" "$ROOT/docs.md" "$ROOT/SKILLS.md")
WORK="$(mktemp -d "${TMPDIR:-/tmp}/mulk_snippets.XXXXXX")"; trap 'rm -rf "$WORK"' EXIT
[ -x "$MULK" ] || { echo "mulk not found at $MULK"; exit 2; }

ok=0; frag=0; bad=0
for md in "${FILES[@]}"; do
  base="$(basename "$md" .md)"
  awk -v out="$WORK" -v src="$base" '
    /^```(mlk|mulk)[[:space:]]*$/ { n++; fn=sprintf("%s/%s_%02d.mlk", out, src, n); printf "" > fn; line[n]=NR; inb=1; next }
    /^```/ { if (inb) { inb=0; close(fn) } ; next }
    inb { print > fn }
    END { for (i=1;i<=n;i++) printf "%s_%02d.mlk %d\n", src, i, line[i] > (out "/" src ".lines") }' "$md"
  [ -f "$WORK/$base.lines" ] || continue
  while read -r snip ln; do
    f="$WORK/$snip"
    if head -1 "$f" | grep -qE '^// (fragment|Excerpt from the toolchain std)'; then frag=$((frag+1)); continue; fi
    if "$MULK" check "$f" >"$f.log" 2>&1; then ok=$((ok+1))
    else bad=$((bad+1)); printf '  FAIL  %s:%s  %s\n' "$(basename "$md")" "$ln" "$(grep -m1 -oE 'error\[E[0-9]+\].{0,90}' "$f.log")"; fi
  done < "$WORK/$base.lines"
done
echo "snippets: $ok verified, $frag fragments/excerpts (skipped), $bad failed"
[ $bad -eq 0 ]
