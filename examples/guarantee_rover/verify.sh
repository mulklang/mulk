#!/usr/bin/env bash
# examples/guarantee_rover/verify.sh
# End-to-end guarantee check for the Mulk compiler.
#   1. Positive: builds and runs the rover (two periodic tasks), then runs its native `test` blocks.
#   2. Negative: every negative/*.mlk.neg program must be rejected (or trap at runtime) as its header says.
# Negative programs use the `.mlk.neg` extension so `mulk test examples` / `mulk ci` never pick them up.
#
# Header directives (first line of each .mlk.neg):
#   // expect-reject: E0xxx     build must fail and print that diagnostic code
#   // expect-reject: any       build must fail with *a Mulk diagnostic* (`error[E...]`), not a C-compiler error
#   // expect-output-excludes-line: TEXT   build+run must succeed and no output line may start with TEXT
#   // expect-runtime-fail      build must succeed and the program must exit non-zero
#   // expect-build-ok          build must succeed and the program must exit 0
# Lines starting with `// GAP` mark known compiler gaps; the script still reports them as FAIL until fixed.
#
# Usage (from the repo root):  bash examples/guarantee_rover/verify.sh [path/to/mulk]
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
MULK="${1:-$ROOT/stage0/target/release/mulk}"
EX="$ROOT/examples/guarantee_rover"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/mulk_guarantee_rover.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

pass=0; fail=0; failed=()
ok()   { pass=$((pass + 1)); printf '  PASS  %s\n' "$1"; }
bad()  { fail=$((fail + 1)); failed+=("$1"); printf '  FAIL  %s  (%s)\n' "$1" "$2"; }

[ -x "$MULK" ] || { echo "mulk binary not found at $MULK (build with: cargo build --release --manifest-path stage0/Cargo.toml)"; exit 2; }

echo "== Toolchain =="
STD_LINE="$("$MULK" check "$EX/main.mlk" 2>&1 | grep -m1 'trusted declassifier' | sed 's/.*<- //')"
echo "  std root in use: ${STD_LINE%/crypto/*}"
case "$STD_LINE" in
  "$ROOT/std/"*) ;;
  "") ;;
  *) if ! diff -rq "${STD_LINE%/crypto/*}" "$ROOT/std" >/dev/null 2>&1; then
       echo "  WARNING: toolchain std differs from this repo's std/ (MULK_HOME=${MULK_HOME:-unset}); results reflect the installed copy"
     else echo "  note: installed std is identical to repo std/"; fi ;;
esac

echo "== Positive: guarantee_rover =="
cd "$ROOT"
if "$MULK" build "$EX/main.mlk" -o "$WORK/rover" >"$WORK/build.log" 2>&1; then
  out="$(MULK_TICKS=2 "$WORK/rover" 2>&1)"; ec=$?
  if [ $ec -eq 0 ] && grep -q "2000.500" <<<"$out" && grep -q "\[console\] 240" <<<"$out"; then
    ok "rover runs both tasks (units 2x1000.25 m, edit write-through, payload enums)"
    if grep -qE '^\[radio\] tx sealed=0x0000' <<<"$out"; then bad "radio-sink" "a sealed send still looks like a raw pointer/u64"
    else ok "radio sends are typed (no raw pointers, provenance labels)"; fi
  else
    bad "rover-run" "exit=$ec output mismatch"; echo "$out" | sed 's/^/        /'
  fi
else
  bad "rover-build" "see build log"; sed 's/^/        /' "$WORK/build.log" | tail -15
fi
if "$MULK" test "$EX" >"$WORK/test.log" 2>&1; then
  ok "native test blocks (mulk test examples/guarantee_rover)"
else
  bad "rover-tests" "mulk test failed"; tail -8 "$WORK/test.log" | sed 's/^/        /'
fi

echo "== Negative: compiler must refuse or trap =="
# Mirror just enough of the workspace so imports resolve inside the scratch dir.
mkdir -p "$WORK/ws/examples/guarantee_rover/negative/fixtures"
ln -s "$ROOT/std" "$WORK/ws/std"
cp "$EX/nav.mlk" "$EX/link.mlk" "$WORK/ws/examples/guarantee_rover/"
for fx in "$EX"/negative/fixtures/*.mlk.neg; do
  cp "$fx" "$WORK/ws/examples/guarantee_rover/negative/fixtures/$(basename "$fx" .neg)"
done

run_case() { # name, workdir, file
  local name="$1" wd="$2" file="$3" head code log ec
  head="$(head -1 "$file")"
  log="$WORK/$name.log"
  ( cd "$wd" && "$MULK" build "$file" -o "$WORK/$name.bin" >"$log" 2>&1 ); ec=$?
  case "$head" in
    "// expect-reject: any")
      if [ $ec -ne 0 ] && grep -qF "error[E" "$log"; then ok "$name rejected ($(grep -m1 -oE 'error\[E[0-9]+\]' "$log"))"
      elif [ $ec -ne 0 ]; then bad "$name" "no Mulk diagnostic; failed later: $(grep -m1 -E 'error' "$log" | cut -c1-140)"
      else bad "$name" "ACCEPTED; expected a Mulk diagnostic"; fi ;;
    "// expect-output-excludes-line: "*)
      code="${head#// expect-output-excludes-line: }"
      if [ $ec -ne 0 ]; then bad "$name" "did not build: $(grep -m1 -E '^error|error:' "$log")"; return; fi
      ( cd "$wd" && MULK_TICKS=1 "$WORK/$name.bin" >"$log.run" 2>&1 )
      if grep -qF -x -e "$code" "$log.run" || grep -q "^$(printf '%s' "$code" | sed 's/[][\\.*^$]/\\&/g')" "$log.run"; then
        bad "$name" "forged line present: $code"
      else ok "$name output has no forged line"; fi ;;
    "// expect-reject: "*)
      code="${head#// expect-reject: }"
      if [ $ec -ne 0 ] && grep -qF "$code" "$log"; then ok "$name rejected with $code"
      elif [ $ec -ne 0 ]; then bad "$name" "rejected, but without $code: $(grep -m1 -E '^error' "$log")"
      else bad "$name" "ACCEPTED; expected $code"; fi ;;
    "// expect-runtime-fail")
      if [ $ec -ne 0 ]; then bad "$name" "did not build: $(grep -m1 -E '^error|error:' "$log")"; return; fi
      ( cd "$wd" && MULK_TICKS=1 "$WORK/$name.bin" >"$log.run" 2>&1 ); ec=$?
      if [ $ec -ne 0 ]; then ok "$name traps at runtime ($(head -1 "$log.run"))"
      else bad "$name" "ran to completion: $(head -1 "$log.run")"; fi ;;
    "// expect-build-ok")
      if [ $ec -ne 0 ]; then bad "$name" "did not build: $(grep -m1 -E '^error|error:' "$log")"; return; fi
      ( cd "$wd" && MULK_TICKS=1 "$WORK/$name.bin" >"$log.run" 2>&1 ); ec=$?
      if [ $ec -eq 0 ]; then ok "$name builds and runs"; else bad "$name" "exit=$ec"; fi ;;
    *) bad "$name" "missing expect header" ;;
  esac
}

for neg in "$EX"/negative/n*.mlk.neg; do
  name="$(basename "$neg" .mlk.neg)"
  cp "$neg" "$WORK/ws/$name.mlk"
  run_case "$name" "$WORK/ws" "$WORK/ws/$name.mlk"
done

# Trusted-path spoof: an isolated project whose own folder is literally named std/crypto.
mkdir -p "$WORK/spoof/std/crypto"
cp "$EX/negative/spoof/std/crypto/evil.mlk.neg" "$WORK/spoof/std/crypto/evil.mlk"
cp "$EX/negative/spoof/main.mlk.neg" "$WORK/spoof/main.mlk"
run_case "n20_spoofed_std_crypto_declassify" "$WORK/spoof" "$WORK/spoof/main.mlk"

echo
echo "guarantee_rover: $pass passed, $fail failed"
if [ $fail -gt 0 ]; then printf '  failing: %s\n' "${failed[@]}"; exit 1; fi
