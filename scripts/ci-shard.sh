#!/usr/bin/env bash
# scripts/ci-shard.sh
# Runs one independent part of the deep test suite, so CI can run the parts in parallel.
#
#   build      build the release binaries, the test binaries and the stage-2 compiler
#   unit       crate unit tests (debug and release); needs no `build`
#   fast       every dod_v01 / architect_probes test not listed below
#   selfhost   `mulk selfhost` once, then the tests that read its report
#   stage2     tests that compile the whole stage-2 compiler themselves
#   checks     ci-deep phases 3-6, labs, formatting, docs and links
#   backends   ci-deep phases 7-9: sanitizers, emitters, packaging
#   docs       the checks a docs-only change needs
#   quick      the macOS suite in one job: release unit tests, dod_v01, architect_probes, std tests
#
# `fast` is "everything else": a new test runs there until someone lists it as slow. A slow test
# that is renamed fails its shard, so no test can silently stop running.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
MULK_BIN="$ROOT/stage0/target/release/mulk"
BIN_DIR="$ROOT/stage0/target/ci-bin"
STEP_LIMIT="${CI_STEP_LIMIT:-600}"
THREADS="${RUST_TEST_THREADS:-4}"

# Always test this checkout: MULK_HOME would select an installed copy's std/ and compiler/, and
# MULK_HTTP_PORT makes programs with routes serve forever.
unset MULK_HOME MULK_HTTP_PORT

SELFHOST_PROBES=(
  pr51_phase_b_selfhost_differential_lex_parse_parity
  pr77_p130_selfhost_negative_parity_and_rt_p99_telemetry
)
SELFHOST_DOD=(
  alpha6_stage2_selfhost_dap_mulkhub_sim_ota_otel_abi_end_to_end
)
STAGE2_PROBES=(
  pr66_stage2_unbounded_loader_and_multifile_projects
  pr67_stage2_full_sema_differential_parity
  pr68_stage2_mulkir_v02_differential_parity
  pr69_stage2_c23_llvm_wasm_codegen_parity
  pr70_stage2_cli_subcommands_and_triple_bootstrap
  pr88_mulkir_ssa_phase3_records_enums_arrays_closures_and_mlir
  pr89_wasm_ssa_composites_phase4_and_stage2_cutover
  pr90_stage2_cli_ci_wasm_gpu_and_corpus_parity
  pr91_stage2_serve_flash_monitor_and_selfhost_parity
)
STAGE2_DOD=(
  lint_ci_and_mcp_server_work_end_to_end
  stage1_compiler_main_builds_and_runs_via_stage0
  stage1_emits_compilable_c_and_spirv_and_quic_telemetry_run
  stage1_enforces_e0501_and_native_obj_disassembles_cleanly
  stage1_orm_muid_route_and_test_parity
  stage1_outputs_are_byte_for_byte_reproducible
  step7_stage1_compiles_multi_func_and_loops
)

# step <label> <command...>: prints how long the command took and stops it after STEP_LIMIT
# seconds, listing the running processes so a hang names its culprit.
step() {
  local label="$1" start rc=0
  shift
  start=$SECONDS
  echo "==> $label"
  if command -v timeout >/dev/null 2>&1; then
    timeout --kill-after=10 "$STEP_LIMIT" "$@" &
    local pid=$! watcher
    ( sleep $((STEP_LIMIT - 5)); echo "==> $label is about to time out; running processes:"; ps -eo pid,ppid,etime,args | cut -c1-200 ) &
    watcher=$!
    wait "$pid" || rc=$?
    pkill -P "$watcher" 2>/dev/null || true
    kill "$watcher" 2>/dev/null || true
    wait "$watcher" 2>/dev/null || true
  else
    "$@" || rc=$?
  fi
  if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
    echo "==> TIMED OUT after $((SECONDS - start))s (limit ${STEP_LIMIT}s): $label" >&2
  elif [ "$rc" -ne 0 ]; then
    echo "==> FAILED (exit $rc) after $((SECONDS - start))s: $label" >&2
  else
    echo "==> ok in $((SECONDS - start))s: $label"
  fi
  return "$rc"
}

need_build() {
  local f
  for f in "$MULK_BIN" "$@"; do
    [ -x "$f" ] || { echo "missing $f; run: scripts/ci-shard.sh build" >&2; exit 1; }
  done
}

# run_tests <binary> <args...>: cargo runs test binaries from the package folder, so do the same.
run_tests() {
  local bin="$1"
  shift
  (cd stage0/cli && exec "$BIN_DIR/$bin" --test-threads="$THREADS" "$@")
}

# run_listed <binary> <test...>: runs exactly these tests and fails if any name no longer exists.
run_listed() {
  local bin="$1" all t
  shift
  all="$("$BIN_DIR/$bin" --list)"
  for t in "$@"; do
    grep -qx "$t: test" <<< "$all" \
      || { echo "scripts/ci-shard.sh lists '$t', but $bin has no such test" >&2; return 1; }
  done
  run_tests "$bin" --exact "$@"
}

run_rest() {
  local bin="$1" t
  shift
  local args=(--exact)
  for t in "$@"; do args+=(--skip "$t"); done
  run_tests "$bin" "${args[@]}"
}

selfhost_report() {
  local report="$ROOT/stage0/target/ci-selfhost.json"
  if ! "$MULK_BIN" selfhost --diag=json > "$report"; then
    cat "$report" >&2
    return 1
  fi
}

test_binary_path() {
  local line
  line="$(grep -E "Executable tests/$1\.rs" "$2")"
  line="${line##*(}"
  line="${line%)*}"
  [ -x "$line" ] || line="stage0/$line"
  printf '%s\n' "$line"
}

build_all() {
  local log
  cargo build --manifest-path stage0/Cargo.toml --release --workspace
  log="$(mktemp)"
  CARGO_TERM_COLOR=never cargo test --manifest-path stage0/Cargo.toml --release -p mulk_cli \
    --test architect_probes --test dod_v01 --no-run 2>&1 | tee "$log"
  mkdir -p "$BIN_DIR"
  cp "$(test_binary_path architect_probes "$log")" "$BIN_DIR/architect_probes"
  cp "$(test_binary_path dod_v01 "$log")" "$BIN_DIR/dod_v01"
  rm -f "$log"
  "$MULK_BIN" --compiler=stage2 check examples/hello.mlk
}

export ROOT MULK_BIN BIN_DIR THREADS
export -f run_tests run_listed run_rest selfhost_report test_binary_path build_all

case "${1:-}" in
  build)
    step "build release binaries, test binaries and stage-2 compiler" bash -euo pipefail -c build_all
    ;;
  unit)
    step "unit tests (debug)" cargo test --manifest-path stage0/Cargo.toml --workspace --lib --bins
    step "unit tests (release)" cargo test --manifest-path stage0/Cargo.toml --release --workspace --exclude mulk_cli
    ;;
  fast)
    need_build "$BIN_DIR/architect_probes" "$BIN_DIR/dod_v01"
    step "architect_probes (fast)" bash -euo pipefail -c 'run_rest "$@"' _ architect_probes "${SELFHOST_PROBES[@]}" "${STAGE2_PROBES[@]}"
    step "dod_v01 (fast)" bash -euo pipefail -c 'run_rest "$@"' _ dod_v01 "${SELFHOST_DOD[@]}" "${STAGE2_DOD[@]}"
    ;;
  selfhost)
    need_build "$BIN_DIR/architect_probes" "$BIN_DIR/dod_v01"
    step "mulk selfhost" bash -euo pipefail -c selfhost_report
    export MULK_SELFHOST_REPORT="$ROOT/stage0/target/ci-selfhost.json"
    step "architect_probes (selfhost)" bash -euo pipefail -c 'run_listed "$@"' _ architect_probes "${SELFHOST_PROBES[@]}"
    step "dod_v01 (selfhost)" bash -euo pipefail -c 'run_listed "$@"' _ dod_v01 "${SELFHOST_DOD[@]}"
    ;;
  stage2)
    need_build "$BIN_DIR/architect_probes" "$BIN_DIR/dod_v01"
    step "architect_probes (stage2)" bash -euo pipefail -c 'run_listed "$@"' _ architect_probes "${STAGE2_PROBES[@]}"
    step "dod_v01 (stage2)" bash -euo pipefail -c 'run_listed "$@"' _ dod_v01 "${STAGE2_DOD[@]}"
    ;;
  checks)
    need_build
    step "ci-deep phases 3-6" bash scripts/ci-deep.sh --ci --phases=3,4,5,6
    step "labs self-check" bash course/labs/grade.sh --selfcheck
    step "formatting, std reference and links" bash scripts/pre-push-check.sh --skip-cargo
    ;;
  backends)
    need_build
    step "ci-deep phases 7-9" bash scripts/ci-deep.sh --ci --phases=7,8,9
    ;;
  docs)
    step "formatting, docstrings, snippets and links" bash scripts/pre-push-check.sh --skip-cargo
    step "labs self-check" bash course/labs/grade.sh --selfcheck
    ;;
  quick)
    need_build
    step "unit tests" cargo test --manifest-path stage0/Cargo.toml --release --workspace --exclude mulk_cli
    step "mulk selfhost" bash -euo pipefail -c selfhost_report
    export MULK_SELFHOST_REPORT="$ROOT/stage0/target/ci-selfhost.json"
    step "dod_v01" cargo test --manifest-path stage0/Cargo.toml --release -p mulk_cli --test dod_v01
    step "architect_probes" cargo test --manifest-path stage0/Cargo.toml --release -p mulk_cli --test architect_probes
    step "std tests" "$MULK_BIN" test tests
    ;;
  *)
    echo "Usage: scripts/ci-shard.sh build|unit|fast|selfhost|stage2|checks|backends|docs|quick" >&2
    exit 1
    ;;
esac
echo "==> shard '$1' passed in ${SECONDS}s"
