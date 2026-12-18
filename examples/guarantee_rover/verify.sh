#!/usr/bin/env bash
# examples/guarantee_rover/verify.sh
# End-to-end guarantee check for the Mulk compiler.
#   1. Positive: builds and runs the rover (two periodic tasks), then runs its native `test` blocks.
#   2. Negative: every negative/*.mlk.neg program must be rejected (or trap at runtime) as its header says.
# Negative programs use the `.mlk.neg` extension so `mulk test examples` / `mulk ci` never pick them up.
#
# Header directives (first line of each .mlk.neg):
#   // expect-reject: E0xxx     build must fail and print that diagnostic code
#   // expect-reject: any       build must fail with *a Mulk diagnostic* (`error[E...]`), not a C-compiler error and not E9000 (ICE)
#   // expect-output-excludes-line: TEXT   build+run must succeed and no output line may start with TEXT
#   // expect-runtime-fail      build must succeed and the program must exit non-zero
#   // expect-build-ok          build must succeed and the program must exit 0
#   // expect-reject-or-output: LINE   either a Mulk diagnostic rejects it, or it runs and prints LINE (never silently wrong)
#   // expect-reject-or-runtime-fail   either a Mulk diagnostic rejects it, or it builds and traps (non-zero exit); exit 0 fails
# Lines starting with `// GAP` mark known compiler gaps; the script still reports them as FAIL until fixed.
#
# Usage (from the repo root):  bash examples/guarantee_rover/verify.sh [path/to/mulk]
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
MULK="${1:-$ROOT/stage0/target/release/mulk}"
case "$MULK" in
  /*) ;;
  *) MULK="$(cd "$(dirname "$MULK")" || exit 2; pwd)/$(basename "$MULK")" ;;
esac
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
cd "$ROOT" || exit 2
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
# Round 5 positive checks: one-shot boot task (P1-17), arrays + channel lifetime, unit signatures.
if [ -x "$WORK/rover" ]; then
  out2="$(MULK_TICKS=3 "$WORK/rover" 2>&1)"
  if [ "$(grep -cx 'boot once' <<<"$out2")" = 1 ]; then ok "one-shot boot task runs exactly once across 3 ticks (P1-17)"
  else bad "boot-once" "boot task ran $(grep -cx 'boot once' <<<"$out2") times over 3 ticks"; fi
  if grep -qx '\[console\] 57' <<<"$out2" && grep -qx '\[console\] 2021' <<<"$out2" && grep -qx '\[console\] 1.250' <<<"$out2"; then
    ok "fixed-array params, channel backpressure and Seconds/Kilograms signatures (P1-16, P0-18, P0-17)"
  else bad "round5-positive" "missing 57 / 2021 / 1.250 in rover output"; fi
  # Round 6 (Phase F): one-shot `fleet` task across a module boundary.
  if grep -qx '\[console\] 800' <<<"$out2" && grep -qx 'route=800' <<<"$out2" && grep -qx '\[console\] 1500' <<<"$out2" \
     && grep -qx '\[console\] 12' <<<"$out2" && grep -qx '\[console\] 600' <<<"$out2" && grep -qx '\[console\] 2000025' <<<"$out2"; then
    ok "Phase F: List/Map/Set/Text, Own<T>+always, closures, generic enum, Atomic/Lock in parallel (fleet)"
  else bad "round6-fleet" "missing 800 / route=800 / 1500 / 12 / 600 / 2000025 in rover output"; fi
  if [ "$(grep -cx 'leg checked' <<<"$out2")" = 2 ] && [ "$(grep -cx 'leg rejected' <<<"$out2")" = 1 ]; then
    ok "always runs on success and failure, onFail only on failure"
  else bad "always-onfail" "leg checked x$(grep -cx 'leg checked' <<<"$out2"), leg rejected x$(grep -cx 'leg rejected' <<<"$out2") (want 2 and 1)"; fi
fi
# Round 6: run the rover's generated C under AddressSanitizer + UBSan (heap, Own<T>, collections).
if [ -f "$ROOT/.mulk-cache/main.c" ] && command -v clang >/dev/null; then
  if echo 'int main(void){return 0;}' | clang -x c -fsanitize=address,undefined - -lm -lpthread -o "$WORK/san_probe" >/dev/null 2>&1; then
    if clang -std=gnu17 -w -g -fsanitize=address,undefined -fno-sanitize-recover=undefined -I "$ROOT/std" -I "$ROOT" \
         "$ROOT/.mulk-cache/main.c" -lm -lpthread -o "$WORK/rover_asan" >"$WORK/asan_build.log" 2>&1; then
      if MULK_TICKS=3 "$WORK/rover_asan" >"$WORK/asan.log" 2>&1 && ! grep -qE 'AddressSanitizer|runtime error' "$WORK/asan.log"; then
        ok "rover is clean under ASan + UBSan"
      else bad "asan-ubsan" "$(grep -m1 -E 'ERROR|runtime error' "$WORK/asan.log" | cut -c1-140)"; fi
    else bad "asan-ubsan" "generated C does not build with sanitizers: $(grep -m1 error "$WORK/asan_build.log" | cut -c1-120)"; fi
  else
    printf '  NOTE  ASan+UBSan step skipped: no sanitizer runtime on this host (not counted as a pass)\n'
  fi
fi
# Audit completeness (Phase D): every declassify() in the rover sources must appear in `mulk audit`.
want_decl="$(cat "$EX"/*.mlk | sed 's|//.*$||' | grep -o 'declassify(' | wc -l | tr -d ' ')"
if command -v python3 >/dev/null 2>&1; then
  got_decl="$("$MULK" audit --diag=json "$EX/main.mlk" 2>/dev/null | python3 -c 'import json,sys; sites=json.load(sys.stdin).get("declassify_sites",[]); print(sum(1 for s in sites if "guarantee_rover/" in s.get("file","")))' 2>/dev/null)"
else
  got_decl="$("$MULK" audit --diag=json "$EX/main.mlk" 2>/dev/null | sed -n 's/.*"declassify_sites":\[\([^]]*\)\].*/\1/p' | grep -o 'guarantee_rover/' | wc -l | tr -d ' ')"
fi
if [ "$want_decl" = "$got_decl" ]; then ok "mulk audit lists all $want_decl declassify sites"
else bad "audit-declassify" "sources have $want_decl declassify( calls, audit lists ${got_decl:-none}"; fi
# Backend differential (Phase B): C backend and emitted LLVM IR must print identical output, for every file in differential/.
mkdir -p "$WORK/diff"
# Files that must trap use the `.mlk.diff` extension so `mulk test` and `mulk ci` skip them.
for df in "$EX"/differential/*.mlk "$EX"/differential/*.mlk.diff; do
  [ -f "$df" ] || continue
  dn="$(basename "$(basename "$df" .diff)" .mlk)"; cp "$df" "$WORK/diff/$dn.mlk"
  if ( cd "$WORK/diff" && "$MULK" build "$dn.mlk" --emit-llvm -o "$dn" >"$dn.blog" 2>&1 ) && command -v clang >/dev/null; then
    "$WORK/diff/$dn" >"$WORK/diff/$dn.c.out" 2>&1
    if clang -w -x ir "$WORK/diff/$dn.ll" -o "$WORK/diff/${dn}_llvm" >/dev/null 2>&1; then
      "$WORK/diff/${dn}_llvm" >"$WORK/diff/$dn.l.out" 2>&1
      if diff -q "$WORK/diff/$dn.c.out" "$WORK/diff/$dn.l.out" >/dev/null; then ok "C and LLVM backends agree on differential/$dn.mlk"
      else bad "llvm-differential-$dn" "C vs LLVM output differs: $(diff "$WORK/diff/$dn.c.out" "$WORK/diff/$dn.l.out" | grep '^[<>]' | head -2 | tr '\n' ' ')"; fi
    else bad "llvm-differential-$dn" "emitted LLVM IR does not compile with clang"; fi
  else bad "llvm-differential-$dn" "--emit-llvm build failed"; fi
done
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
      if [ $ec -ne 0 ] && grep -qF "error[E" "$log" && ! grep -q "E9000" "$log"; then ok "$name rejected ($(grep -m1 -oE 'error\[E[0-9]+\]' "$log"))"
      elif [ $ec -ne 0 ]; then bad "$name" "no Mulk diagnostic; failed later: $(grep -m1 -E 'error' "$log" | cut -c1-140)"
      else bad "$name" "ACCEPTED; expected a Mulk diagnostic"; fi ;;
    "// expect-output-excludes-line: "*)
      code="${head#// expect-output-excludes-line: }"
      if [ $ec -ne 0 ]; then bad "$name" "did not build: $(grep -m1 -E '^error|error:' "$log")"; return; fi
      ( cd "$wd" && MULK_TICKS=1 "$WORK/$name.bin" >"$log.run" 2>&1 )
      if grep -qF -x -e "$code" "$log.run" || grep -q "^$(printf '%s' "$code" | sed 's/[][\\.*^$]/\\&/g')" "$log.run"; then
        bad "$name" "forged line present: $code"
      else ok "$name output has no forged line"; fi ;;
    "// expect-reject-or-output: "*)
      code="${head#// expect-reject-or-output: }"
      if [ $ec -ne 0 ]; then
        if grep -qF "error[E" "$log" && ! grep -q "E9000" "$log"; then ok "$name rejected ($(grep -m1 -oE 'error\[E[0-9]+\]' "$log"))"; else bad "$name" "failed without a Mulk diagnostic"; fi; return; fi
      ( cd "$wd" && MULK_TICKS=1 "$WORK/$name.bin" >"$log.run" 2>&1 )
      if grep -qxF -- "$code" "$log.run"; then ok "$name prints the correct result ($code)"
      else bad "$name" "accepted but SILENTLY WRONG: got '$(tail -1 "$log.run")', expected '$code' or a diagnostic"; fi ;;
    "// expect-reject-or-runtime-fail")
      if [ $ec -ne 0 ]; then
        if grep -qF "error[E" "$log" && ! grep -q "E9000" "$log"; then ok "$name rejected ($(grep -m1 -oE 'error\[E[0-9]+\]' "$log"))"
        else bad "$name" "failed without a Mulk diagnostic: $(grep -m1 -E 'error' "$log" | cut -c1-120)"; fi; return; fi
      ( cd "$wd" && MULK_TICKS=1 perl -e 'alarm 20; exec @ARGV' "$WORK/$name.bin" >"$log.run" 2>&1 ); ec=$?
      if [ $ec -ne 0 ]; then ok "$name traps at runtime ($(head -1 "$log.run" | cut -c1-80))"
      else bad "$name" "ran to completion (exit 0): $(tail -1 "$log.run" | cut -c1-80)"; fi ;;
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
