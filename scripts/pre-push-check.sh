#!/usr/bin/env bash
# scripts/pre-push-check.sh
# Fast local verification gate to catch compiler, formatting, docstring, snippet,
# and broken-link drift before pushing commits. Pass `--full` to run the complete
# CI matrix (dod_v01, architect_probes, selfhost, guarantee_rover, labs) locally.
# `--skip-cargo` skips clippy and the cargo test suites (CI runs them elsewhere).
set -euo pipefail

FULL=0
SKIP_CARGO=0
for arg in "$@"; do
  case "$arg" in
    --full) FULL=1 ;;
    --skip-cargo) SKIP_CARGO=1 ;;
    *)
      echo "usage: $0 [--full] [--skip-cargo]" >&2
      exit 2
      ;;
  esac
done

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1

MULK_BIN="$ROOT/stage0/target/release/mulk"
if [ "$SKIP_CARGO" -eq 1 ]; then
  # CI mode: clippy and the test suites already ran in other steps.
  if [ ! -x "$MULK_BIN" ]; then
    echo "--skip-cargo needs a built $MULK_BIN" >&2
    exit 1
  fi
  echo "==> 1-2/7 Skipped clippy and cargo tests (--skip-cargo)"
else
  echo "==> 1/7 Rust Clippy (-D warnings)"
  cargo clippy --manifest-path stage0/Cargo.toml --workspace --all-targets -- -D warnings

  echo "==> 2/7 Ensure release mulk binary is up to date & run fast unit/stdlib tests"
  cargo build --manifest-path stage0/Cargo.toml --release -p mulk_cli
  cargo test --manifest-path stage0/Cargo.toml --release --workspace --exclude mulk_cli
  "$MULK_BIN" test tests
fi

echo "==> 3/7 Lockfile policy & canonical Mulk formatting"
"$MULK_BIN" approve --check
while IFS= read -r mlk_file; do
  "$MULK_BIN" fmt --check "$mlk_file" >/dev/null || {
    echo "FAIL mulk fmt --check: $mlk_file" >&2
    echo "Run: $MULK_BIN fmt $mlk_file" >&2
    exit 1
  }
done < <(find std compiler examples tests -name '*.mlk' | sort)

echo "==> 4/7 Module checks & stdlib/compiler docstring coverage"
"$MULK_BIN" lint --strict examples std tests compiler >/dev/null
"$MULK_BIN" doc --check std compiler
"$MULK_BIN" doc --test std compiler
bash "$ROOT/scripts/check-version-sync.sh"
bash "$ROOT/scripts/check-extension-sync.sh"
STD_REF_TMP="$(mktemp)"
"$MULK_BIN" doc std -o "$STD_REF_TMP" >/dev/null
if ! cmp -s "$STD_REF_TMP" docs/std-reference.md; then
  rm -f "$STD_REF_TMP"
  echo "FAIL docs/std-reference.md is out of date; run: $MULK_BIN doc std -o docs/std-reference.md" >&2
  exit 1
fi
rm -f "$STD_REF_TMP"

echo "==> 5/7 Docs-as-code snippet verification"
bash course/check_snippets.sh "$MULK_BIN" README.md docs.md SKILLS.md docs/enterprise.md

echo "==> 6/7 Markdown relative link verification"
python3 - <<'PY'
import glob, os, re, subprocess

patterns = [
    "*.md",
    "docs/*.md",
    "docs/architecture/*.md",
    "spec/*.md",
    "spec/rfcs/*.md",
    "book/*.md",
    "course/*.md",
    "course/labs/*.md",
    "examples/*.md",
    "editors/*.md",
    "editors/vscode-mulk/*.md",
]
tracked_files = set()
tracked_dirs = set()
if os.path.isdir(".git"):
    out = subprocess.check_output(["git", "ls-files"], text=True)
    for line in out.splitlines():
        line = os.path.normpath(line.strip())
        if not line:
            continue
        tracked_files.add(line)
        d = os.path.dirname(line)
        while d and d != ".":
            tracked_dirs.add(d)
            d = os.path.dirname(d)

files = sorted(
    {
        p
        for pat in patterns
        for p in glob.glob(pat)
        if not tracked_files or os.path.normpath(p) in tracked_files
    }
)
broken = []
for f in files:
    base = os.path.dirname(f) or "."
    with open(f, encoding="utf-8") as fh:
        txt = fh.read()
    # Skip fenced code blocks
    cleaned = re.sub(r"```.*?```", "", txt, flags=re.S)
    for m in re.finditer(r"\[[^\]]+\]\(([^)#]+)", cleaned):
        target = m.group(1).strip()
        if not target or target.startswith(("http://", "https://", "mailto:", "file://", "conversation://", "#")):
            continue
        resolved = os.path.normpath(os.path.join(base, target))
        if not os.path.exists(resolved):
            broken.append((f, target, f"{resolved} (missing)"))
        elif tracked_files and resolved not in tracked_files and resolved not in tracked_dirs:
            broken.append((f, target, f"{resolved} (untracked/gitignored)"))

if broken:
    for f, t, r in broken:
        print(f"BROKEN LINK: {f} -> {t} (resolved: {r})")
    raise SystemExit(1)
print(f"links: {len(files)} markdown files checked, 0 broken")
PY

echo "pre-push-check: PASS"

if [ "$FULL" -eq 1 ]; then
  echo "==> 7/7 Full CI parity checks (--full)"
  cargo test --manifest-path stage0/Cargo.toml --release --package mulk_cli --test dod_v01 -- --test-threads=4
  cargo test --manifest-path stage0/Cargo.toml --release --package mulk_cli --test architect_probes -- --test-threads=4
  "$MULK_BIN" selfhost --diag=json
  "$ROOT/examples/guarantee_rover/verify.sh"
  "$ROOT/course/labs/grade.sh" --selfcheck
  echo "pre-push-check (--full): PASS"
fi
