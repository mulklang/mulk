#!/usr/bin/env bash
# scripts/ci-deep.sh
# Deep, end-to-end verification and purification gate for Mulk.
# Runs locally or in CI across Linux (x86_64 / aarch64) and macOS.
# `--phases=3,4,5` runs only those phases. Phases other than 1 and 2 need an already built
# stage0/target/release/mulk; CI uses this to run phases in parallel (scripts/ci-shard.sh).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1

MULK_BIN="$ROOT/stage0/target/release/mulk"
CC_BIN="${CC:-clang}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/mulk_ci_deep.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

# Always test this checkout: MULK_HOME would select an installed copy's std/ and compiler/, and
# MULK_HTTP_PORT makes programs with routes serve forever.
unset MULK_HOME MULK_HTTP_PORT

RUN_SANITIZERS=1
RUN_PACKAGING=1
IS_CI=0
PHASES="1,2,3,4,5,6,7,8,9"
for arg in "$@"; do
  case "$arg" in
    --skip-sanitizers) RUN_SANITIZERS=0 ;;
    --skip-packaging)  RUN_PACKAGING=0 ;;
    --ci) IS_CI=1 ;;
    --phases=*)
      PHASES="${arg#--phases=}"
      if ! printf '%s' "$PHASES" | grep -Eq '^[1-9](,[1-9])*$'; then
        echo "--phases needs a comma-separated list of 1-9, got: $PHASES" >&2
        exit 1
      fi
      ;;
    -h|--help)
      echo "Usage: scripts/ci-deep.sh [--ci] [--phases=N,N] [--skip-sanitizers] [--skip-packaging]"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 1
      ;;
  esac
done

want() {
  case ",$PHASES," in *",$1,"*) return 0 ;; *) return 1 ;; esac
}

section() {
  printf '\n====================================================================\n'
  printf '  %s\n' "$1"
  printf '====================================================================\n'
}

if want 1; then
section "1/9 Rust Static Check & Workspace Tests (Debug Libs + Release Full Suite)"
if [ "$IS_CI" -eq 0 ]; then
  cargo clippy --manifest-path stage0/Cargo.toml --workspace --all-targets -- -D warnings
fi
# Run fast debug unit/bin tests (preserving debug_assert! coverage) and execute the
# full integration suites (dod_v01, architect_probes) in release so CI doesn't spend
# 25+ minutes running heavy multi-stage bootstraps in unoptimized debug builds.
cargo test --manifest-path stage0/Cargo.toml --workspace --lib --bins
cargo test --manifest-path stage0/Cargo.toml --release --workspace --exclude mulk_cli
# The selfhost check is slow and several tests read its report, so run it once for all of them.
cargo build --manifest-path stage0/Cargo.toml --release --workspace
"$MULK_BIN" selfhost --diag=json > "$WORK/selfhost.json" || { cat "$WORK/selfhost.json" >&2; exit 1; }
export MULK_SELFHOST_REPORT="$WORK/selfhost.json"
cargo test --manifest-path stage0/Cargo.toml --release --package mulk_cli --test dod_v01 -- --test-threads="${RUST_TEST_THREADS:-4}"
cargo test --manifest-path stage0/Cargo.toml --release --package mulk_cli --test architect_probes -- --test-threads="${RUST_TEST_THREADS:-4}"
fi

if want 2; then
section "2/9 Build Release Mulk CLI & LSP"
cargo build --manifest-path stage0/Cargo.toml --release --workspace
test -x "$MULK_BIN"
test -x "$ROOT/stage0/target/release/mulk-lsp"
fi

if want 3; then
section "3/9 Doctor, Lockfile Approval, Recursive Module Check & Strict Lint"
"$MULK_BIN" doctor
"$MULK_BIN" approve --check

check_jobs=0
check_max_jobs=4
check_fail_file="$WORK/check_failed"
while IFS= read -r mlk_file; do
  (
    if ! "$MULK_BIN" check "$mlk_file" >/dev/null 2>&1; then
      echo "$mlk_file" >> "$check_fail_file"
      "$MULK_BIN" check "$mlk_file" >&2 || true
      exit 1
    fi
  ) &
  check_jobs=$((check_jobs + 1))
  if [ "$check_jobs" -ge "$check_max_jobs" ]; then
    wait || true
    check_jobs=0
  fi
done < <(find examples std tests compiler benchmarks -name '*.mlk' | sort)
wait || true
if [ -s "$check_fail_file" ]; then
  echo "FAIL mulk check on above file(s)" >&2
  exit 1
fi
echo "Recursive mulk check: PASS"

"$MULK_BIN" lint --strict --diag=json examples std tests compiler >/dev/null
echo "Strict mulk lint (--strict): PASS"
"$MULK_BIN" doc --check std compiler
"$MULK_BIN" doc --test std compiler
echo "Docstring coverage & doc examples (std + compiler): PASS"
bash scripts/check-version-sync.sh
bash scripts/check-extension-sync.sh
"$MULK_BIN" doc std -o "$WORK/std-reference.md" >/dev/null
if ! cmp -s "$WORK/std-reference.md" docs/std-reference.md; then
  echo "docs/std-reference.md is out of date; regenerate with: mulk doc std -o docs/std-reference.md" >&2
  exit 1
fi
echo "Version sync & generated std reference: PASS"
fi

if want 4; then
section "4/9 Strict C17 Runtime Header Torture Matrix (Normal & -DMULK_NO_HEAP)"
for hdr in std/*/*.h; do
  "$CC_BIN" -std=c17 -fwrapv -Wall -Wextra -Werror -I. -Istd -x c-header -fsyntax-only "$hdr"
  "$CC_BIN" -std=c17 -fwrapv -Wall -Wextra -Werror -DMULK_NO_HEAP -I. -Istd -x c-header -fsyntax-only "$hdr"
done
echo "All runtime headers compiled cleanly under -std=c17 -Wall -Wextra -Werror (normal + MULK_NO_HEAP)."
fi

if want 5; then
section "5/9 Guarantee Rover (114 Safety, Negative, ASan/UBSan & LLVM Diff Checks)"
bash examples/guarantee_rover/verify.sh "$MULK_BIN"
fi

if want 6; then
section "6/9 Native Test Runner & Examples CI Gate"
"$MULK_BIN" test --diag=json tests
"$MULK_BIN" ci --diag=json examples
fi

if want 7 && [ "$RUN_SANITIZERS" -eq 1 ]; then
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

if want 8; then
section "8/9 Multi-Backend Emitters, Provenance, Bindgen, Web, Doc & Bench"
"$MULK_BIN" keygen -o "$WORK/ci_signer" >/dev/null
"$MULK_BIN" build --release --sign-key="$WORK/ci_signer.key" examples/first_loop.mlk -o "$WORK/first_loop_rel" >/dev/null
"$WORK/first_loop_rel" >/dev/null
test -f "$WORK/first_loop_rel.cdx.json"
test -f "$WORK/first_loop_rel.audit.json"
"$MULK_BIN" verify "$WORK/first_loop_rel" --pub-key="$WORK/ci_signer.pub" >/dev/null
"$MULK_BIN" audit examples/commerce_order_hub.mlk --diag=json >/dev/null

# P0-28: non-C backends fail closed on unsupported hardware/crypto constructs (E0801),
# while Tensor backends (MLIR/PTX/SPIR-V) + MulkIR + native object compile cleanly,
# and scalar/WASI/LLVM backends run differential checks across examples/*.mlk.
"$MULK_BIN" build examples/first_loop.mlk \
  --emit-ir --emit-mlir --emit-ptx --emit-spirv --emit-native-obj \
  -o "$WORK/multi_emit" >/dev/null
for ext in mulkir mlir ptx spvasm native.o; do
  test -s "$WORK/multi_emit.$ext"
done
for rej_flag in --emit-llvm --emit-wasm --emit-standalone-elf; do
  if "$MULK_BIN" build examples/first_loop.mlk "$rej_flag" -o "$WORK/reject_fl" >"$WORK/rej.log" 2>&1; then
    echo "FAIL: first_loop unexpectedly succeeded under $rej_flag"
    exit 1
  fi
  grep -q "E0801" "$WORK/rej.log"
done
"$MULK_BIN" build examples/hello.mlk \
  --emit-ir --emit-llvm --emit-wasm --emit-native-obj --emit-standalone-elf \
  -o "$WORK/hello_multi" >/dev/null
for ext in mulkir ll wasm wat native.o elf; do
  test -s "$WORK/hello_multi.$ext"
done

# P1-35: emitted SPIR-V must assemble and validate for SPIR-V 1.5 and Vulkan 1.2/1.3. CI sets
# MULK_REQUIRE_SPIRV_VAL=1 where spirv-tools is installed, so a missing validator cannot pass silently.
if command -v spirv-val >/dev/null 2>&1 && command -v spirv-as >/dev/null 2>&1; then
  cat > "$WORK/spv_kernels.mlk" <<'MLK'
module ci.spv_kernels

func biasLayer(read w: Tensor<[37, 50], f32>, read x: Tensor<[50, 23], f32>, read b: Tensor<[37, 23], f32>) -> Tensor<[37, 23], f32>
    memory: noHeap
    allow: []
{
    let h = matmul(w, x)
    return h + b
}

func plain(read w: Tensor<[8, 3], f32>, read x: Tensor<[3, 1], f32>) -> Tensor<[8, 1], f32>
    memory: noHeap
    allow: []
{
    return matmul(w, x)
}

func diff(read a: Tensor<[100, 3], f32>, read b: Tensor<[100, 3], f32>) -> Tensor<[100, 3], f32>
    memory: noHeap
    allow: []
{
    return a - b
}
MLK
  (cd "$WORK" && "$MULK_BIN" kernel spv_kernels.mlk >/dev/null)
  for spv in "$WORK/multi_emit.spvasm" "$WORK/.mulk-cache/spv_kernels.spvasm"; do
    for env in spv1.5 vulkan1.2 vulkan1.3; do
      spirv-as --target-env "$env" "$spv" -o "$WORK/k.spv"
      spirv-val --target-env "$env" "$WORK/k.spv"
    done
  done
  echo "SPIR-V spirv-val (spv1.5, vulkan1.2, vulkan1.3): PASS"
elif [ "${MULK_REQUIRE_SPIRV_VAL:-0}" = "1" ]; then
  echo "error: MULK_REQUIRE_SPIRV_VAL=1 but spirv-as/spirv-val are not installed" >&2
  exit 1
else
  echo "SPIR-V validation skipped (install spirv-tools to enable)"
fi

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

if [ "${MULK_NET_TESTS:-0}" = "1" ]; then
  section "8b/9 Network-Gated TLS 1.3 Policy & badssl.com Parity"
  cat << 'EOF' > "$WORK/badssl_probe.mlk"
module ci.badssl_probe
import std.net.http.{httpGet, httpLastStatus}
import hal.{net, console}
task main allow: [net, console] {
    let args0 = osArgCount()
    let _ = args0
    let body = httpGet("https://badssl.com/")
    let _ = body
    send httpLastStatus() to console
}
EOF
  "$MULK_BIN" build --release "$WORK/badssl_probe.mlk" -o "$WORK/badssl_probe_bin" >/dev/null
  # Default TLS 1.3 must reject TLS 1.2-only badssl.com
  if "$WORK/badssl_probe_bin" | grep -q "^\[console\] 200$"; then
    echo "FAIL: default TLS 1.3 unexpectedly succeeded against TLS 1.2 badssl.com" >&2
    exit 1
  fi
  if [ "$(uname -s)" = "Darwin" ]; then
    if MULK_TLS_BACKEND=securetransport "$WORK/badssl_probe_bin" | grep -q "^\[console\] 200$"; then
      echo "FAIL: securetransport under default TLS 1.3 must fail closed against badssl.com" >&2
      exit 1
    fi
  fi
  # Explicit opt-in TLS 1.2 allows badssl.com while wrong.host/expired/self-signed stay rejected
  MULK_TLS_MIN_VERSION=1.2 "$WORK/badssl_probe_bin" | grep -q "^\[console\] 200$"
  for bad_host in "https://wrong.host.badssl.com/" "https://expired.badssl.com/" "https://self-signed.badssl.com/"; do
    cat << EOF > "$WORK/bad_neg.mlk"
module ci.bad_neg
import std.net.http.{httpGet, httpLastStatus}
import hal.{net, console}
task main allow: [net, console] {
    let _b = httpGet("$bad_host")
    send httpLastStatus() to console
}
EOF
    "$MULK_BIN" build --release "$WORK/bad_neg.mlk" -o "$WORK/bad_neg_bin" >/dev/null
    if MULK_TLS_MIN_VERSION=1.2 "$WORK/bad_neg_bin" | grep -q "^\[console\] 200$"; then
      echo "FAIL: invalid cert host $bad_host was accepted" >&2
      exit 1
    fi
  done
else
  echo "[info] skipping network-gated badssl.com suite (set MULK_NET_TESTS=1 to enable)"
fi
fi

if want 9 && [ "$RUN_PACKAGING" -eq 1 ]; then
  section "9/9 Install / Uninstall & Release Packaging Smoke"
  "$ROOT/scripts/install.sh" --from-source --prefix "$WORK/prefix" --no-modify-path >/dev/null
  test -x "$WORK/prefix/bin/mulk"
  test -x "$WORK/prefix/bin/mulk-lsp"
  test -f "$WORK/prefix/share/mulk/compiler/main.mlk"
  "$WORK/prefix/bin/mulk" version >/dev/null
  "$ROOT/scripts/uninstall.sh" --prefix "$WORK/prefix" --yes >/dev/null

  "$ROOT/scripts/build-release-archive.sh" "0.1.0-alpha.6" "ci-host" "$WORK/dist" >/dev/null
  test -s "$WORK/dist/mulk-0.1.0-alpha.6-ci-host.tar.gz"
  test -s "$WORK/dist/mulk-0.1.0-alpha.6-ci-host.tar.gz.sha256"

  if [ "$(uname -s)" = "Linux" ] && command -v dpkg-deb >/dev/null 2>&1; then
    "$ROOT/scripts/build-deb.sh" --skip-build --version=0.1.0-alpha.6 --out-dir="$WORK/deb" >/dev/null
    deb_files=("$WORK/deb/"*.deb)
    deb_pkg="${deb_files[0]}"
    test -s "$deb_pkg"
    dpkg-deb -I "$deb_pkg" >/dev/null
    # Write the listing to a file before searching it. Under `pipefail`, piping into `grep -q`
    # closes the pipe early, so dpkg-deb's tar fails with "stdout: write error" (feedback.md CI-1).
    dpkg-deb -c "$deb_pkg" > "$WORK/deb/contents.txt"
    for want in './usr/local/bin/mulk$' './usr/local/bin/mulk-lsp$' './usr/local/share/mulk/std/' './usr/local/share/mulk/compiler/'; do
      grep -q -- "$want" "$WORK/deb/contents.txt" || { echo "deb is missing $want" >&2; exit 1; }
    done
  fi
fi

"$MULK_BIN" clean >/dev/null 2>&1 || true
if [ "$PHASES" = "1,2,3,4,5,6,7,8,9" ]; then
  section "DEEP CI VERIFICATION PASSED (ALL 9 PHASES GREEN)"
else
  section "PHASES $PHASES PASSED"
fi
