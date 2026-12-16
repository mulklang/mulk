#!/usr/bin/env bash
# course/labs/grade.sh: performance-based grader for Mulk course labs.
#
#   Grade your work:   bash course/labs/grade.sh L1-01 path/to/my_solution.mlk
#   Project labs:      bash course/labs/grade.sh L4-02 path/to/my_project_dir   (lab.directives instead of starter.mlk.lab)
#   Self-check labs:   bash course/labs/grade.sh --selfcheck
#       (every starter must fail with EXACTLY its seeded codes; every answer key must pass grading)
#
# Optional: a lab's support/ folder (other modules) is copied next to the file being graded.
# Each starter.mlk.lab begins with machine-read directives:
#   // lab: L1-01
#   // expect-starter-errors: E0304 E0305 ...  distinct codes the starter must produce
#   // expect-starter-runtime-fail              (alternative) starter builds but must trap at runtime
#   // forbid: declassify, _ =>                 comma-separated text that must not appear in a solution's code
#   // require: let secret, encrypt(            comma-separated text that must stay in a solution's code
#   // allow-max: console, radio                capabilities a solution may list in any `allow:`
#   // max-count: declassify(=1                 at most N occurrences of TEXT in a solution's code
#   // require-tests: 2                         minimum passing `test` blocks
#   // expect-output: [console] 65              a line the program must print (repeatable)
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
LABS="$ROOT/course/labs"
MULK="${MULK:-$ROOT/stage0/target/release/mulk}"
[ -x "$MULK" ] || { echo "mulk not found at $MULK (set MULK=...)"; exit 2; }
WORK="$(mktemp -d "${TMPDIR:-/tmp}/mulk_labs.XXXXXX")"; trap 'rm -rf "$WORK"' EXIT

directive() { # file key -> values (one per line)
  grep -E "^// $2:" "$1" | sed -E "s|^// $2:[[:space:]]*||"
}
code_only() { # strip // comments so directives and prose don't count
  sed -E 's|//.*$||' "$1"
}

grade() { # lab_dir solution_file -> 0 pass / 1 fail
  local dir="$1" sol="$2" starter="$1/starter.mlk.lab" name fails=0 w
  name="$(basename "$dir")"
  w="$WORK/$name.$RANDOM"; mkdir -p "$w"; cp "$sol" "$w/solution.mlk"
  [ -d "$dir/support" ] && cp -R "$dir/support/." "$w/"
  local f="$w/solution.mlk"
  note() { printf '    %-5s %s\n' "$1" "$2"; [ "$1" = FAIL ] && fails=$((fails+1)); return 0; }

  ( cd "$w" && "$MULK" fmt --check solution.mlk >/dev/null 2>&1 ) && note ok "formatted (mulk fmt --check)" || note FAIL "not canonically formatted: run mulk fmt"
  if ( cd "$w" && "$MULK" check solution.mlk >"$w/check.log" 2>&1 ); then note ok "mulk check: 0 errors"
  else note FAIL "mulk check: $(grep -m1 -oE 'error\[E[0-9]+\].{0,80}' "$w/check.log")"; fi

  # Official tests: the starter's `test` blocks are appended (renamed) so deleting or weakening tests cannot pass.
  local need; need="$(directive "$starter" require-tests | head -1)"; need="${need:-1}"
  local mine; mine="$(code_only "$f" | grep -cE '^test "')"
  awk '/^test "/{intest=1; sub(/^test "/, "test \"official: ")} intest{print} intest && /^}/{intest=0; print ""}' "$starter" > "$w/official.part"
  { cat "$f"; echo; cat "$w/official.part"; } > "$w/graded.mlk"
  if ( cd "$w" && "$MULK" test graded.mlk >"$w/test.log" 2>&1 ) && grep -q 'test result: ok' "$w/test.log"; then
    note ok "official tests pass ($(grep -c '^test "' "$w/official.part") blocks)"
  else note FAIL "official tests fail: $(grep -m1 -E 'panic|assert|FAIL|error\[' "$w/test.log" | cut -c1-110)"; fi
  [ "$mine" -ge "$need" ] && note ok "your file has $mine test block(s) (need $need)" || note FAIL "your file has $mine test block(s), need $need"

  local outs; outs="$(directive "$starter" expect-output)"
  if [ -n "$outs" ]; then
    ( cd "$w" && "$MULK" build solution.mlk -o "$w/bin" >"$w/build.log" 2>&1 && MULK_TICKS=1 "$w/bin" >"$w/run.log" 2>/dev/null )
    while IFS= read -r line; do
      grep -qxF -- "$line" "$w/run.log" 2>/dev/null && note ok "prints: $line" || note FAIL "missing output line: $line"
    done <<<"$outs"
  fi

  local item; local -a items=()
  IFS=',' read -ra items <<<"$(directive "$starter" forbid | head -1)"
  for item in ${items[@]+"${items[@]}"}; do item="$(echo "$item" | sed -E 's/^ +| +$//g')"; [ -z "$item" ] && continue
    code_only "$f" | grep -qF -- "$item" && note FAIL "forbidden construct used: '$item'" || note ok "does not use '$item'"
  done
  IFS=',' read -ra items <<<"$(directive "$starter" require | head -1)"
  for item in ${items[@]+"${items[@]}"}; do item="$(echo "$item" | sed -E 's/^ +| +$//g')"; [ -z "$item" ] && continue
    code_only "$f" | grep -qF -- "$item" && note ok "keeps '$item'" || note FAIL "required construct removed: '$item'"
  done

  local mc; while IFS= read -r mc; do [ -z "$mc" ] && continue
    local txt="${mc%=*}" lim="${mc##*=}" cnt; cnt="$(code_only "$f" | grep -oF -- "$txt" | wc -l | tr -d ' ')"
    [ "$cnt" -le "$lim" ] && note ok "uses '$txt' $cnt time(s) (max $lim)" || note FAIL "uses '$txt' $cnt time(s), max $lim"
  done <<<"$(directive "$starter" max-count)"

  local maxcap; maxcap="$(directive "$starter" allow-max | head -1 | tr -d ' ')"
  if grep -qE '^// allow-max:' "$starter"; then
    local caps extra=""
    caps="$(code_only "$f" | grep -oE 'allow:[[:space:]]*\[[^]]*\]' | sed -E 's/allow:[[:space:]]*\[//; s/\]//' | tr ',' '\n' | sed -E 's/^ +| +$//g; s/\(.*//' | grep -v '^$' | sort -u)"
    for c in $caps; do case ",$maxcap," in *",$c,"*) ;; *) extra="$extra $c";; esac; done
    [ -z "$extra" ] && note ok "capabilities within [${maxcap}]" || note FAIL "capability widened:$extra (allowed: ${maxcap:-none})"
  fi

  [ $fails -eq 0 ]
}

starter_check() { # lab_dir -> 0 if the starter fails exactly as declared
  local dir="$1" starter="$1/starter.mlk.lab" w name want got
  name="$(basename "$dir")"; w="$WORK/start.$name"; mkdir -p "$w"; cp "$starter" "$w/starter.mlk"
  [ -d "$dir/support" ] && cp -R "$dir/support/." "$w/"
  ( cd "$w" && "$MULK" build starter.mlk -o "$w/bin" >"$w/log" 2>&1 ); local ec=$?
  if grep -qE '^// expect-starter-runtime-fail' "$starter"; then
    [ $ec -ne 0 ] && { echo "    FAIL  starter should build but did not: $(grep -m1 -E 'error' "$w/log")"; return 1; }
    ( cd "$w" && MULK_TICKS=1 ./bin >"$w/run" 2>&1 ) && { echo "    FAIL  starter ran cleanly; expected a runtime trap"; return 1; }
    echo "    ok    starter traps at runtime: $(grep -m1 -iE 'panic|overflow' "$w/run")"; return 0
  fi
  want="$(directive "$starter" expect-starter-errors | tr ' ' '\n' | grep -v '^$' | sort -u | tr '\n' ' ')"
  got="$(grep -oE 'error\[E[0-9]+\]' "$w/log" | grep -oE 'E[0-9]+' | sort -u | tr '\n' ' ')"
  if [ "$want" = "$got" ]; then echo "    ok    starter seeds exactly: $want"; return 0; fi
  echo "    FAIL  starter seeds [$got], expected [$want]"; return 1
}


# ---- project labs (lab-type: project): a whole package with Mulk.toml, Mulk.lock, deps/ and src/ ----
toml_code() { sed -E 's|#.*$||' "$1"; }
dep_lines() { toml_code "$1" | grep -E '^[A-Za-z0-9_]+ *= *\{.*version' ; }

project_codes() { # projdir logfile -> runs approve + dep checks, appends output to logfile
  local p="$1" log="$2" line name ver
  ( cd "$p" && "$MULK" approve --check ) >>"$log" 2>&1
  while IFS= read -r line; do [ -z "$line" ] && continue
    name="$(echo "$line" | sed -E 's/^([A-Za-z0-9_]+).*/\1/')"; ver="$(echo "$line" | sed -E 's/.*version *= *"([^"]+)".*/\1/')"
    if [ -f "$p/deps/$name-$ver.mlk" ]; then ( cd "$p" && "$MULK" check --dep "$name" "deps/$name-$ver.mlk" ) >>"$log" 2>&1
    else echo "error[E0290]: vendored dependency deps/$name-$ver.mlk not found" >>"$log"; fi
  done <<<"$(dep_lines "$p/Mulk.toml")"
}

grade_project() { # lab_dir projdir
  local dir="$1" src="$2" spec="$1/lab.directives" fails=0 w item
  note() { printf '    %-5s %s\n' "$1" "$2"; [ "$1" = FAIL ] && fails=$((fails+1)); return 0; }
  w="$WORK/proj.$RANDOM"; mkdir -p "$w"; cp -R "$src/." "$w/"; rm -rf "$w/.mulk-cache" "$w/src/.mulk-cache"
  [ -f "$w/Mulk.toml" ] || { note FAIL "no Mulk.toml in $src"; return 1; }
  local -a items=()
  IFS=',' read -ra items <<<"$(directive "$spec" require-toml | head -1)"
  for item in ${items[@]+"${items[@]}"}; do item="$(echo "$item" | sed -E 's/^ +| +$//g')"; [ -z "$item" ] && continue
    toml_code "$w/Mulk.toml" | grep -qF -- "$item" && note ok "Mulk.toml has '$item'" || note FAIL "Mulk.toml lacks '$item'"; done
  items=(); IFS=',' read -ra items <<<"$(directive "$spec" forbid-toml | head -1)"
  for item in ${items[@]+"${items[@]}"}; do item="$(echo "$item" | sed -E 's/^ +| +$//g')"; [ -z "$item" ] && continue
    toml_code "$w/Mulk.toml" | grep -qF -- "$item" && note FAIL "Mulk.toml contains forbidden '$item'" || note ok "Mulk.toml avoids '$item'"; done
  items=(); IFS=',' read -ra items <<<"$(directive "$spec" require-files | head -1)"
  for item in ${items[@]+"${items[@]}"}; do item="$(echo "$item" | sed -E 's/^ +| +$//g')"; [ -z "$item" ] && continue
    [ -f "$w/$item" ] && note ok "has $item" || note FAIL "missing $item"; done
  : >"$w/policy.log"; project_codes "$w" "$w/policy.log"
  if grep -qE 'error\[?E[0-9]+|E0[0-9]{3}:' "$w/policy.log"; then note FAIL "policy: $(grep -m1 -oE 'E0[0-9]{3}[]:]?.{0,100}' "$w/policy.log")"
  else note ok "mulk approve --check and every vendored dependency pass policy"; fi
  ( cd "$w" && "$MULK" ci src >"$w/ci.log" 2>&1 ) && grep -q 'manifest=ok' "$w/ci.log" && note ok "mulk ci src: $(grep -oE 'manifest=.*' "$w/ci.log")" || note FAIL "mulk ci src: $(tail -1 "$w/ci.log")"
  local outs; outs="$(directive "$spec" expect-output)"
  if [ -n "$outs" ]; then
    ( cd "$w" && "$MULK" build src/main.mlk -o "$w/bin" >/dev/null 2>&1 && MULK_TICKS=1 "$w/bin" >"$w/run.log" 2>/dev/null )
    while IFS= read -r line; do grep -qxF -- "$line" "$w/run.log" 2>/dev/null && note ok "prints: $line" || note FAIL "missing output line: $line"; done <<<"$outs"
  fi
  [ $fails -eq 0 ]
}

starter_check_project() { # lab_dir
  local dir="$1" w want got; w="$WORK/pstart.$RANDOM"; mkdir -p "$w"; cp -R "$dir/project/." "$w/"
  : >"$w/log"; project_codes "$w" "$w/log"
  want="$(directive "$dir/lab.directives" expect-starter-errors | tr ' ' '\n' | grep -v '^$' | sort -u | tr '\n' ' ')"
  got="$(grep -oE 'E0[0-9]{3}' "$w/log" | sort -u | tr '\n' ' ')"
  [ "$want" = "$got" ] && { echo "    ok    starter project seeds exactly: $want"; return 0; }
  echo "    FAIL  starter project seeds [$got], expected [$want]"; return 1
}

lab_dir_for() { ls -d "$LABS/$1"* 2>/dev/null | head -1; }

if [ "${1:-}" = "--selfcheck" ]; then
  total=0; bad=0
  for dir in "$LABS"/L*-*/; do dir="${dir%/}"; id="$(basename "$dir" | cut -d- -f1-2)"; total=$((total+1))
    echo "== $id ($(basename "$dir"))"
    if [ -f "$dir/lab.directives" ]; then
      starter_check_project "$dir" || bad=$((bad+1))
      if [ -d "$LABS/answers/$id" ]; then grade_project "$dir" "$LABS/answers/$id" || bad=$((bad+1)); else echo "    FAIL  no answer key"; bad=$((bad+1)); fi
      continue
    fi
    starter_check "$dir" || bad=$((bad+1))
    if [ -f "$LABS/answers/$id.mlk" ]; then grade "$dir" "$LABS/answers/$id.mlk" || bad=$((bad+1)); else echo "    FAIL  no answer key"; bad=$((bad+1)); fi
  done
  echo; echo "labs selfcheck: $total labs, $bad problem(s)"; [ $bad -eq 0 ]; exit
fi

[ $# -eq 2 ] || { sed -n '2,8p' "$0"; exit 2; }
dir="$(lab_dir_for "$1")"; [ -n "$dir" ] || { echo "unknown lab $1"; exit 2; }
echo "== Grading $(basename "$dir") :: $2"
if [ -f "$dir/lab.directives" ]; then
  if grade_project "$dir" "$2"; then echo "RESULT: PASS"; else echo "RESULT: NOT YET (fix the FAIL lines above)"; exit 1; fi; exit 0
fi
if grade "$dir" "$2"; then echo "RESULT: PASS"; else echo "RESULT: NOT YET (fix the FAIL lines above)"; exit 1; fi
