#!/usr/bin/env bash
# scripts/ci-deep.sh
# Deep, end-to-end verification and purification gate for Mulk.
# Runs locally or in CI across Linux (x86_64 / aarch64) and macOS.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1

MULK_BIN="$ROOT/stage0/target/release/mulk"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/mulk_ci_deep.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

RUN_SANITIZERS=1
RUN_PACKAGING=1
for arg in "$@"; do
  case "$arg" in
    --skip-sanitizers) RUN_SANITIZERS=0 ;;
    --skip-packaging)  RUN_PACKAGING=0 ;;
    --ci) ;;
    -h|--help)
      echo "Usage: scripts/ci-deep.sh [--ci] [--skip-sanitizers] [--skip-packaging]"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 1
      ;;
  esac
done

section() {
  printf '\n====================================================================\n'
  printf '  %s\n' "$1"
  printf '====================================================================\n'
}

section "1/9 Rust Static Check & Workspace Tests (Debug + Release Libs)"
cargo clippy --manifest-path stage0/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path stage0/Cargo.toml --workspace
cargo test --manifest-path stage0/Cargo.toml --release --lib

section "2/9 Build Release Mulk CLI & LSP"
cargo build --manifest-path stage0/Cargo.toml --release --workspace
test -x "$MULK_BIN"
test -x "$ROOT/stage0/target/release/mulk-lsp"

section "3/9 Doctor, Lockfile Approval, Recursive Module Check & Strict Lint"
"$MULK_BIN" doctor
"$MULK_BIN" approve --check

while IFS= read -r mlk_file; do
  "$MULK_BIN" check "$mlk_file" >/dev/null || {
    echo "FAIL mulk check: $mlk_file" >&2
    "$MULK_BIN" check "$mlk_file"
    exit 1
  }
done < <(find examples std tests compiler benchmarks -name '*.mlk' | sort)
echo "Recursive mulk check: PASS"

"$MULK_BIN" lint --strict --diag=json examples std tests compiler >/dev/null
echo "Strict mulk lint (--strict): PASS"
"$MULK_BIN" doc --check std compiler
"$MULK_BIN" doc --test std compiler
echo "Docstring coverage & doc examples (std + compiler): PASS"
bash scripts/check-version-sync.sh
"$MULK_BIN" doc std -o "$WORK/std-reference.md" >/dev/null
if ! cmp -s "$WORK/std-reference.md" docs/std-reference.md; then
  echo "docs/std-reference.md is out of date; regenerate with: mulk doc std -o docs/std-reference.md" >&2
  exit 1
fi
echo "Version sync & generated std reference: PASS"

section "4/9 Strict C17 Runtime Header Torture Matrix (Normal & -DMULK_NO_HEAP)"
CC_BIN="${CC:-clang}"
for hdr in std/*/*.h; do
  "$CC_BIN" -std=c17 -fwrapv -Wall -Wextra -Werror -I. -Istd -x c-header -fsyntax-only "$hdr"
  "$CC_BIN" -std=c17 -fwrapv -Wall -Wextra -Werror -DMULK_NO_HEAP -I. -Istd -x c-header -fsyntax-only "$hdr"
done
echo "All runtime headers compiled cleanly under -std=c17 -Wall -Wextra -Werror (normal + MULK_NO_HEAP)."

section "5/9 Guarantee Rover (114 Safety, Negative, ASan/UBSan & LLVM Diff Checks)"
bash examples/guarantee_rover/verify.sh "$MULK_BIN"

section "6/9 Native Test Runner & Examples CI Gate"
"$MULK_BIN" test --diag=json tests
"$MULK_BIN" ci --diag=json examples

if [ "$RUN_SANITIZERS" -eq 1 ]; then
  section "7/9 ASan + UBSan Across All Stdlib Suites & TSan Across Concurrency"
  for tfile in tests/*.mlk; do
    base="$(basename "$tfile" .mlk)"
    echo "  -> ASan+UBSan: $tfile"
    "$MULK_BIN" build "$tfile" -o "$WORK/${base}_san" >/dev/null
    "$CC_BIN" -std=c17 -fwrapv -O1 -g -fsanitize=address,undefined -fno-sanitize-recover=undefined \
      -I. -Istd ".mulk-cache/${base}.c" -lm -lpthread -o "$WORK/${base}_asan"
    "$WORK/${base}_asan" >/dev/null
  done

  run_tsan_bin() {
    local bin="$1"
    if [ "$(uname -s)" = "Linux" ] && command -v setarch >/dev/null 2>&1; then
      MULK_TICKS=2 setarch "$(uname -m)" -R "$bin" >/dev/null || MULK_TICKS=2 "$bin" >/dev/null
    else
      MULK_TICKS=2 "$bin" >/dev/null
    fi
  }

  for cfile in \
    examples/guarantee_rover/main.mlk \
    examples/alpha3_concurrency_traits.mlk \
    examples/modern_systems_showcase.mlk; do
    base="$(basename "$cfile" .mlk)"
    tag="$(basename "$(dirname "$cfile")")_${base}"
    echo "  -> TSan: $cfile"
    "$MULK_BIN" build "$cfile" -o "$WORK/${tag}_bin" >/dev/null
    "$CC_BIN" -std=c17 -fwrapv -O1 -g -fsanitize=thread \
      -I. -Istd ".mulk-cache/${base}.c" -lm -lpthread -o "$WORK/${tag}_tsan"
    run_tsan_bin "$WORK/${tag}_tsan"
  done
  echo "ASan + UBSan + TSan sweeps: PASS"
fi

section "8/9 Multi-Backend Emitters, Selfhost, Provenance, Bindgen, Web, Doc & Bench"
"$MULK_BIN" selfhost --diag=json >/dev/null
"$MULK_BIN" keygen -o "$WORK/ci_signer" >/dev/null
"$MULK_BIN" build --release --sign-key="$WORK/ci_signer.key" examples/first_loop.mlk -o "$WORK/first_loop_rel" >/dev/null
"$WORK/first_loop_rel" >/dev/null
test -f "$WORK/first_loop_rel.cdx.json"
test -f "$WORK/first_loop_rel.audit.json"
"$MULK_BIN" verify "$WORK/first_loop_rel" --pub-key="$WORK/ci_signer.pub" >/dev/null
"$MULK_BIN" audit examples/commerce_order_hub.mlk --diag=json >/dev/null

"$MULK_BIN" build examples/first_loop.mlk \
  --emit-ir --emit-llvm --emit-mlir --emit-ptx --emit-spirv --emit-wasm --emit-native-obj \
  -o "$WORK/multi_emit" >/dev/null
for ext in mulkir ll mlir ptx spvasm wasm wat native.o; do
  test -s "$WORK/multi_emit.$ext"
done

for triple in x86_64-linux aarch64-linux riscv64; do
  "$MULK_BIN" build examples/hello.mlk "--target=${triple}" --emit-standalone-elf -o "$WORK/hello_${triple}.elf" >/dev/null
  test -s "$WORK/hello_${triple}.elf.elf"
done

"$MULK_BIN" web openapi examples/orm_web_fullstack.mlk >/dev/null
"$MULK_BIN" web mcp examples/orm_web_fullstack.mlk >/dev/null
"$MULK_BIN" web a2a examples/orm_web_fullstack.mlk >/dev/null
"$MULK_BIN" bindgen examples/first_loop.mlk -o "$WORK/bindgen" >/dev/null
test -s "$WORK/bindgen/first_loop.h"
test -s "$WORK/bindgen/first_loop.py"
test -s "$WORK/bindgen/first_loop.d.ts"
"$MULK_BIN" doc examples/first_loop.mlk -o "$WORK/first_loop_doc.md" >/dev/null
test -s "$WORK/first_loop_doc.md"
"$MULK_BIN" doc --json std > "$WORK/std_doc.json"
test -s "$WORK/std_doc.json"
bash course/check_snippets.sh "$MULK_BIN" README.md docs.md SKILLS.md docs/enterprise.md

"$MULK_BIN" bench --diag=json >/dev/null
for bfile in benchmarks/lang-suite/suites/*/bench.mlk benchmarks/lang-suite/suites/01_startup_cli/app.mlk; do
  btag="$(basename "$(dirname "$bfile")")"
  "$MULK_BIN" build --release "$bfile" -o "$WORK/bench_${btag}" >/dev/null
  "$WORK/bench_${btag}" >/dev/null
done
"$MULK_BIN" build --release benchmarks/lang-suite/suites/07_http_server/server.mlk -o "$WORK/bench_http_srv" >/dev/null

if [ "$RUN_PACKAGING" -eq 1 ]; then
  section "9/9 Install / Uninstall & Release Packaging Smoke"
  "$ROOT/scripts/install.sh" --from-source --prefix "$WORK/prefix" --no-modify-path >/dev/null
  test -x "$WORK/prefix/bin/mulk"
  test -x "$WORK/prefix/bin/mulk-lsp"
  "$WORK/prefix/bin/mulk" version >/dev/null
  "$ROOT/scripts/uninstall.sh" --prefix "$WORK/prefix" --yes >/dev/null

  "$ROOT/scripts/build-release-archive.sh" "0.1.0-alpha-4" "ci-host" "$WORK/dist" >/dev/null
  test -s "$WORK/dist/mulk-0.1.0-alpha-4-ci-host.tar.gz"
  test -s "$WORK/dist/mulk-0.1.0-alpha-4-ci-host.tar.gz.sha256"

  if [ "$(uname -s)" = "Linux" ] && command -v dpkg-deb >/dev/null 2>&1; then
    "$ROOT/scripts/build-deb.sh" --skip-build --version=0.1.0-alpha-4 --out-dir="$WORK/deb" >/dev/null
    deb_files=("$WORK/deb/"*.deb)
    deb_pkg="${deb_files[0]}"
    test -s "$deb_pkg"
    dpkg-deb -I "$deb_pkg" >/dev/null
    # Write the listing to a file before searching it. Under `pipefail`, piping into `grep -q`
    # closes the pipe early, so dpkg-deb's tar fails with "stdout: write error" (feedback.md CI-1).
    dpkg-deb -c "$deb_pkg" > "$WORK/deb/contents.txt"
    for want in './usr/local/bin/mulk$' './usr/local/bin/mulk-lsp$' './usr/local/share/mulk/std/'; do
      grep -q -- "$want" "$WORK/deb/contents.txt" || { echo "deb is missing $want" >&2; exit 1; }
    done
  fi
fi

"$MULK_BIN" clean >/dev/null 2>&1 || true
section "DEEP CI VERIFICATION PASSED (ALL 9 PHASES GREEN)"
