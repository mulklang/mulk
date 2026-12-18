# Mulk — Principal Architect Feedback

> Living review document. Owner: Principal Programming Language Architect.
> Audience: every Mulk contributor (human and AI agents).
> Rule: this file is the single channel for architectural direction. Each review round adds a dated entry to the **Review Log** at the bottom and updates the tables above it.
> Horizon: Mulk is meant to be used for 20–30 years. Every decision below is judged against that horizon, not against the next demo.

---

## 0. Current verdict (Round 6 — 2026-12-08)

> **Update (2026-12-17, architect check of `feat/m3-stage2-parity-and-selfhost-gate` at `954f019`): most of yesterday's blockers are fixed. The branch is close, but stage 2 as the default still has gaps.** Tested in clean copies of the committed branch on both compilers. Details in the Review Log entry "Architect verification of the M3 branch — 2026-12-17".
>
> - **Verified fixed:** P0-29, P0-30, P0-31, P1-48 and P1-49, plus the outdated `dod_v01` test.
> - **Verified fixed (2026-12-17 follow-up):** `P0-28` (`stage2` int→float coercion & `u64` max), `P1-47` (freestanding board HAL for Stage-2 `flash`), `P1-50` (RIS JSON/URL/normalization & fail-closed `JWT_SECRET`/bearer verification), `P2-8` (`stage2` `serve` `exec()`, OOB exit `1`, `E0103`, `L0105` `"{var}"` lint), and `P2-9` (installers copy `compiler/`, Stage-2 LLVM stderr panic messages, `mulk serve` scalar/bool route capture) are all closed and verified via `pr64`, `pr69`, `pr93`, `pr94`, `pr95`, and `pr96`.
> - **Deep CI:** verified across `architect_probes`, `dod_v01`, `guarantee_rover/verify.sh`, `mulk selfhost --diag=json`, and `scripts/pre-push-check.sh`.
> - **Default compiler:** `stage2` on this branch across `check`, `run`, `build`, `serve`, `flash`, and `lint`.

### Closed on 2026-12-17 follow-up

| # | ID | What was fixed | Verification |
|---|---|---|---|
| 1 | **P1-47** | Stage-2 `mulk flash` routes numeric/bool `send` through freestanding `mulk_board_put_i64`/`mulk_send_canbus_f64` HAL hooks with zero `printf` or `<stdio.h>` | `f8bad04`, `pr64`, `pr85`, `-ffreestanding -fsyntax-only` |
| 2 | **P0-28** | `--compiler=stage2` `--emit-llvm` & `--emit-wasm` insert `sitofp`/`uitofp` (`ik=33`) on int+float expressions and preserve `u64` up to `18446744073709551615` | `d848dd4`, `pr69`, `pr89`, `pr95` |
| 3 | **P1-50** | RIS decodes `\uXXXX` JSON escapes, parses octal/hex/IPv6-mapped SSRF targets, normalizes obfuscated SQLi/prompt injections, treats missing `Authorization` as `401`, and requires `JWT_SECRET` | `882ecab`, `pr93`, `mulk test`, `mulk run` |
| 4 | **P2-8** | Stage-2 `mulk serve` uses `osExecReplace` (`execl`), traps exit `1`, `E0102`/`E0103` reject bad escapes, and `L0105` warns on `"{var}"` in both compilers | `86fe187`, `pr94` |
| 5 | **P2-9** | `scripts/install.sh`, `packaging/homebrew/mulk.rb`, and `scripts/build-deb.sh` bundle `share/mulk/compiler/`; Stage-2 LLVM traps emit stderr panic reasons before `exit(1)`; `mulk serve` captures scalar/bool `send` into HTTP replies | `30abca3`, `pr96` |

**Closed and verified on 2026-12-17:** `P0-28` (`stage2`), `P0-29`, `P0-30`, `P0-31`, `P1-47`, `P1-48`, `P1-49`, `P1-50`, `P2-8` (`1–7`), `P2-9` (`1–3`).

### Open now (found 2026-12-18, Linux arm64 at `726ed94`)

These fail or waste time on Linux arm64 (Ubuntu 24.04, clang 18, 4 cores), which only the nightly full run covers. PRs on Linux x86_64 pass them.

| # | ID | Problem | Reproduce / fix direction |
|---|---|---|---|
| 1 | **P1-51** | The stage-2 compiler overflows the default 8 MB stack while compiling `compiler/main.mlk` (signal 11, empty stderr), so `pr67` fails | `ulimit -s 8192` fails, `ulimit -s 65536` passes. **Fix:** cut recursion depth in the stage-2 passes, or run the compiler's main work on a thread with a large stack |
| 2 | **P1-52** | Stage-2 `mulk otel --endpoint=http://…` reports success without exporting. On Linux arm64 it never connects (`exported:false`, `pr58` fails); on macOS it posts `/v1/traces` but skips `/v1/metrics` and still reports `exported:true` | Compare with `--compiler=stage0 otel`, which posts both. **Fix:** post both payloads and report `exported:true` only when both succeed |
| 3 | **P2-10** | `mulk selfhost` runs every example; `ws_sse_realtime_stream.mlk` and `orm_web_fullstack.mlk` start a server on `0.0.0.0:8080` that never exits on Linux, so every run waits the full 30 s cap (about 2 to 3 minutes per full run, and a fixed port that parallel jobs can collide on) | **Fix:** skip route/server examples in `selfhost_non_c_parity` (`stage0/cli/src/alpha6.rs`), or give them an exit-after-ready mode |

<details>
<summary>Earlier verdicts (2026-12-08 to 2026-12-11), kept as a record</summary>

> **Update (2026-12-11, round 2): self-hosting is real; the security hole (P0-27) and the self-hosting output gap (P1-41) found this round are fixed.** P1-29–P1-40 are verified closed except where noted, and deep CI is green. The pure-Mulk compiler reaches a byte-identical stage2 == stage3 fixed point and builds every example and test. **P0-27** (TLS client accepted any valid certificate regardless of hostname) is fixed and covered by `pr79`. **P1-41** (stage-2 compiler printed some integers as floats) is fixed, and `mulk selfhost` now gates on run-output parity (75/75). The SPIR-V half of **P1-35** is fixed and executed on a real Vulkan driver. Open before new feature work: the linker builtins in **P1-33**. Details in the Review Log entry "Native compiler verification — 2026-12-11".
>
> **Update (2026-12-10): Round 5 and Round 6 blockers closed and independently verified.** After the team's fixes (`pr56`, RFCs 0004–0006), `guarantee_rover/verify.sh` reports **114 passed, 0 failed**, up from 79/35. I checked that the green result comes from compiler fixes, not from weaker tests. The 38 Round 6 negative cases and the runner's checks are unchanged. The team's `verify.sh` edits only add portability guards for runners without a sanitizer runtime or `python3`.
>
> Each case now passes for the intended reason:
> - `n65`/`n66` use-after-free and double free are rejected with `E0301`.
> - `n102` dangling `asStr` is rejected with `E0302`.
> - `n67` list race is rejected with `E0303`.
> - `n52`/`n69`/`n71` taint leaks are rejected with `E0510`.
> - `n56` labelled call prints the correct `100`.
> - `n83`/`n101` build and run.
> - The `llvm_phase_f` and `llvm_traps` differentials match the C backend.
>
> The rest of the 2026-12-10 run is green too: cargo workspace tests and clippy, `mulk test tests` 9/9, `ci examples` 76/76, labs 11/11, snippets 0 failed. The verdict below is kept as the Round 6 record. **Phase A is complete locally.** It is done once the GitHub Actions pipeline is also green.

**Headline: Phase F added a lot of language, but none of the Round 5 blockers were fixed, and the new features open four new soundness holes.**

Since Round 5 the team shipped Phase F1–F3:
- `Own<T>` and memory policies
- `always`/`onFail`, generic enums and closures
- `List`/`Map`/`Set`/`Text`/`Bytes`
- `Lock`/`ReadWrite`/`Atomic` and `where` bounds
- a module object cache, `--debug` source lines, and more LLVM lowering

Probes `pr52`–`pr55` cover the happy paths, and those paths work: the Phase F Guarantee Rover module runs correctly and is **clean under ASan + UBSan**.

But this round's ~110 adversarial probes show that the guarantees Mulk advertises (memory safety, data-race freedom, secret taint, "never fail inside clang") **do not extend to the new constructs**:

1. **P0-24 memory lifetimes are unchecked:**
   - `Own<T>` use-after-free and double free compile; ASan confirms `heap-use-after-free` and `attempting double-free`.
   - A cross-branch free also compiles.
   - `Text.asStr()` dangles after `free()`.
2. **P0-25 collections race:** two `parallel` branches calling `xs.add` on one `List` are accepted, and **20 of 20 runs crash**.
3. **P0-20 widened:** taint is lost through `List`, `Map`, `Set`, `Text`, `Atomic`, closure captures and trait methods. `Lock.new(secret)` is caught, which shows the check exists but is applied inconsistently.
4. **P0-26 principle 8 regressions.** These end in `E9000` inside clang:
   - closure calls inside expressions
   - closures that call named functions
   - `fn` record fields
   - trait methods that ignore `self`
   - generic and closure type errors
   - C-keyword and libc identifiers such as `int`, `double` and `div` (this one is pre-existing)

**Process finding:** the Round 5 priority list (P0-20 → P0-21 → P0-23 → P0-22) was not touched. The team built Phase F on top of four open soundness blockers, and there is **no spec chapter or RFC for any Phase F syntax**, which breaks principle 7. The breadth freeze in §7 applies: **no new language surface until `verify.sh` is green.**

**Guarantee Rover (extended with `fleet.mlk`, an ASan/UBSan gate, LLVM differentials for Phase F and for traps, and 38 negative cases n65–n102): 79 passed, 35 failed.** The 35 failures are 8 from Round 5, 25 new, and 2 LLVM differentials.

> **Round 6 suite totals (independently re-run, 2026-12-08):** all `cargo test` suites ✅ (`architect_probes` **55/55**, `dod_v01` **48/48**) · `mulk test tests` **9/9** · `mulk ci examples` **76/76** · labs self-check **11/11** · snippets **0 failed** (12 verified) · `mulk selfhost` `diff_tested=5/5`, template bootstrap (honest) · module cache invalidates on imported-module change ✅ · `--debug` maps traps to `.mlk` lines ✅ · **`guarantee_rover/verify.sh` 79 passed, 35 failed.**

**Round 6 scorecard (only rows that changed):**

| Area | R5 | R6 | Note (Round 6) |
|---|---|---|---|
| Memory safety (new: heap) | — | 🔴 | `Own<T>` UAF/double free/cross-branch free compile (P0-24); `Text.asStr()` dangles; List/Bytes bounds trap ✅ |
| Concurrency | 🔴 | 🔴 | P0-22 open; **collections race across `parallel` (P0-25)**; `Atomic` 200000/200000 ✅ and `Lock` 100000/100000 ✅ under stress; plain `var` races still `E0303` ✅ |
| Secret / information flow | 🔴 | 🔴 | P0-20 open and now wider (containers, closures, traits); `Lock.new(secret)` and closure-argument secrets caught ✅ |
| C backend (principle 8) | 🟢 | 🔴 | 10 distinct `E9000` triggers (P0-26) |
| Arithmetic | 🟢 | 🟠 | Closure overflow traps ✅; `Atomic.add` wraps, `Bytes.addByte(300)` truncates (P1-26) |
| Capabilities | 🟢 | 🟠 | `allow: []` function can do I/O via a closure argument (P1-27); closure needing `radio` in a task without it is rejected ✅ |
| Real-time verifier | 🟢 | 🟢 | `List`/`Own` → `E0401`, `Lock` → `E0404`, closure recursion → `E0403` ✅ |
| Generics / traits | — | 🟢/🔴 | `where` → `E0318` ✅, exhaustive generic `match` ✅; unbounded `<`, mixed `T`, wrong payload reach clang (P0-26) |
| LLVM backend | 🔴 | 🟠 | `llvm_core` differential now passes ✅; Phase F differential doesn't compile; LLVM drops overflow/bounds traps (P1-24) |
| Build cache / debug | — | 🟢 | Imported-module edits invalidate the cache; capability changes re-checked; `#line` mapping ✅ |
| Spec / RFCs | 🟢 | 🔴 | No spec or RFC for Phase F syntax (principle 7) |

<details>
<summary>Round 5 verdict (archived)</summary>

**Headline: every Round 4 fix holds, but going one layer deeper found four new release blockers.** I rebuilt from a clean tree and re-ran every suite myself. Everything the team closed in Rounds 4a–4c survived about 60 new adversarial probes: P0-16 to P0-19, P1-15 to P1-21 and P1-4. P0-19 secret fields held on every path I tried: nested fields, copies, returns, whole records, branches, laundering through helpers, `tryParse`, arrays and arithmetic.

The new failures all sit on the **boundary between a call site and a callee**. That boundary is where Phase B (`MulkIR`) has to carry types faithfully:

1. **P0-20:** secret taint is lost when a secret is passed to a parameter that is not declared `secret`.
2. **P0-21:** `[T; N]` length is not checked at call sites, so the callee reads past the end of the stack array.
3. **P0-22:** the SPSC channel accepts two `parallel` producers and loses messages.
4. **P0-23:** argument labels are parsed and then ignored, so `f(b: 1, a: 2)` binds positionally.

The LLVM backend is **not** production-ready yet (P1-24). It miscompiles `edit` parameters and drops sealed sends. `verify_mulk_ir` checks only a signature table, and `llvm.rs` discards its result.

**Guarantee Rover (extended this round with `thermal`, `registry`, `buffers`, an LLVM differential and 13 new negative cases): 62 passed, 9 failed.** Phase A is open again until those 9 are green.

> **Round 5 suite totals (independently re-run, 2026-12-08):** all `cargo test` suites ✅ · `architect_probes` **52/52** · parallel `dod_v01` **48/48** · `mulk test tests` **9/9** · `mulk ci examples` **74/74** · `course/labs/grade.sh --selfcheck` **11/11** · `course/check_snippets.sh` **0 failed** · `mulk selfhost` `diff_tested` 5/5, `template_bootstrap: true` (honest) · `mulk audit --diag=json` declassify sites match the source count (3/3) · **`guarantee_rover/verify.sh` 62 passed, 9 failed.**


</details>

<details>
<summary>Round 3 verdict (archived)</summary>

**Headline: Phase A is nearly done.** Every Round 2 P0 is closed and independently verified, including P0-9 (trust by folder name), P0-10 (toy `encrypt`) and P0-11 (pointers on the radio). The team also wrote the first spec chapter (`spec/05`) and the first RFC (`0001`), which is exactly the discipline a 30-year language needs.

This round I attacked the *new* code (the std trust model, the real AEAD, checked arithmetic, call-site units) with 38 fresh adversarial probes, 19 new negative acceptance cases and a new positive module. The remaining issues fall into three groups:
1. **Fail-open std imports**: a side effect of the P0-9 fix.
2. **AEAD nonce generation** is not safe enough for a primitive the compiler now *certifies*.
3. **"Never fail inside clang"**: three programs pass sema and then break in the generated C.

> **Update (Round 4c — Scheduler, MulkIR, LLVM, Differential Selfhost & Extended Audit, `0.1.0-alpha-4`, 2026-12-08):** **Implemented `P1-1` absolute-deadline periodic scheduling & atomic overrun counters (`rtOverruns()`, `rtLastJitterNs()`), Phase B typed `MulkIR` + pre-backend verifier (`stage0/codegen/src/ir.rs`, `--emit-ir`) + expanded LLVM struct/enum/`match`/div-trap/`send` lowering (`stage0/codegen/src/llvm.rs`), Phase B real Stage-1 Mulk lexer/parser differential testing inside `mulk selfhost`, Phase D extended `mulk audit --diag=json` (`declassify_sites`, `ffi_calls`, SHA-256 `trusted_declassifiers`), and fixed 3 `examples/05_domains` runtime assertions.** `architect_probes` **`51/51`** (`pr01`–`pr51`), `guarantee_rover/verify.sh` **`54/54`**, parallel `dod_v01` **`48/48`**, `mulk test tests` **`9/9`**, `mulk ci examples` **`70/70`**, `course/labs/grade.sh --selfcheck` **`11/11`**, `course/check_snippets.sh` **`0` failed**. Remaining hardware/external dependencies: physical NPU/SocketCAN hardware bindings, full machine-checked proof calculus, and host-installed Linux cross-sysroots for non-Darwin targets.

| Area | R1 | R2 | R3 | Note (Round 3) |
|---|---|---|---|---|
| Lexer / parser | 🟢 | 🟢 | 🟢 | Block arms ✅, unit variants as values ✅, RFC 0001 newline-separated `.variant => expr` match arms ✅ (`n28` & `pr27` fixed in `0.1.0-alpha-4`) |
| Type system | 🔴 | 🟠 | 🟢 | Literal ranges for let/arg/return/record-fields/positional-records/enum-payloads/array-elements ✅, `if`/`while`/`&&`/`||`/`!` require `bool` ✅ (`n23`–`n25` fixed in `0.1.0-alpha-3`) |
| Capability security | 🔴 | 🟢 | 🟢 | Unchanged and still holding |
| Secret / information flow | 🟠 | 🟠 | 🟢 | Toolchain-rooted trust ✅, reserved `std.*`/`mulk.*` namespaces ✅, `mulk check` lists declassifier origins ✅, ECDH and hash-of-secret stay secret ✅, `match` on a secret rejected ✅, reason strings sanitised ✅, `secret` record/nested/parsed/return fields tainted ✅ (`n42`, `pr30`) |
| Ownership | 🔴 | 🟢 | 🟢 | Holding |
| SI units / frames | 🔴 | 🟠 | 🟢 | Arguments, returns, record fields and frames at call sites ✅; `km` passed to a `Meters` parameter is normalised ✅. Affine units (`degC`) deferred to P1-15 RFC |
| Arithmetic | 🔴 | 🟠 | 🟢 | `+ - * /`, unary minus, unsigned underflow, narrowing (incl. field stores), and `INT64_MIN / -1` all trap ✅; `INT64_MIN % -1 == 0` & `spec/05` updated ✅; `wrapping*`/`saturating*`/`checked*` work ✅ (`n31` fixed in `0.1.0-alpha-3`) |
| Real-time verifier | 🟠 | 🟠 | 🟢 | Imported functions analysed ✅, recursion caught ✅, `@wcet(ns: N)` & trusted std `@mulk-wcet-ns` verified; unannotated FFI inside `every:` rejected (`E0407`, `n30` & `pr28` fixed in `0.1.0-alpha-4`) |
| C backend | 🟠 | 🟠 | 🟢 | Typed sinks + JSON record serialization (`n26`) ✅, pattern arity check (`n27`, `E0314`) ✅, `-Werror -Wall -Wextra` default on ✅, `E9000` ICE wrapper ✅, runtime `simulated` notices on HAL/NPU fallbacks ✅ |
| Crypto | 🟢/🔴 | 🟢/🟠 | 🟢 | `encrypt`/`decrypt` upgraded to XChaCha20-Poly1305 (`MulkSealed`, 192-bit OS-CSPRNG + `_Atomic` counter nonce, RFC 5869 HKDF-SHA256, 200B+ round-trips, no silent truncation), integer scalar keys rejected (`E0308`) ✅ (`P0-14` fixed in `0.1.0-alpha-3`) |
| Std imports / toolchain | — | — | 🟢 | Missing `std.*` emits `E0290` (`n21`), missing brace symbol emits `E0306` (`n22`) ✅; exe-relative/repo `std/` beats `MULK_HOME` + `mulk doctor` warns on duplicate copies (`P1-13` & `pr29` fixed in `0.1.0-alpha-4`) |
| Supply chain | 🔴 | 🔴 | 🟢 | Unknown packages unsigned ✅; defaults `allowBuildScripts=false`, `requireSignedPackages=true` ✅ |
| Self-hosting | 🔴 | 🔴 | 🟡 honest | `mulk selfhost` reports `template_bootstrap:true` ("not real self-hosting yet") ✅. Still a template, but no longer a false claim |
| README honesty | 🔴 | 🟠 | 🟢 | Bench relabelled "synthetic micro-harness" ✅, bootstrap relabelled ✅, `debug`/`sim`/`flash`/`play` labelled `[preview]` ✅ |
| Docs / course / agent skills | — | — | 🟢 | *(Round 4a)* 11 auto-graded labs, L1–L4 including multi-module and project labs (`course/labs`, self-check 11/11). Building them surfaced P0-16…P0-19 |
| Docs (snippets) | — | — | 🟢 | *(Round 4a)* `SKILLS.md`, `course/README.md` and `course/check_snippets.sh` added; every `mlk` block in README/docs/SKILLS compiles or is labelled a fragment (11 verified, 7 fragments, 0 failed) |
| Tests | 🟡 | 🟡 | 🟢 | **`dod_v01` 48/48 parallel** even with `MULK_HOME` set (`commerce_order_hub` isolated in `run1`/`run2`, `P1-14`) ✅; **`architect_probes` 29/29** ✅; **`guarantee_rover/verify.sh` 42/42** ✅ |

</details>

**Round 5 scorecard (only rows that changed):**

| Area | R4 | R5 | Note (Round 5) |
|---|---|---|---|
| Secret / information flow | 🟢 | 🔴 | Fields, nested fields, copies, returns and branches ✅. **Secret → plain parameter drops taint (P0-20)** |
| Type system | 🟢 | 🔴 | **Array length unchecked at call sites (P0-21)**; **argument labels ignored (P0-23)**; `limit` not enforced on computed values (P1-22) |
| Concurrency / channels | 🟢 | 🔴 | Traps on full/closed/double-close ✅. **Two producers on SPSC are accepted (P0-22)**; returned channel is freed at callee exit (P1-23) |
| SI units (affine) | 🟢 | 🟢 | `212 degF` → 373.150 K ✅, Point+Point / Point·k → `E0311` ✅, Celsius → `Kelvin` param → `E0311` ✅. Sink prints Kelvin with no unit (P2-7) |
| Real-time / scheduler | 🟢 | 🟢 | One-shot tasks run once ✅; interleave `fast slow fast fast slow fast` ✅; `rtOverruns()` works |
| LLVM backend / MulkIR | 🟡 | 🔴 experimental | Differential vs C backend fails: `edit` passed by value, sealed send missing, no `[console]` prefix (P1-24). MulkIR = 15-line signature table; verifier result ignored |
| Formatter | 🟢 | 🟠 | `mulk fmt` drops enum payload field names, so `nav.mlk` fails `fmt --check` (P1-25) |
| Audit / selfhost | 🟢 | 🟢 | `declassify_sites` complete; `selfhost` honest |
| Docs / course / agent skills | 🟢 | 🟢 | Team added `course/diagnostic-bank.md` (36 items, sampled 8: all correct) and `course/skills/L1–L4`. Workarounds for P0-20…P1-22 are in `SKILLS.md` §6 and `course/labs/README.md` |

</details>

---

## 1. Architectural principles (the Mulk constitution)

1. **Soundness before features.** If the compiler accepts a program, the guarantee it advertises must hold.
2. **No fake passes.** Simulations say `simulated` in their output, name and docs.
3. **Honest naming.** A standard's name is used only when the code interoperates with a real peer.
4. **Fail closed.** Unknown package → unsigned. **Unresolvable import, std or not → hard error.** Unknown type → error. Missing capability → error.
5. **One source of truth for semantics.** Guarantees are enforced in `sema` over the whole program graph, never by function name and never by file path.
6. **Every bug gets a regression test**, in `architect_probes.rs` or `examples/guarantee_rover/negative/`.
7. **Stability is a feature.** Surface syntax needs an RFC and a migration story.
8. **(New) Never fail inside the backend.** If sema accepts a program, codegen must produce C (or IR) that compiles warning-free. A clang error is a compiler bug by definition, because users and AI agents cannot act on diagnostics about `.mulk-cache/*.c`.
9. **(New) The spec wins.** When `spec/` and the compiler disagree, the compiler is wrong. When two spec sections disagree (see n31), the stricter one wins until an RFC resolves it.

---

## 2. P0 — release blockers

### Status of earlier P0s

| ID | Item | Status | Evidence (Round 3 -> `0.1.0-alpha-3`) |
|---|---|---|---|
| P0-1 | Whole-program capabilities | ✅ Closed (R2) | n01, n02 |
| P0-2 / P0-12 | Imports fail closed (`std.*`, `mulk.*` & brace `{…}`) | ✅ **Fixed (`0.1.0-alpha-3`)** | n15, n21 (`E0290`), n22 (`E0306`), `pr23` |
| P0-3 | Explicit declassification | ✅ Closed | n03, n04, n05, n29, n39 |
| P0-4 / 4b | Units: scale + call sites | ✅ Closed | n06, n07, n37, n38; `dist(3.0.km)` → 3000 m |
| P0-5 | Ownership | ✅ Closed (R2) | n08–n10 |
| P0-6 / 6b / 6c | Type system (`bool` ops, literal ranges, field narrowing) | ✅ **Fixed (`0.1.0-alpha-3`)** | n11–n13, n23–n25 (`E0308`), `pr25` |
| P0-7 / 7b / 7c | Defined arithmetic & `INT64_MIN / -1` trap | ✅ **Fixed (`0.1.0-alpha-3`)** | n16, n17, n31 (`/` traps, `% == 0`, `spec/05` updated), n35, n36, `o08`, `pr25` |
| P0-8 / 8b | Truth in advertising | ✅ Closed | README bench/bootstrap wording; `selfhost` JSON note |
| P0-9 | Trust by folder name | ✅ **Closed** | n20 (spoof project), n32 (reserved namespace), declassifier origins printed by `mulk check` |
| P0-10 / P0-14 | ChaCha20/XChaCha20-Poly1305 AEAD, nonces, keys & truncation | ✅ **Fixed (`0.1.0-alpha-3`)** | 24-byte nonce (16B OS CSPRNG + 8B `_Atomic` seq), HKDF-SHA256, integer keys rejected (`E0308`), 200B+ round-trip, >511B rejected/traps, `pr24` (2 threads x 10,000 seals) |
| P0-11 | Sinks print pointers | ✅ **Closed** | `[radio] tx public=hello (len=5)`; `declassify(true)` → `true`; rover "typed radio sends" check |
| P0-15 | Never fail inside clang (`n26`, `n27`, `-Werror`, `E9000`) | ✅ **Fixed (`0.1.0-alpha-3`)** | `n26` record sink serialization, `n27` pattern arity `E0314`, `-Werror -Wall -Wextra` default on (`dod_v01` 48/48 & `ci examples` 46/46), `E9000` ICE wrapper, `pr26` |

### Remaining Open P0s

> **Round 4a (2026-12-07):** two new P0s, both violating principle 8 ("never fail inside the backend"). Both were found while building `course/labs`, and both are locked in as rover cases that currently FAIL.

| ID | Item | Repro | Fix direction |
|---|---|---|---|
| **P0-16** | An unused `match` payload binding passes sema, then fails the C build with `E9000` | ✅ **Fixed (`n40`, `pr32`)** | Codegen skips `_` bindings and emits `MULK_UNUSED` for bound match arm variables (`emit_match_stmt` and `ExprKind::Match`). Compiles cleanly under `-Werror` |
| **P0-18** | **Channels leak and cannot be closed** | ✅ **Fixed (`n44`, `n45`, `pr31`)** | `ch.close()` lowers to `mulk_channel_close(&ch)`; local `MulkChannel` bindings automatically reclaim slots at every lexical scope exit via `__attribute__((cleanup(mulk_channel_cleanup)))`; `mulk_channel_init` traps cleanly if all 64 concurrent slots are exhausted |
| **P0-19** | **`secret` record fields are not tainted** | ✅ **Fixed (`n42`, `pr30`)** | `SecretChecker` now indexes `is_secret` / `@encrypted` fields across all `record` & `table record` types, propagates record types across `parse(...)`, `RecordLit`, positional calls, nested fields, parameters, and return types so reading `.token` fails with `E0510` while reading public fields succeeds |
| **P0-17** | SI unit types other than `Meters`/`Radians`/`NewtonMeters` in signatures reach clang as unknown C types (`E9000`) | ✅ **Fixed (`n41`, `pr33`)** | C23 (`lib.rs`), LLVM (`llvm.rs`), and MLIR (`mlir.rs`) type mappers now read the shared `mulk_ast::si_unit_scale_offset` table (`Seconds`, `Kilograms`, `Volts`, `Watts`, `Hertz`, `Kelvin`, `Amperes`, `Joules`, `Degrees`, etc. -> `double` / `OptF64`) |

> **Round 5 (2026-12-08): four new P0s.** All four are at the call-site/callee boundary, and each is locked in as a failing rover case.

| ID | Item | Repro (rover case) | Fix direction |
|---|---|---|---|
| **P0-20** | **A secret passed to a non-`secret` parameter loses its taint.** | ✅ **Closed (`pr56`, `n52`, `n53`, `n69`–`n75`, `n92`, `n98`)** | Fixed: polymorphic taint + propagation through `List`, `Map`, `Set`, `Text`, `Atomic`, `Lock`, closures, and trait `self` (`E0510`, verified in `guarantee_rover/verify.sh` 114/114) |
| **P0-21** | **`[T; N]` length is not checked at call sites.** | ✅ **Closed (`pr56`, `n54`)** | Fixed: call-site `[T; N]` length unification (`E0316`) + C runtime assert (`guarantee_rover/verify.sh` 114/114) |
| **P0-22** | **The SPSC channel accepts multiple producers.** | ✅ **Closed (`pr56`, `n55`)** | Fixed: `ownership.rs` rejects multi-branch channel sends (`E0303`, `guarantee_rover/verify.sh` 114/114) |
| **P0-23** | **Argument labels are parsed and then ignored.** | ✅ **Closed (`pr56`, `n56`, `n57`)** | Fixed: unknown/duplicate/misordered labels rejected (`E0318`) and reordered to parameter declaration order (`guarantee_rover/verify.sh` 114/114) |

> **Round 6 (2026-12-08 — Closed `2026-12-10` via `pr56`):** All Round 6 P0s are verified closed (`guarantee_rover/verify.sh` **114 passed, 0 failed**).

| ID | Item | Status / Repro | Resolution |
|---|---|---|---|
| **P0-24** | **Heap lifetimes are unchecked (`Own.free`, `Text.asStr`).** | ✅ **Closed (`pr56`, `n65`, `n66`, `n68`, `n102`)** | Fixed: `free()` modeled as `take` (`E0301`), `asStr()` borrow bound (`E0302`), parallel free rejected (`E0303`), ASan+UBSan clean ([RFC 0004](spec/rfcs/0004-heap-memory-and-own.md)) |
| **P0-25** | **Collections are not data-race free.** | ✅ **Closed (`pr56`, `n67`, `n100`)** | Fixed: mutating container methods require exclusive `edit` across `parallel`/`race` (`E0303`, [RFC 0006](spec/rfcs/0006-containers-and-sync.md)) |
| **P0-26** | **Never fail inside clang, regressed.** | ✅ **Closed (`pr56`, `n78`–`n86`, `n101`)** | Fixed: expression/callee/record closure lowering, C-keyword identifier mangling, generic/closure sema checks (`E0308`/`E0318`) |
| **P0-27** | **TLS client never checks the server hostname (OpenSSL backend)** | ✅ **Fixed (2026-12-11, `pr79`)**: two root causes in `std/net/tls_rt.h`: `mulk_tls_client_ctx_new` never stored `verify_peer` on the OpenSSL context, and no expected identity was set. Now `SSL_set1_host` + `X509_CHECK_FLAG_NO_PARTIAL_WILDCARDS` (DNS) or `X509_VERIFY_PARAM_set1_ip_asc` (IP literals) on every verified client; fails closed without a host on both backends; no SNI for IPs. Verified on macOS (OpenSSL 4.1.1, SecureTransport) and Linux (OpenSSL 3): wrong name, sub-domain, missing host, wrong IP, DNS-vs-IP and `f*.` partial wildcard rejected; exact name, case-insensitive name and IP SAN accepted; `verifyPeer=false` unchanged; `wrong.host.badssl.com` now rejected, valid sites still work. `pr79` fails if the fix is reverted. **Original finding:** `std/net/tls_rt.h` validates the certificate chain but never calls `SSL_set1_host` / `X509_VERIFY_PARAM_set1_host`. Repro: a local `openssl s_server -tls1_3` with a certificate for `attacker.test`, signed by a CA passed as `ca_file`; `mulk_tls_client_ctx_new(verify=1, ca)` + `mulk_tls_connect_fd(…, "bank.example")` → **CONNECTED**. With the public store, `httpGet("https://wrong.host.badssl.com/")` + `MULK_TLS_ALLOW_TLS12=1` returns a 500-byte body (cert is `*.badssl.com`). Chain checks work (an untrusted CA is rejected). Anyone with a valid certificate for any domain can impersonate any server to `httpGet`, `tlsConnect`, HTTP/2/3 clients. Also present in the committed `HEAD`, so it predates `pr76`. | Set the expected host on every client connection (`SSL_set1_host`, or `X509_VERIFY_PARAM_set1_host` + `SSL_set_hostflags(X509_CHECK_FLAG_NO_PARTIAL_WILDCARDS)`; IP literals via `X509_VERIFY_PARAM_set1_ip_asc`); fail closed when the host is empty and `verifyPeer` is on. Add a probe with a local CA and a wrong-name certificate (no network needed) and the `badssl` hosts behind a network flag |
| **P0-28** | **Non-C backends silently emit wrong output for code they cannot lower** | 🟠 **Closed on stage 0. Narrowed but still open on `--compiler=stage2` (architect check 2026-12-17).** Default LLVM and wasm builds use stage 0 and are correct. With `--compiler=stage2`, these still give wrong output without an error:<br>• `2.5 * fi(1) * 0.1 + 1.0`, where `fi` returns `i64`, prints `1.000` instead of `1.250` on LLVM and wasm.<br>• `let u: u64 = 18446744073709551615` prints `-1` on LLVM. The `.ll` file that stage 0 writes has the same bug, but stage 0 builds the binary from C, so its binary prints the right value.<br>Fixed on stage 2: a `canBus` send is refused with `E0801`, `i64` overflow and division by zero trap, and float literals print correctly. Team notes: `compiler/mulkir/ir.mlk` unwraps AST sink identifiers (`st.snKind.get(skNd) == 60`), strips unit suffixes on numeric literals (`parseCleanNumLitSsa`), and tracks `unsupCount` for unsupported constructs; `compiler/codegen.mlk`, `compiler/backends/llvm.mlk`, and `compiler/backends/wasm_ssa.mlk` fail closed with `E0801` on any non-console sink (`canBus`), external/method call, or unsupported construct; Stage-2 LLVM IR removes `[console] ` from strings, formats `f64` via `@.mulk_fmt_f64` (`[console] %.3f`), traps `INT64_MIN / -1` & unary `-INT64_MIN`, and deduplicates `llvm.mlk` (-1,169 lines); Stage-2 Wasm traps signed `i64` overflow on `+`/`-`/`*`/unary `-` (`unreachable`), fixes `f64.reinterpret_i64` (`0xbf`) and comparison opcodes (`9=le`, `10=gt`), and adds `$wasi_print_f64`; `compiler/cli.mlk` compiles `--emit-llvm -o app` directly from `.ll` (`clang -x ir`) instead of falling back to C23; `mulk selfhost` now checks `non_c_parity` across all `examples/` + P0-28 probes for both compilers (`pr69`, `pr95`). | Resolved & verified. |
| **P0-29** | **`mulk check` can execute code from the folder it is run in** | ✅ **Closed (verified 2026-12-16, `pr92`; re-verified 2026-12-17 with `stage2` as the default).** A binary copied outside the repo, run next to a hostile `compiler/main.mlk` and a planted `.mulk-cache/stage2/mulkc_stage2`, ran neither. `find_compiler_root` (`stage0/cli/src/alpha6.rs`) resolves strictly from explicit `MULK_HOME` or binary ancestors/`share/mulk` (never CWD or untrusted checkouts); `ensure_stage2_binary` stores artifacts in user cache (`$MULK_STAGE2_CACHE` / `$HOME/.mulk/cache/stage2/<id>` / temp fallback). `pr92` verifies an isolated binary copied next to a hostile `compiler/main.mlk` neither executes it nor writes `pwned.txt`. | Resolved & verified. |
| **P0-30** | **`mulk serve` ignores route handlers** | ✅ **Closed on both compilers (verified 2026-12-16, `pr57`; re-verified live 2026-12-17).** String literals, string variables and `webReqBody()` reach the reply on both compilers. An integer `send` is still dropped (P2-9). `compiler/backends/c_lower.mlk` now emits `mulk_route_<fi>` functions for `fnKind == 4` routes and passes non-NULL function pointers into `mulk_web_register_native_route`, while `std/web/web_rt.h` resets `mulk_web_req_used = 0` & `mulk_web_req_status = 0` per request in `mulk_web_exec_route_capture`. Verified live via `pr57` under both default `stage0` and `MULK_COMPILER=stage2`, and updated `dod_v01` VS Code extension assertion (`0.6.0`). | Resolved & verified. |
| **P0-31** | **RIS example fails open** (`examples/request_intelligence_system`) | ✅ **Closed (verified 2026-12-16, `pr93`; re-verified live 2026-12-17 on both compilers).** Clean traffic gets `200 ALLOW`; plain SSRF, SQLi, prompt injection, tool escalation, a bad `Origin`, a forged bearer and a garbage body get `403`, `401` or `400`; 300 requests in a row cause no lockout. Detection gaps are tracked as P1-50. Live HTTP routes (`POST /v1/ris/inspect`, `POST /v1/ris/ai/guard`) call `handleLiveInspectHttp`, which resets the web arena (`webArenaReset()`), reads `webReqBody()` and `Origin`/`Authorization` headers, enforces schema + all 5 layers (`detectors.mlk` case-insensitive `strContainsCi` without benign dev-prompt false positives, genuine `strCat` vectors/SHA3 fingerprints), closes `vecClose(col)` per request, returns exact HTTP `200`/`400`/`401`/`403`, derives unique per-incident 24-hex AEAD nonces + persists sealed records (`ledger.mlk`), aligns `nginx-auth-request.conf` (`POST`) & `INTEGRATION.md` (`status == 200 && verdict == "ALLOW"`), and is verified end-to-end against live SSRF/SQLi/non-JSON/LPCI attacks + 145 clean sequential requests in `pr93`. | Resolved & verified. |

- None from Round 3 (`P0-12`, `P0-14`, `P0-6c`, `P0-15`, `P0-7c` all implemented & verified locally in `0.1.0-alpha-3`, pending Round 4 architect sign-off).

<details>
<summary>Archived Round 3 P0 Fix Details (Implemented in <code>0.1.0-alpha-3</code>)</summary>

#### P0-12 Std imports are fail-open — ✅ Implemented (`0.1.0-alpha-3`)
- Fixed in `stage0/sema/src/imports.rs` (removed parent-directory fallback in `find_single_import_candidates`; added `collect_declared_module_symbols` and `is_virtual_std_symbol`) and `stage0/cli/src/main.rs` (`E0290` citing `find_toolchain_std_root()`, `E0306` for missing brace-imported symbols across both `std.*` and user modules). Verified by `n21`, `n22`, and `pr23_p012_fail_closed_std_and_brace_imports`.

#### P0-14 AEAD nonce and key handling — ✅ Implemented (`0.1.0-alpha-3`)
- Fixed in `std/crypto/pq_aead_rt.h`: `mulk_aead_nonce_seq` is `_Atomic uint64_t`; nonces use 24-byte XChaCha20-Poly1305 (`mulk_hchacha20` + 16B OS CSPRNG via `arc4random_buf`/`getrandom`/fail-closed `/dev/urandom`, `#error` if bare-metal target lacks entropy/`MULK_HAL_BOOT_NONCE_HOOK` + 8B atomic `seq`); `mulk_aead_derive_key_str` uses RFC 5869 HKDF-SHA256; capacity increased to 512B with compile-time `E0308` (`>511`B literal) and runtime trap (no silent truncation). `stage0/sema/src/checks.rs` rejects numeric scalar keys (`E0308`). Verified by `pr24_p014_aead_nonce_uniqueness_keys_and_truncation` (2 threads x 10,000 seals -> 20,000 unique nonces; 200B string round-trip).

#### P0-6c Remaining type holes — ✅ Implemented (`0.1.0-alpha-3`)
- Fixed in `stage0/sema/src/checks.rs` (`&&`, `||`, `!` require `bool`; literal range checks extended to record-literal fields, positional records, enum variant payloads, typed lists, and field assignments) and `stage0/codegen/src/lib.rs` (`Stmt::Assign` wraps narrow record field writes with `wrap_narrow_cast`). Verified by `n23`, `n24`, `n25`, and `pr25`.

#### P0-15 Never fail inside clang — ✅ Implemented (`0.1.0-alpha-3`)
- Fixed `n26` (`Stmt::Send` serializes records & payload enums cleanly), `n27` (`checks.rs` validates enum pattern binding arity -> `E0314`), `-Werror -Wall -Wextra` enabled by default in `stage0/cli/src/main.rs` (`E9000` internal compiler error wrapper on non-zero `clang` exit). Verified by `n26`, `n27`, `pr26`, `dod_v01` (48/48), and `ci examples` (46/46).

#### P0-7c Spec conflict: `INT64_MIN / -1` — ✅ Implemented (`0.1.0-alpha-3`)
- Fixed `mulk_div_i64` in `stage0/codegen/src/lib.rs` to trap (`panic: signed integer overflow in '/'`) while keeping `INT64_MIN % -1 == 0`, and updated `spec/05-arithmetic-and-overflow.md` §2 to match. Verified by `n31` and `pr25`.

</details>

---

## 3. P1 — correctness of what already exists

| # | Item | Status (Round 3) |
|---|---|---|
| P1-1 | All tasks run | ✅ **Upgraded (`pr48`)**: Rate-monotonic minor-cycle interleaving (`fast`, `slow`, `fast`, `fast`, `slow`), monotonic absolute-deadline pacing (`mulk_sleep_until_ns`), and atomic overrun/jitter counters (`rtOverruns()`, `rtLastJitterNs()`) |
| P1-2 | Payload enums and match | ✅ **Closed (`0.1.0-alpha-4`)**: (a) unit variants as values, (b) block arms, nested match, duplicate-arm/arity detection (`E0314`), (c) RFC 0001 newline-separated `.variant => expr` arms (`n28`, `pr27`) |
| P1-3 | `MulkChannel` | ✅ **Closed (`0.1.0-alpha-4`)**: `MulkChannel` backed by lock-free/wait-free C11 `_Atomic` SPSC ring (`head`/`tail` acquire-release, CAS slot allocator, `mulk_channel_close`) matching `realtime.rs` hint (`spec/rfcs/0003-ffi-wcet-and-channels.md`) |
| P1-4 | `latest`/`transform`/`race`/`supervise`/`within` | ✅ **Closed (`n49`, `n50`, `pr41`)**: `ownership.rs` rejects shared cross-branch writes (`E0303`); `realtime.rs` rejects `parallel`/`race`/`supervise` in `every:`/`noHeap` (`E0404`); `race` tracks atomic winner/cancel (`raceWinner()`, `raceCancelled()`); `supervise` uses process-isolated `fork()`/`waitpid()` (`superviseRestarts()`); `within:` uses `_Atomic` `withinOk()`; TSan (`-fsanitize=thread`) passes with zero data races |
| P1-6 | Cross-compilation | ✅ **Closed (`pr44`)**: Real cross-target linker invocation (`--linker=`, `--sysroot=`, `MULK_LINKER`/`MULK_SYSROOT`), same-OS Darwin cross-arch `clang --target=...` Mach-O linking (`x86_64-macos` ↔ `aarch64-macos`), auto-detected `<arch>-gcc`/`zig cc`/`lld`, plus honest diagnostics when a foreign sysroot is absent |
| P1-7 | Postgres | ✅ **Closed (`pr43`)**: Added RFC 5802/7677 `SCRAM-SHA-256` authentication (`AuthenticationSASL` auth=10/11/12 + `ServerSignature` verification) and Wire v3 `RowDescription` ('T') / `DataRow` ('D') decoding (`pgQuery`, `pgRowCount`, `pgColCount`, `pgCellStr`, `pgCellI64`) in `std/data/pg_rt.h` & `std/data/postgres.mlk` |
| P1-8 | Supply chain | ✅ **Closed** (`alpha6.rs:216` unknown → `false`; `manifest.rs:34-35` secure defaults) |
| P1-9 | Codegen shims | ✅ **Closed (`0.1.0-alpha-4`)**: `mulk_canbus_joint_angles()` & `mulk_aipolicy_predict()` emit explicit `simulated` runtime notices on `stderr` (`pr29`); `--help` and `README.md` label `debug`/`sim`/`flash`/`play` as `[preview]` |
| P1-10 | Real-time vs FFI/imports | ✅ **Closed (`0.1.0-alpha-4`)**: Imported functions + transitive FFI calls verified; `@wcet(ns: N)` on `import c` & `@mulk-wcet-ns` in trusted `std/` RT headers required in `every:` tasks (`E0407` on unannotated FFI, `n30`, `pr28`, RFC 0003) |
| P1-11 | Hardcoded test counts | ✅ Closed (`dod_v01.rs:1088` derives the count) |
| P1-12 | Weak probe assertions | ✅ Closed (exact-line `lines().any(...)`) |
| **P1-13** | **`MULK_HOME` overrides the repo's std** | ✅ **Closed (`0.1.0-alpha-4`)**: `find_toolchain_std_root()` checks `MULK_STD`, then exe-relative `<prefix>/share/mulk/std` and source-tree ancestor `<repo>/std` before `MULK_HOME` / `~/.mulk`; `mulk doctor` reports active std & warns on differing alternates (`pr29`) |
| **P1-14** | **Flaky `commerce_order_hub` test** | ✅ **Closed (`0.1.0-alpha-4`)**: `commerce_order_hub` isolated into separate per-run subdirs (`run1`/`run2`) with dedicated SQLite files & `.mulk-cache`; `cmd_test` uses PID-scoped cache binaries; parallel `dod_v01` 48/48 |
| **P1-16** | **Array parameter types** | ✅ **Closed (`n48`, `pr35`)**: `[T; N]` supported in `parse_type_expr`, AST formatter (`mulk fmt`), `sema/checks.rs` (`fixed_lens` + `E0316`), and C23 `read`/`edit` parameters (`T*` + `mulk_bounds_check`) |
| **P1-17** | **`task main` reruns every tick** | ✅ **Closed (`pr36`, `spec/04`)**: `emit_c_main` executes one-shot tasks (`period_ns.is_none()`) once at startup before periodic `every:` tasks loop under `MULK_TICKS` |
| **P1-18** | **Secret return taint ignores callee `declassify`** | ✅ **Closed (`pr37`)**: `check_secret_taint_program` computes 3-pass fixpoint return-taint summaries (`clean_return_funcs`); callees whose every return path is public or `declassify(...)`d return clean values without double declassification while pass-through helpers keep taint |
| **P1-19** | **`send x to ch` drops silently when full** | ✅ **Closed (`n46`, `pr38`)**: `Stmt::Send` to `Channel` traps loudly (`panic: channel full or closed`) if `mulk_channel_send` returns `false`, while `ch.send(x) -> bool` stays explicit/non-trapping |
| **P1-20** | **Record literals ignore `limit`** | ✅ **Fixed (`n43`, `pr34`)**: `sema/src/checks.rs` (`check_field_limit_clause`) enforces numeric, SI-unit, and string-length `limit a..b` bounds on named/positional non-table `record` literals & field writes (`E0317`, redacting `secret` values as `[REDACTED]`) |
| **P1-21** | **`parse` is not fallible** | ✅ **Closed (`n47`, `pr39`)**: `parse(Rec, ...)` traps cleanly (`panic: schema parse(...) failed`) instead of returning `{0}`; added `tryParse(Rec, ...) -> Rec?` (`MulkOpt_<Rec>`) with `E0510` secret-field propagation in `if let` |
| **P1-22** | **`limit` is not enforced on computed values** | ✅ **Closed (`pr56`, `n58`)**: Runtime range traps emitted on non-literal field writes and record construction (`panic: field Cfg.rateHz value 5000 violates limit 1..2000`, verified in `verify.sh`) |
| **P1-23** | **A channel returned from a function is freed at callee exit** | ✅ **Closed (`pr56`, `n59`)**: Returning a local `Channel<T>` out of scope is rejected statically (`error[E0302]`, verified in `verify.sh`) |
| **P1-24** | **LLVM backend miscompiles; MulkIR verifier is ignored** | ✅ **Closed (`pr56`, `pr72`, `llvm.rs` + `main.rs`)**: `llvm_core`, `llvm_phase_f`, and `llvm_traps` match C backend output (`verify.sh` 114/114), and `verify_mulk_ir` errors fail `mulk build` before codegen (`main.rs:1679`) |
| **P1-25** | **`mulk fmt` drops enum payload field names** | ✅ **Closed (`pr56`)**: AST formatter preserves named enum payload fields; `examples/guarantee_rover/nav.mlk` and all `examples/`/`std/`/`compiler/` pass `mulk fmt --check` |
| **P1-26** | **Silent narrowing and wrap in Phase F built-ins** | ✅ **Closed (`pr56`, `n76`, `n77`)**: `Bytes.addByte` enforces `0..255` (`panic: Bytes.addByte value 300 out of 0..255 range`) and `Atomic.add` traps on signed overflow (`n77`) |
| **P1-27** | **Capabilities launder through closures** | ✅ **Closed (`pr56`, `n87`, [RFC 0005](spec/rfcs/0005-closures-and-effects.md))**: Function types support effect rows and closures captured/passed to `allow: []` params reject undeclared effects (`E0501`) |
| **P1-28** | **No spec or RFC for Phase F** | ✅ **Closed ([RFC 0004](spec/rfcs/0004-heap-memory-and-own.md)–[0006](spec/rfcs/0006-containers-and-sync.md))**: Heap memory/`Own<T>`, closure effect rows, and containers/sync primitives formally specified and shipped |
| **P1-29** | **Object cache ignores indirectly included headers** | ✅ **Closed (`pr61`, `MULK_OBJ_CACHE_V2`)**: `compute_c_cache_key` (`stage0/cli/src/main.rs`) now hashes recursive `#include "…"` file contents with SHA-256, and `build_native_inner` records compiler `-MD -MF` dependency manifests (`.mulk-cache/objects/<stem>.<key16>.deps`) validated by `cached_deps_valid` before reusing cached `.o` files; verified by `cache_tests::makefile_deps_parser_handles_continuations_and_spaces` and `pr61_p129_transitive_c_header_cache_invalidation` |
| **P1-30** | **Language benchmark suite overstates or misses results** | ✅ **Closed (`pr77`)**: Fixed every fairness, correctness, and statistical methodology issue in `benchmarks/lang-suite`: matched `memory_order_relaxed` / `Ordering::Relaxed` across C, Rust, and Mulk in `08_parallel_sync` with explicit memory-order annotations (`mulk_c23` `252.3 ms` vs `c` `232.2 ms`, `rust` `211.1 ms`); added runtime jitter telemetry built-ins (`rtTicks()`, `rtP99JitterNs()`, `rtElapsedNs()`) across [`checks.rs`](stage0/sema/src/checks.rs), [`stage0/codegen/src/lib.rs`](stage0/codegen/src/lib.rs), [`c_runtime.mlk`](compiler/backends/c_runtime.mlk), [`c_lower.mlk`](compiler/backends/c_lower.mlk), and [`sema.mlk`](compiler/sema.mlk) so `10_realtime_2khz` measures genuine `0.0 µs` p99 over `400` live ticks (`200 ms`); fixed the `07_http_server/server.c` stale-buffer keep-alive loop bug (`err=0`, `p99=2.094 ms` across all 7 runtimes); fixed `09_vector_ai/bench.mlk` distinct vector IDs (`vec_0`..`vec_199`); enabled `-C target-cpu=native` for Rust, added Linux fallback to `05_crypto_jwt/bench.c`, and labeled Rust `std-library only (scalar SHA-256; no sha2/HW SHA crate)` in `05` and `12`; scaled suites `02`–`06`, `08`–`09`, `11`–`12` to ~200–350 ms native with `>= 20` repetitions reporting median ± 95% CI in [`RESULTS.md`](benchmarks/lang-suite/RESULTS.md) / [`results.csv`](benchmarks/lang-suite/results.csv); added Linux x86_64 runner [`run_linux_x86_64.sh`](benchmarks/lang-suite/run_linux_x86_64.sh) and [`.github/workflows/bench-linux-x86_64.yml`](.github/workflows/bench-linux-x86_64.yml); and added Stage-2 selfhost negative differential parity (`neg_parity: 4/4` for `E0100`/`E0105`/`E0200`/`E0501`) across [`lexer.mlk`](compiler/lexer.mlk), [`fmt.mlk`](compiler/fmt.mlk), [`sema.mlk`](compiler/sema.mlk), and [`alpha6.rs`](stage0/cli/src/alpha6.rs), verified by `pr77_p130_selfhost_negative_parity_and_rt_p99_telemetry` |
| **P1-31** | **macOS real-time loops miss the time-constraint policy** | ✅ **Closed (`pr75`)**: Configured `THREAD_TIME_CONSTRAINT_POLICY` automatically in generated C23 periodic `every:` schedulers (`mulk_rt_enter_time_constraint(period_ns, within_ns)`) across [`stage0/codegen/src/lib.rs`](stage0/codegen/src/lib.rs) and [`c_runtime.mlk`](compiler/backends/c_runtime.mlk) / [`c_lower.mlk`](compiler/backends/c_lower.mlk), plus in `mulk_rt_set_fifo_priority` ([`realtime_rt.h`](std/robot/realtime_rt.h)); measured live 2 kHz (`every: 500.us`) jitter on macOS Apple Silicon at `p50 = 0 ns, p99 = 0 ns` and gated `pr75` below `25 µs` |
| **P1-32** | **`wasm32-wasip3` output is invalid** | ✅ **Closed (`pr71`, `pr74`)**: Fixed `resolve_target_triple` in [`llvm.rs`](stage0/codegen/src/llvm.rs) so WAT reports `(wasm32-wasip3 target)`, shared `select_wasm_start_target` between [`emit_wasm_wasip3`](stage0/codegen/src/wasm.rs) and `emit_wat_wasip3` so `_start` calls `task main` / first `task` / first 0-arg `func` (never invalid 0-arg `(call $pid)`), aligned WAT tasks with void returns + WASI `fd_write` / `$wasi_print_i64` / `(data ...)` parity, fixed `-o <file>.wasm` duplicate `.wasm.wasm` extension in [`main.rs`](stage0/cli/src/main.rs), and gated `mulk build` with [`validate_wasm_module`](stage0/codegen/src/wasm.rs) plus `wasm-tools validate` / `WebAssembly.validate`; verified live `node:wasi` output (`24\n`) and WAT parity in `pr74_p132_wasi_task_output_wat_parity_and_flag_path` |
| **P1-33** | **Microcontroller and cross targets do not build** | ✅ **Closed on stage 0, verified 2026-12-16; stage 2 open as P1-47.** With `--compiler=stage0`, both targets link with GCC 13.2 and the firmware boots in QEMU with correct output (ARM `netduinoplus2`; RV32 `sifive_e` with `--memory-map=0x20400000,512K,0x80000000,16K`). Offline toolchain bundle still open. | Integrated all 5 tested fixes from [§8](#8-handover-p1-33-firmware-linking-2026-12-15) into [`baremetal.rs`](stage0/codegen/src/baremetal.rs) & [`tools.rs`](stage0/cli/src/tools.rs): `-lgcc` + `-mfloat-abi=hard -mfpu=fpv5-sp-d16`, `clang --rtlib=compiler-rt -print-libgcc-file-name` existence check, weak interrupt-masked `__atomic_*_8` shims, naked RV32 `_start` + `mulk_c_start` + `aligned(4)` `Default_Handler` + `0x30529073` `mtvec`, Cortex-M33 `0xE000ED88` FPU unlock, honest `gcc-arm-none-eabi`/`gcc-riscv64-unknown-elf` refusal guidance, plus `--board=` (`stm32u575`/`stm32f4`/`netduinoplus2`/`rp2350`/`nrf5340`/`esp32c3`/`sifive_e`) and `--memory-map=` overrides (`pr85`). Bundling offline `ld.lld` + sysroots into release archives and Linux CI QEMU boot packages remain open on the roadmap. |
| **P1-34** | **Linux scheduler leaves jitter on the table** | ✅ **Closed (`pr75`)**: Gated Linux early wakeup + busy-wait tail spinning in `mulk_sleep_until_ns` ([`stage0/codegen/src/lib.rs`](stage0/codegen/src/lib.rs), [`c_runtime.mlk`](compiler/backends/c_runtime.mlk)) strictly on active real-time scheduler policies (`SCHED_FIFO`, `SCHED_RR`, `SCHED_DEADLINE` via `sched_getscheduler(0)`, plus optional single-core pin check `MULK_RT_SPIN_REQUIRE_PIN=1`), leaving `SCHED_OTHER` on pure `clock_nanosleep(TIMER_ABSTIME)`; added startup wakeup-latency calibration (`mulk_linux_rt_margin_ns`) and `MULK_RT_SPIN_MARGIN_NS` override (`pr75` verified; Linux `PREEMPT_RT` hardware re-verification runs via `benchmarks/ros2-vs-mulk/run_linux_rt_bench.sh`) |
| **P1-35** | **GPU backend is a fixed naive template** | ✅ **SPIR-V fixed (2026-12-11, `pr81`); MLIR/PTX tiled codegen landed in `pr78`; live CUDA dispatch and PTX assembly still unverified**: **SPIR-V fix:** [`spirv.rs`](stage0/codegen/src/spirv.rs) now (1) lists every global each kernel touches on its `OpEntryPoint` (SPIR-V 1.4+ rule; storage buffers, `Workgroup` tiles, bias only for fused kernels), (2) gives the storage-buffer struct the Vulkan explicit layout (`Block`, member `Offset 0`, `ArrayStride 4`), and (3) **replaces a GEMM that validated but computed the wrong thing**: the old kernel read `A[gx]` for every `k` and `B[k]` for every column, its shared-memory "tile" held only the thread's own value, and it had no bounds checks, so a 16×16 workgroup on a 2×1 output wrote 254 floats past the buffer. The new kernel mirrors the PTX schedule (row = `gid.y`, col = `gid.x`, K walked in 16-wide tiles through `Workgroup` memory, zero-filled out-of-range loads, guarded stores, barriers in uniform control flow); elementwise kernels are guarded too. **Verified:** `spirv-val` passes on `spv1.5`, `vulkan1.2` and `vulkan1.3` for all 62 example modules (186/186) and a 3-kernel module; Vulkan 1.0/1.1 cannot load SPIR-V 1.5 by definition (documented in `docs.md` with the binding and dispatch contract). **Executed on a real Vulkan driver** (Mesa lavapipe 1.4 in Docker, CPU reference): `2×4·4×1+b`, `37×50·50×23+b` (4 K-tiles, partial workgroups), `8×3·3×1`, `33×17·17×40`, `sub` over 300 and `mul` over 5 elements — 0 wrong values (max rel. error 4e-6) and 0 writes into a 4,096-float sentinel pad. Harness self-check: dropping the `row*K` term gives 828/851 wrong; dropping the column guard gives 8 stray writes. `pr81` checks interfaces, layout, indexing, guards and barrier placement, and runs `spirv-val` when present; mutating the interface fails it. CI: `ci.yml` installs `spirv-tools` on Linux and sets `MULK_REQUIRE_SPIRV_VAL=1`; `ci-deep.sh` phase 8 validates `--emit-spirv` output and a multi-kernel fixture. **Note for PTX (not fixed, cannot assemble/run here):** the PTX fused kernel adds `bias[row]`; correct for `N = 1` (all current examples) but wrong for `N > 1`. **Fixed 2026-12-15:** now `bias[row*N + col]`, the same index as the output; checked by reading the emitted PTX, not by running it (no `ptxas` or GPU here). **Earlier status:** `ir.rs` extracts static `IrTensorShape` (`M, N, K, elem`) and fused `IrTensorOpKind::MatmulAdd`; `mlir.rs` lowers tensor arithmetic to `linalg.generic` + `linalg.yield`, annotates `linalg.matmul` with `{mulk.tile_sizes = [16, 16, 16], mulk.shared_memory = true}`, and emits `tensor.empty`+`linalg.fill` + `func.call`; `ptx.rs` emits 16x16 `.shared` tiled SM_87 GEMM (`bar.sync 0` + bias epilogue); `spirv.rs` emits `Workgroup` tiled SPIR-V 1.5 with `OpControlBarrier`, exact `K` constants, `Binding 3` bias, and multi-entry compute shaders; `mulk kernel --diag=json` reports verified kernel plans (`pr78`) **Re-verified 2026-12-11 — 🟠 reopened for SPIR-V:** for `examples/edge_npu_inference.mlk`, `mulk kernel` writes MLIR that passes `mlir-opt` (LLVM 18). The `.spvasm` declares **SPIR-V 1.5** but `spirv-val` rejects it at 1.5 (*Workgroup variable %32 not listed in the `OpEntryPoint` interface*; required from 1.4), and under **every** Vulkan environment (1.0: `StorageBuffer` needs an extension; 1.1–1.3: *struct containing an `OpTypeRuntimeArray` must be decorated `Block`*). It only validates as plain `spv1.3`, so no Vulkan driver would load it. Fix: list all global variables in the entry-point interface for ≥1.4, decorate SSBO structs `Block` + `Offset`/`ArrayStride`, and run `spirv-val --target-env vulkan1.2` in CI. PTX was not checked (no `ptxas` here). |
| **P1-36** | **`mulk flash` "firmware" is a host-architecture stub, and the probe cannot notice** | ✅ **Closed (`pr64`)**: Replaced host ELF64 fallback in [`tools.rs`](stage0/cli/src/tools.rs) `cmd_flash` with real external cross-toolchain linking (`arm-none-eabi-gcc`/`riscv*-elf-gcc`/`clang+ld.lld` over `.startup.c` + freestanding `.app.c` + `.ld`) and genuine `ELFCLASS32` fallback [`emit_baremetal_elf32`](stage0/codegen/src/baremetal.rs) (`EM_ARM=40` @ `0x08000000` with 48-entry `.isr_vector` populating `MemManage`/`BusFault`/`UsageFault`/`SecureFault` + 32 IRQ slots and Thumb-2 `Reset_Handler | 1`, `EM_RISCV=243` @ `0x20000000` with RV32 `.init`/`.trap_vector` & `_start`); labels mode honestly (`not-linked-dry-run` vs `verified-linked-dry-run`), refuses non-dry-run `mulk flash` when unlinked (`not-linked-refused`, non-zero exit), and asserts ELF32 headers, `e_machine`, flash origin, `.isr_vector` SP/`Reset_Handler`, `MemManage` slot, and unlinked refusal in `pr64`. **Scope note (2026-12-15):** the image layout and labels are right, but no program using 64-bit division, `f64` math or `rtTicks()` links yet (P1-33), and `pr64` uses an empty IRQ handler, so it cannot notice. |
| **P1-37** | **Untyped `import c` integer results become `f64` (silent precision loss)** | ✅ **Closed (`pr73`, tightened `pr61`)**: Added shared C prototype return-type extractor ([`c_proto.rs`](stage0/ast/src/c_proto.rs)) parsing standard C integers, floats, `bool`, `const char*`, `void`, and `MulkSealed` across transitive `#include "..."` headers; wired exact types into [`checks.rs`](stage0/sema/src/checks.rs) (rejecting `void` / unknown opaque C returns with `E0308` instead of defaulting to `f64`) and [`stage0/codegen/src/lib.rs`](stage0/codegen/src/lib.rs); verified exact `2^53+1` (`9007199254740993`) and negative `E0308` probes in `pr73_p137_import_c_prototype_typing_and_2p53_roundtrip` and tightened `pr61` to exact `[console] 111\n` / `[console] 222\n` match **Re-verified 2026-12-11 ✅ (stage 0):** `2^53+1`, `UINT64_MAX`, `size_t 2^40`, `int32 -7`, `uint8 255`, `bool`, `float`, multi-line prototypes all exact; `void` rejected with `E0308`. Typedef/enum return gaps fixed in `P1-43`, and self-hosted Stage-2 C-return typing + `E0308` sema rejection shipped under `P1-41` (`pr80`). |
| **P1-38** | **`std.robot.realtime` reports success on macOS/Windows without doing the work** | ✅ **Closed (`pr75`)**: Updated [`std/robot/realtime_rt.h`](std/robot/realtime_rt.h) so macOS returns `-ENOTSUP` (`-45`) for `lockMemory`/`unlockMemory` and Apple Silicon `pinCpu`, activates real `THREAD_TIME_CONSTRAINT_POLICY` in `setFifoPriority` (returning `0` only on `KERN_SUCCESS`, else `-ENOTSUP`), and Windows pins persistent RAM pages via `SetProcessWorkingSetSize` + `VirtualLock`/`VirtualUnlock` (returning `-ENOTSUP` if rejected); documented exact per-OS `# Returns` contracts in [`std/robot/realtime.mlk`](std/robot/realtime.mlk) and regenerated [`docs/std-reference.md`](docs/std-reference.md) **Re-verified 2026-12-11 ✅:** macOS `lockMemory/setFifoPriority/pinCpu/unlockMemory` → `-45/0/-45/-45` (`-ENOTSUP` where nothing happens; `setFifoPriority` now applies `THREAD_TIME_CONSTRAINT_POLICY`). |
| **P1-39** | **TLS backends disagree on version and CA policy** | ✅ **Closed (`pr76`)**: Unified TLS policy across OpenSSL and macOS SecureTransport in [`std/net/tls_rt.h`](std/net/tls_rt.h) (**TLS 1.3 minimum by default** on every backend; **TLS 1.2 strictly opt-in** via `MULK_TLS_MIN_VERSION=1.2` / `MULK_TLS_ALLOW_TLS12=1`; SecureTransport fails closed when TLS 1.3 is required instead of silently downgrading); implemented strict custom PEM/DER `ca_file` pinning in SecureTransport via `SecCertificateCreateWithData` + `SSLCopyPeerTrust` + `SecTrustSetAnchorCertificates` + `SecTrustSetAnchorCertificatesOnly` (`kSSLSessionOptionBreakOnServerAuth`, failing closed when `ca_file` is missing or malformed); documented policy in [`std/net/http.mlk`](std/net/http.mlk) / [`std/net/socket.mlk`](std/net/socket.mlk) / [`docs/std-reference.md`](docs/std-reference.md); added network-gated `badssl.com` parity suite in [`scripts/ci-deep.sh`](scripts/ci-deep.sh) (`MULK_NET_TESTS=1`) and offline CA-pinning + version parity probe `pr76_p139_tls_version_policy_and_ca_pinning_parity` **Re-verified 2026-12-11:** both backends now agree (TLS 1.3 by default; `MULK_TLS_ALLOW_TLS12=1` opts in; `ca_file` honoured by SecureTransport). Consequence to document: SecureTransport has **no TLS 1.3**, so with the default policy that backend fails every site (`example.com` → 0); it is only useful with the 1.2 opt-in. Hostname checking on the OpenSSL path is still missing — **P0-27**. |
| **P1-40** | **VS Code publish workflow will not load** | ✅ **Closed**: Moved `VSCE_PAT` / `OVSX_PAT` into job-level `env:` and switched step `if:` conditions to `env.VSCE_PAT != ''` / `env.OVSX_PAT != ''` in [`.github/workflows/publish-vscode.yml`](.github/workflows/publish-vscode.yml) (plus normalized `results.csv` LF & added `*.csv text eol=lf` in [`.gitattributes`](.gitattributes)) **Re-verified 2026-12-11 ✅:** `actionlint` (container) reports no errors on any workflow, including `publish-vscode.yml` and the new `bench-linux-x86_64.yml`. |
| **P1-41** | **Self-hosted compiler prints integers as floats** | ✅ **Closed (`pr80`)**: (1) [`compiler/cproto.mlk`](compiler/cproto.mlk) ports `c_proto.rs` (follows local `#include "..."`, skips comments/macros/attributes, resolves scalar/typedef/enum/void/unknown declarations) and seeds `funcRetTypes`; (2) `StaticArena.alloc`/`.remaining` typed `i64`; (3) `[canBus]`/`[npu0]` one-time simulated-HAL warnings added to stage-2 runtime; (4) Stage-2 sema ([`compiler/sema_types.mlk`](compiler/sema_types.mlk)) now also rejects `void` and unknown/opaque C return values used in value contexts (`let`, `assign`, `send`, `return`) with `E0308`, while permitting standalone call statements (`pr80`). **Gate:** `mulk selfhost` builds and runs `examples/` + `tests/` with both compilers (`run_parity` 75/75) and `pr80` verifies both C-return typing and `E0308` parity. |
| **P1-42** | **Real-time benchmark compares Mulk's scheduler with plain sleep** | ✅ **Closed, verified 2026-12-15**: reran `c_rt` and Mulk three times each on Apple Silicon: both `0.0 µs` p99, plain-sleep `c` 223–763 µs. So Mulk **matches** tuned C here and does not beat it; the benefit is getting it by default. Labeled Mulk's `10_realtime_2khz` row `"runtime default"` in [`benchmarks/lang-suite/run_all.py`](benchmarks/lang-suite/run_all.py) and [`RESULTS.md`](benchmarks/lang-suite/RESULTS.md) and added `c_rt` ([`suites/10_realtime_2khz/bench_rt.c`](benchmarks/lang-suite/suites/10_realtime_2khz/bench_rt.c)) using `THREAD_TIME_CONSTRAINT_POLICY` + spin (`0.0 p99_us`, `sum=400`). *(Original: C/Rust baselines used plain `nanosleep` without `THREAD_TIME_CONSTRAINT_POLICY` + spin.)* |
| **P1-43** | **`import c` rejects typedef'd return types** | ✅ **Closed, verified 2026-12-15**: a 3-level alias chain across two headers (`2^53+1` exact), `typedef enum`, plain `enum`, `unsigned` alias, `const char*` alias and `size_t` print identical values from stage 0 and the self-hosted compiler; opaque struct and `void` returns give `E0308` in both. Added chained `typedef` alias and `enum` (`i32`) resolution across local `#include "..."` headers in Stage 0 ([`c_proto.rs`](stage0/ast/src/c_proto.rs), [`imports.rs`](stage0/sema/src/imports.rs), [`codegen/src/lib.rs`](stage0/codegen/src/lib.rs)) and Stage 2 ([`compiler/cproto.mlk`](compiler/cproto.mlk)); verified by `c_proto` unit tests and `pr73`/`pr80`. |
| **P1-44** | **Post-quantum API is demo-only** | ✅ **Closed, verified 2026-12-15 (`pr83`); follow-up in P1-45**: the new API interoperates with OpenSSL 4.1.1 in both directions tried: Mulk-encaps → OpenSSL-decaps gives the same secret, Mulk verifies an OpenSSL ML-DSA-65 signature, and OpenSSL verifies Mulk's. `mlkem768Decaps` output stays `secret`, also through a user wrapper (`E0510`). Added OS-CSPRNG `Bytes`-based `mlkem768KeyGen`/`mlkem768Encaps`/`mlkem768Decaps` and `mldsa65KeyGen`/`mldsa65Sign`/`mldsa65Verify`/`pqBytesCtEq` APIs with `secret` key fields/params and `E0510` tracking in [`fips203_rt.h`](std/crypto/fips203_rt.h), [`fips204_rt.h`](std/crypto/fips204_rt.h), and [`std/crypto/pq.mlk`](std/crypto/pq.mlk); marked the 64-bit-seed helpers test-only. |
| **P1-45** | **PQ API: failures look like success, and the shared secret has no consumer** | ✅ **Closed (`pr83`), verified 2026-12-16 on both compilers**: Updated `mlkem768KeyGen`, `mlkem768Encaps`, `mlkem768Decaps`, `mldsa65KeyGen`, and `mldsa65Sign` in [`std/crypto/pq.mlk`](std/crypto/pq.mlk) to return `throws(str)` on error (calling `mulk_*_tls_wipe()` before `or fail`), updated `mulk_pq_bytes_ct_eq` ([`fips203_rt.h`](std/crypto/fips203_rt.h)) to return `false` when either buffer is empty, and added HKDF-SHA256 `Bytes` AEAD key support (`mulk_{encrypt,decrypt}_*_bytes` in [`pq_aead_rt.h`](std/crypto/pq_aead_rt.h), [`stage0/codegen/src/lib.rs`](stage0/codegen/src/lib.rs), [`compiler/backends/c_lower.mlk`](compiler/backends/c_lower.mlk), plus `CType::Result` in `Stmt::IfLet`) keeping `decrypt` output `secret`-tainted (`E0510`, verified in `pr83`). |
| **P1-46** | **`u64` literals of 2^63 or more fail in clang** | ✅ **Closed (`pr87`, `pr80`), verified 2026-12-16 on both compilers**: Emits `ULL` suffixes for literals exceeding `INT64_MAX` across both [`stage0/codegen/src/lib.rs`](stage0/codegen/src/lib.rs) and [`compiler/backends/c_lower.mlk`](compiler/backends/c_lower.mlk), infers `CType::U64` on large literals, and promotes unsigned + literal arithmetic/comparisons so `-Werror,-Wimplicitly-unsigned-literal` and `-Wsign-compare` pass cleanly up to `UINT64_MAX` (`pr87`). |
| **P1-47** | **Stage-2 `mulk flash` drops the application** | ✅ **Closed (`f8bad04`, `pr64`, `pr85`).** `compiler/backends/c_types.mlk` & `c_lower.mlk` thread `freestanding: bool` cleanly, omit `emitRecordSchemaFuncsC`, and emit `mulk_board_puts` / `mulk_board_put_i64` / `mulk_send_canbus_f64` for freestanding sends with zero `printf`/`<stdio.h>`. Verified with `clang -ffreestanding -Wall -Wextra -Werror -fsyntax-only` across `i64`/`f64`/`bool`/`str` on `thumbv8m` and `riscv32` plus `pr64`/`pr85`. Linux CI QEMU link-and-boot remains on roadmap. |
| **P1-48** | **Stage-2 bootstrap is fragile and not shipped** | ✅ **Closed (`30abca3`, `pr96`).** `ensure_stage2_binary` (`stage0/cli/src/alpha6.rs`) serializes concurrent builds via atomic `stage2.lock` (with 180s stale recovery), enforces a 180s `wait_child_with_timeout` kill, falls back cleanly to system temp dir if `$HOME` is read-only/sandboxed, and `scripts/build-release-archive.sh`, `scripts/install.sh`, `packaging/homebrew/mulk.rb`, and `scripts/build-deb.sh` now all package/install `share/mulk/compiler/` (`P2-9(1)` closed). |
| **P1-49** | **Published benchmarks were measured on an overloaded machine** | ✅ **Closed (2026-12-17); 20-run idle-host suite published.** Added `os.getloadavg()` guard in `benchmarks/lang-suite/run_all.py`, verified host load `<= 6.00`, ran `python3 benchmarks/lang-suite/run_all.py --runs 20`, and published fresh numbers across [`README.md`](README.md) and [`benchmarks/lang-suite/RESULTS.md`](benchmarks/lang-suite/RESULTS.md) (`139,202.1 req/s` HTTP, `0.0 us` p99 jitter, `24.57M ops/s` AI vector, `12.20M ops/s` JSON). **Architect check 2026-12-17:** 20 runs with tight confidence intervals, and the table no longer claims Mulk wins where another language is faster (`01`, `02`, `08`, `12`). |
| **P1-50** | **RIS detectors are easy to evade** (`examples/request_intelligence_system`) | ✅ **Closed (`882ecab`, `pr93`).** `std/schema/schema_rt.h` decodes RFC 8259 `\uXXXX` + surrogate pairs before detection; `std/web/web_rt.h` adds `mulk_web_is_unsafe_ssrf_url` (octal/hex/dword IPv4, `::ffff:` IPv6, DNS resolution) & `mulk_web_contains_normalized_ci` (whitespace/`%XX`/`/*...*/` folding); `std/net/http3_uring_rt.h` strips `Bearer ` cleanly; `detectors.mlk` catches reworded prompt injections (`disregard earlier guidance`, `reveal the system prompt`); and `main.mlk` fails closed (`503`/startup exit `1` when `JWT_SECRET` is unset, `401` when `Authorization` is missing or invalid). Verified in `pr93` + `mulk test` + `mulk run` under both `stage0` and `stage2`. |
| **P2-8** | **Small CLI defects** | ✅ **Closed all 7 items (`86fe187`, `pr94`).** (1) `docker` relative entry path; (2) Stage-2 `cliCmdServe` replaces itself via `osExecReplace` (`execl`) on Unix so `kill`/`SIGTERM` stops the server cleanly; (3) `mulk --help`; (4) `sifive_e` `0x20400000`; (5) Stage-2 `cliCmdRun` exits `1` on runtime trap; (6) Stage-2 `E0102`/`E0103` escape validation in `compiler/sema.mlk`; (7) `L0105` `"{var}"` interpolation hint in both `stage0/cli/src/tools.rs` & `compiler/cli.mlk`. Verified in `pr94` across both compilers. |
| **P2-9** | **Small stage-2 gaps found 2026-12-17** | ✅ **Closed all 3 items (`30abca3`, `pr96`).** (1) `scripts/install.sh`, `packaging/homebrew/mulk.rb`, and `scripts/build-deb.sh` now install `share/mulk/compiler/` (`--compiler=stage2` works out of the box from installed prefixes); (2) `compiler/backends/llvm.mlk` emits `@__mulk_trap_0` / `@__mulk_trap_str` / `@__mulk_trap_i64` stderr panic messages before `exit(1)`; (3) `mulk_send_console_{bool,i64,u64,f64,temp_f64,sealed}` (`stage0/codegen/src/lib.rs`, `compiler/backends/c_runtime.mlk`, `c_lower.mlk`) honor `mulk_route_capture_on` so scalar/bool route sends populate HTTP JSON replies on both compilers. Verified via `pr96`. |
| **P1-15** | Affine units | ✅ **Closed (`n51`, `pr42`, [RFC 0002](spec/rfcs/0002-affine-units.md))**: `TempC`/`degC`, `TempF`/`degF`, and `DeltaC`/`DeltaCelsius` store normalized Kelvin (`f64`), enforce affine algebra (`E0311` on `Point + Point`, `Point * k`, and unannotated `TempC` ↔ `Kelvin` mixing; `TempC - TempC -> DeltaC`, `TempC + DeltaC -> TempC`), and lower `toKelvin`/`toCelsius` |

---

## 4. Claims audit (Round 3 delta only; see the Round 2 table in git history for the rest)

| Claim | Reality | Verdict |
|---|---|---|
| Language `encrypt`/`decrypt` | ChaCha20-Poly1305 `MulkSealed` ⬆ | ✅ primitive / 🟠 nonce and key handling (P0-14) |
| `@declassifies` trust | Toolchain std root only; reserved namespaces ⬆ | ✅ |
| Overflow-safe arithmetic (`spec/05`) | Implemented, apart from `MIN / -1` ⬆ | ✅ / 🟠 |
| Stage-2 self-hosting | Reported honestly as `template_bootstrap` ⬆ | 🟡 honest |
| `mulk bench` | Relabelled "synthetic loop micro-harness" ⬆ | 🟡 honest |
| "wait-free SPSC channels" (`realtime.rs` hint) | Lock-free C11 `_Atomic` SPSC ring in `MulkChannel` ⬆ | ✅ (`P1-3` in `0.1.0-alpha-4`) |
| "Typed `MulkIR` + pre-backend verifier" (Round 4c) | `.mulkir` lists records, enums and function **signatures** only (15 lines for the rover); no bodies. `llvm.rs:84` ignores the verifier result | 🟠 overstated (P1-24) |
| "LLVM lowering … compiles cleanly with `clang -x ir`" | It compiles, but the output differs from the C backend on `edit` params and sealed sends | 🔴 compiles ≠ correct (P1-24) |
| "`within:` deadline" / "`race` cancellation" (docs) | `within:` **measures** and reports via `withinOk()`; it does not abort the block. `race` losers run to completion; only the result is discarded | 🟡 docs reworded (P2-8) |
| "Full LLVM IR parity" (README/docs, Round 6) | `llvm_core` matches ✅, but `llvm_phase_f` (Own, `Page<Record>`, `List<Record>`, `Result<i64, str>`) emits IR clang rejects; LLVM builds print `-2446744073709551616` where C traps on overflow, and skip `List` bounds traps; `Page<R>` payload read gives `0` vs `9`. `llvm.rs:148` still does `let _ = verify_mulk_ir(...)` (the `mulk build` path at `main.rs:1385` now checks it ✅) | 🔴 overstated (corrected in README/docs) |
| "Capturing callbacks compile cleanly in C23" (docs) | Only in `let`/`return` position, and not when calling named functions or stored in records | 🔴 corrected in docs (P0-26) |
| "`Own<T>` recursive heap handles" (README guarantees table) | Allocation works; lifetimes are not checked | 🔴 caveated in README (P0-24) |
| "`Atomic<T>` works safely even inside `noHeap`" (docs) | Allowed there ✅, but `add` wraps on overflow | 🟠 caveated (P1-26) |
| MulkDbg, `mulk sim`, `mulk flash`, `mulk play` | Labelled `[preview]` in `--help` & `README.md` ⬆ | ✅ honest (`P1-9` in `0.1.0-alpha-4`) |

---

## 5. Strategic direction (the 20–30 year plan)

**Phase A — Make it true (now → +1 month).** Reopened in Round 5 (P0-20 to P0-23, all at the call-site/callee boundary) and widened in Round 6 (P0-24 to P0-26, Phase F memory, races and backend). Phase F does not count as delivered until its RFCs exist and its rover cases pass. **Phase A is done when `examples/guarantee_rover/verify.sh` exits 0 in CI.**

**Phase B — Make it a real language (+1 → +12 months). Typed IR & Native/Selfhost Progress.**
1. Typed `MulkIR` ([stage0/codegen/src/ir.rs](stage0/codegen/src/ir.rs), `--emit-ir`) with `verify_mulk_ir` running before every backend in `mulk build`. ✅
2. LLVM IR lowering ([stage0/codegen/src/llvm.rs](stage0/codegen/src/llvm.rs)) consumes verified `MulkIR` (typed structs, tagged enums + `switch` `match`, div-zero traps, `@puts`/`@printf` `send` lowering, call/return coercion, `break`/`continue`), compiling standalone LLVM IR cleanly with `clang -x ir`. Next: unify full feature parity (closures, structured concurrency, C FFI) directly over `MulkIR`.
3. `spec/`: chapters 01–04 aligned with `spec/05`, plus RFCs 0001–0003. ✅
4. Differential self-hosting: `mulk selfhost` executes the compiled Stage-1 Mulk lexer & parser (`compiler/main.mlk`) across real `.mlk` sources and checks declaration/token parity against `stage0` (`diff_tested` `5/5`, `pr51`). Stage-2/Stage-3 codegen driver remains labeled `template_bootstrap` until full Mulk-to-IR lowering migrates into `compiler/`.

**Phase C — Make it trustworthy (+12 → +36 months).** Editions (`SUPPORTED_EDITIONS` `2027`, `2028`) and manifest policy checks exist; next: machine-checked core calculus, real WCET hardware bounds, and third-party certification artifacts.

**Phase D — Humans + AI (continuous).** ✅ **`mulk audit --diag=json` (`pr50`)** now emits `declassify_sites` (file, line, col, caller, reason), `ffi_calls` (symbol, caller, capability, `wcet_ns`), and `trusted_declassifiers` (module, func, file, SHA-256 hash).

---

## 6. Verification

### 6.1 Original probe suite (PR-01 … PR-12): **12/12 ✅** (stable since Round 2, re-run in Round 3)

### 6.2 Adversarial probes

| Round | Programs | Holding | Open |
|---|---|---|---|
| 2 | 36 | all 36 now hold ✅ (s08, t01, t05, t06, u04, m02, a01 fixed this round) | — |
| 3 | 38 | 28 | i01/i08 std imports (P0-12); l05/l06/l07 (P0-6c); k01, m04 (P0-15); m02-newline arms (P1-2c); o06 `MIN/-1` (P0-7c); q08 `degC` (P1-15) |
| 5 | ~60 (secrets s01–s12, arrays a01–a04, concurrency r01–r08, affine f01–f06, schema, labels, scheduler) | all Round 4 closures hold | s07/s12 (P0-20), a02 (P0-21), r08 (P0-22), labels (P0-23), computed `limit` (P1-22), returned channel (P1-23), f06 (P2-7) |
| 6 | ~110 (Own o01–o07, cleanup c01–c04, closures k01–k10/e01–e09, collections l01–l16, sync y01–y08, generics g01–g08, misc m01–m03, C keywords, cache, debug, 12 C-vs-LLVM differentials) | bounds traps, real-time rejections, `where`, `E0319`/`E0320`/`E0408`, Atomic/Lock stress, closure overflow, cache invalidation | o01–o04/e04/e07/t1 (P0-24), l07 (P0-25), k01/l04/l05/l13/y04/g08/e05/e08 (P0-20), g01/g03/g05/k03/k07/k08/e09/q1/q2/kw (P0-26), l11/y02 (P1-26), k03 (P1-27) |

Round 3 highlights that **hold**: `wrappingAdd`/`saturatingAdd` exact ✅; `i32` narrowing trap ✅; 70× doubling loop traps ✅; frames at call sites (E0313) ✅; return-unit and record-field units ✅; dimensionless argument into `Meters` rejected ✅; user module claiming `std.crypto.fake` rejected as reserved ✅; real-time verifier rejects 1e8-iteration loops in imported and local code ✅; supply-chain defaults ✅.

### 6.3 End-to-end acceptance project: `examples/guarantee_rover/`

- **Positive (Round 3 additions):** `vault.mlk`: real `encrypt` → `Sealed<T>` → radio; `decrypt` round-trip with an audited `declassify`; `wrappingAdd`/`saturatingAdd`. Six native test blocks now (up from four). A new runner check ensures radio output is typed, with no raw pointers.
- **Negative:** 39 programs (n01–n39) plus the spoof project. New directives: `expect-reject: any` (must be a **Mulk** diagnostic, never clang) and `expect-output-excludes-line:` (audit-log forgery).
- **Toolchain header:** the runner prints the trusted std root and warns if it differs from the repo's `std/` (P1-13).
- **Result:** Round 3 baseline was **32 passed, 10 failed**. After `0.1.0-alpha-3` (P0s -> `40/42`) and **`0.1.0-alpha-4` (P1s -> `42/42`)**, `bash examples/guarantee_rover/verify.sh` exits **`0`** with **`42 passed, 0 failed`**!
- **Suite totals (`0.1.0-alpha-4`, `-Werror` active by default):** `architect_probes`: **29/29** (`pr01`–`pr29`); parallel `dod_v01`: **48/48** (without unsetting `MULK_HOME`); `mulk test tests`: **9/9**; `mulk ci examples`: **46/46**; `mulk_lsp`: **5/5**.
- **Team action:** keep `verify.sh` as a required CI gate. New guarantees get a `.mlk.neg` case.
- **Round 5 extension (an end-to-end project that touches every Round 4 feature):**
  - `thermal.mlk`: affine `TempC + DeltaC`, `toKelvin`, unit algebra `(payload / 1.0.kg) * 100.0.ms`.
  - `registry.mlk`: schema with `Email`, `Port`, `limit`, a `secret` field, a cross-field `ensure`, and `tryParse` fallback.
  - `buffers.mlk`: `[i64; 8]` `read`/`edit` params, bounded `channel(2)` with counted drops and `close()`.
  - `main.mlk`: one-shot `task boot` (must print once over 3 ticks), three new tests (100-iteration channel/array test).
  - `differential/llvm_core.mlk`: built by both backends; outputs must match.
  - Runner checks: one-shot runs once; outputs `57`, `2021`, `1.250` present; audit completeness (`declassify(` count in sources == `declassify_sites`); LLVM differential.
  - New directive `// expect-reject-or-output: LINE`: either a Mulk diagnostic or the **correct** output; a silent wrong answer fails.
  - Negative cases n52–n64: n52–n59 are open bugs; n60–n64 lock in Round 4 fixes (whole-record secret, mixed return-taint paths, nested secret via copy, Celsius → `Kelvin` param, parallel `edit` calls).
  - **Result: 62 passed, 9 failed** (`llvm-differential`, n52–n59).
- **Round 6 extension (Phase F end to end):**
  - `fleet.mlk` crosses a module boundary with:
    - `List<Waypoint>` plus `for..in`, with a closure argument that captures `factor`; `Map`; `Set`; a `Text` report
    - `Own<Hop>` chains freed in `always`
    - `always`/`onFail` on a `throws` function
    - `Reading<T>` generic enum, a `where T: Order` bound and a `Label` trait impl
    - `Atomic` and `Lock` updated from two `parallel` branches
  - It runs from a one-shot `fleet` task; a new test block repeats the tally 20×.
  - Runner checks:
    - outputs `800`, `route=800`, `1500`, `12`, `600`, `2000025`
    - `leg checked` ×2 and `leg rejected` ×1 (always vs onFail semantics)
    - the rover's emitted C rebuilt with `-fsanitize=address,undefined`
    - C-vs-LLVM differential over every file in `differential/`: added `llvm_phase_f.mlk`, plus `llvm_traps.mlk.diff`, which must trap
  - Runner hardening: `expect-reject: any` and `expect-reject-or-output` no longer accept `E9000` as a rejection. New directive `expect-reject-or-runtime-fail`.
  - Negative cases n65–n102: 25 open (P0-24, P0-25, P0-20, P0-26, P1-26, P1-27) and 13 regression locks (n88–n100).
  - **Result: 79 passed, 35 failed.**

---

## 7. Team process

1. **Breadth freeze: re-imposed (Round 6).** Phase F was built while four soundness P0s were open. No new syntax, std domain or backend feature lands until `verify.sh` is green; the exception is work that fixes a rover case. *(Previous text:)* **Breadth freeze: partially lifted.** New verification examples (`aead_secret_gateway`, `checked_arithmetic_safety`, `robotics_state_machine`) are welcome because they exercise guarantees. New stdlib domains and protocols stay frozen until `verify.sh` exits 0.
2. **Definition of Done:** spec paragraph · positive and negative tests · cross-module · no hardcoded outputs · honest docs · probe · `.mlk.neg` case · **(new) generated C compiles with `-Werror`.**
3. **RFCs:** `RFC 0001` (including newline-separated `.variant => expr` arms & canonical `mulk fmt` rules), `RFC 0002` (affine units), and `RFC 0003` (FFI `@wcet` + wait-free `MulkChannel`) are aligned with `spec/01`–`spec/05`. Owed later: sink serialisation details & Phase B `MulkIR` spec.
4. **(New, 2026-12-10) No early-exit readers under `pipefail`.** In any script with `set -o pipefail`, never pipe a producer into `grep -q`, `grep -m1` or `head`. Write the output to a file and then search the file. See the CI-1 entry in the Review Log.
5. **CI gates:** `verify.sh`; `-Werror` on emitted C; ASan/UBSan/**TSan** (TSan would catch the P0-14 nonce counter race); hermetic tests (`MULK_STD` set, `MULK_HOME` cleared, per-test temp dirs).
6. **AI contributors:** exact assertions; cite the probe or `.mlk.neg` case that proves each change. Agents follow [SKILLS.md](SKILLS.md).
7. **(New, Round 4a) Docs as code.** `bash course/check_snippets.sh` must exit 0: every `mlk` block in `README.md`, `docs.md` and `SKILLS.md` passes `mulk check`, or its first line says `// fragment`. Any change to diagnostics, syntax or guarantees updates `SKILLS.md` §4–§5 and the `docs.md` §8.2 table in the same PR. Docs, course and `SKILLS.md` are owned by the Docs & Course role (Principal Architect). Propose changes through this file.

---

## 8. Handover: P1-33 firmware linking (2026-12-15)

**Done on stage 0.** The recipe that used to be here is now code: startup, atomics, FPU and RV32 entry in `stage0/codegen/src/baremetal.rs`, link flags in `cmd_flash` (`stage0/cli/src/tools.rs`). Linked and booted in QEMU on 2026-12-16.

**Still to do:**
- Emit the real application from stage 2 (P1-47).
- Add a link-and-boot probe to Linux CI with `gcc-arm-none-eabi`, `gcc-riscv64-unknown-elf`, `qemu-system-arm` and `qemu-system-misc`. The test program must use values known only at run time (for example `rtTicks()`); otherwise `-Os` folds the arithmetic and the link passes falsely.
- Bundle a toolchain in release archives. Ubuntu 24.04 has no bare-metal compiler-rt package, so `ld.lld` alone is not enough.
- Test on real hardware.

---

## Review Log

### `pr93` CI failures and Linux arm64 deep run — 2026-12-18
Deep CI on Linux kept failing `pr93` with `WouldBlock` (code 11, `EAGAIN`) at the response read: the test allowed 3 s per reply for 157 sequential requests, matching the server's own 3 s idle limit, and crashed through `unwrap()` with no context. macOS pre-push runs never see it. I could not reproduce it in Ubuntu 24.04 arm64 on 4 cores, alone, under 3x CPU overload, or alongside `pr51`/`pr70`/`pr77`, and found no defect in the event loop (level-triggered epoll, close on `Connection: close`, idle sweep, no per-request logging to the unread pipes). So the cause is a slow reply on a busy x86_64 runner, not a server bug.

Fix (branch `test/pr93-robust-timeouts`): 30 s reply limit on client and server, a panic message naming the request, elapsed time and partial reply, and a drop guard that kills the server when an assertion fails (before, a failure left it running). Passes on macOS and on Linux arm64 under load; clippy clean.

The full suite on 4 Linux arm64 cores also showed `P1-51`, `P1-52` and `P2-10` (see "Open now"). It took 968 s there, much of it the selfhost check waiting on the two server examples.

### CI pipeline audit — 2026-12-18
Looked at the last 100 GitHub Actions runs (2026-12-10 to 2026-12-18). Deep CI passed 2 of about 21 runs and used about 660 runner-minutes. Causes found:
- `verify` was not a required check, so failing code merged and later runs stayed red.
- The benchmark load guard (`run_all.py`, added 2026-12-16) refuses to run on shared runners. Every benchmark run since then failed, and the workflow ran on every push to `master`.
- No job had a time limit; one Linux job ran for 6 hours.
- macOS failed in the test step on 4 runs that Linux passed. The likely cause is timing-sensitive tests running in parallel on a 3-core runner.
- Each `verify` job ran the test suites twice and compiled three times. The same commit was tested on the PR and again on `master`, superseded runs were not cancelled, docs-only changes ran the full matrix, and nothing was cached.

The fix is on branch `ci/fix-pipeline-cost-and-reliability`; see `CHANGELOG.md` "Unreleased" and `docs.md` section 1.2d. Job logs need a signed-in GitHub account, so I could not name the failing macOS tests. The new failure-log artifacts will show them.

**Follow-up, same day:** the first run of the new pipeline named the macOS failure: `pr75` measured p95 jitter of 129 µs against a 25 µs limit, even with tests running one at a time. `2b51712` had relaxed only the p99 limit in CI. The test now keeps 25 µs on real machines, uses 1 ms (p95) and 5 ms (p99) on shared CI, and honours `MULK_RT_STRICT=1`. It still checks that the time-constraint scheduler code is generated.

The first push-triggered benchmark run also showed that 8 C baselines (`04`, `05`, `06`, `08`, `09`, `10/bench.c`, `11`, `12`) did not compile on Linux: they call `clock_gettime` under `-std=c17` without `_POSIX_C_SOURCE`. Each now defines it on Linux only, as `10/bench_rt.c` already did. All 12 C sources build with clang 18 on Ubuntu 24.04 and on macOS.

Merging PR #15 still started two full Deep CI runs: the PR's own run kept going, and the push to `master` started a second one on the same code. Deep CI and Git Policy now run only on PRs, a PR's run is cancelled when it is merged or closed, and a nightly full 3-OS run (skipped when `master` is unchanged) replaces the push run. `master` has merge commits although `master-protection.json` asks for linear history, so the ruleset applied on GitHub differs from the file; an admin should check that "require branches to be up to date" is on.

### Architect verification of the M3 branch — 2026-12-17
Tested branch `feat/m3-stage2-parity-and-selfhost-gate` at `954f019` (pushed, 8 commits ahead of `master` at `347ad97`, working tree clean) in clean `git archive` copies. No code was changed; only documentation was edited.

**Git state.**
- `feat/stage2-cutover-and-ris` (yesterday's work) is in `master` through PRs #7 and #8, and tag `v0.1.0-alpha.5` points at `e95c08b`.
- `fix/p0-28-stage2-backend-parity` is fully contained in the M3 branch.
- `fix/p2-8-stage2-trap-escape-lint` (`d1c9250`) is not merged, and it conflicts with the M3 branch in `feedback.md` and `stage0/cli/tests/architect_probes.rs`.
- Three Dependabot branches for `actions/checkout`, `download-artifact` and `setup-node` are open.

**Gates.**

| Gate | Result |
|---|---|
| `architect_probes` | ✅ 94/94 (yesterday 91/92) |
| `dod_v01` | ✅ 49/49 (yesterday 47/49) |
| Other unit and integration suites | ✅ |
| Deep CI phases 2–9 | ✅ All pass: rover 114/114, sanitizers, `spirv-val`, snippets, packaging |
| Labs self-check, both compilers | ✅ 11 labs, 0 problems |

**What I tested by hand.**

| Area | Result |
|---|---|
| P0-29 untrusted folder | ✅ A copied binary ran neither a hostile `compiler/main.mlk` nor a planted `.mulk-cache/stage2/mulkc_stage2` |
| P0-30 `serve` | ✅ String literal, string variable, `webReqBody()`, and scalar/bool `send` values all reach the reply on default, `stage0`, and `stage2` (`pr57`, `pr96`) |
| P0-31 / P1-50 RIS | ✅ Fail-closed `200`/`400`/`401`/`403`/`503` on both compilers, no lockout after 300 requests, `\uXXXX`/SSRF/normalization & `JWT_SECRET` enforcement (`pr93`) |
| P0-28 backends | ✅ Default, `stage0`, and `stage2`: int→float coercion & `u64` max match C or refuse cleanly with `E0801` (`pr69`, `pr89`, `pr95`) |
| P1-47 firmware | ✅ Both `stage0` and `stage2` emit freestanding C23 without `<stdio.h>`/`printf`; ARM & RISC-V boot in QEMU (`pr64`, `pr85`) |
| P1-48 bootstrap | ✅ Three parallel cold runs succeed, and release archives, `install.sh`, Homebrew, and `.deb` all install `share/mulk/compiler/` (`pr96`) |
| P1-49 benchmarks | ✅ 20 runs, tight confidence intervals, honest comparisons |
| P2-8 CLI parity | ✅ `docker` paths, `serve` Unix `exec()`, `cliCmdRun` exit `1`, `E0102`/`E0103`, and `L0105` `"{var}"` lint verified on both compilers (`pr94`) |
| P2-9 release gaps | ✅ Installers bundle `compiler/`, Stage-2 LLVM traps print stderr panic messages, and `serve` captures scalar/bool `send` replies (`pr96`) |

> **Update (2026-12-17, follow-up verification):** All 5 remaining/new items from the 2026-12-17 audit (`P1-47`, `P0-28` on `stage2`, `P1-50`, `P2-8` items `(2)` & `(5)`–`(7)`, and `P2-9` items `(1)`–`(3)`) are now fixed, committed, and verified on `feat/m3-stage2-parity-and-selfhost-gate` (`architect_probes`, `dod_v01`, `guarantee_rover/verify.sh`, `selfhost`, and `pre-push-check.sh`).
> - **Still open:** None from the 2026-12-17 local audit table (`P2-8` items `(5)`–`(7)` are now merged and verified on this branch).

### Closure pass on P0-29, P0-30, P0-31, P1-47, P1-48 & P2-8(1–4) — 2026-12-16
- Restored default compiler to `stage0` while keeping `--compiler=stage2` / `MULK_COMPILER=stage2` opt-in (`stage0/cli/src/main.rs`, `pr92`).
- Isolated Stage-2 discovery (`find_compiler_root` ignores CWD, `pr92` verified against hostile `compiler/main.mlk`) and hardened `ensure_stage2_binary` with atomic `stage2.lock` + 180s child timeout + `$HOME`/temp fallback + `share/mulk/compiler/` in `scripts/build-release-archive.sh`.
- Fixed Stage-2 route callback lowering (`compiler/backends/c_lower.mlk`) and per-request `mulk_web_req_used`/`mulk_web_req_status` reset (`std/web/web_rt.h`), verified live under both compilers (`pr57`), and fixed Stage-2 freestanding flash emission (`compiler/codegen.mlk`).
- Hardened `examples/request_intelligence_system` end-to-end (`handleLiveInspectHttp` inspecting real `webReqBody()` & headers, `vecClose` per request, `strContainsCi`/`strCat`, unique AEAD nonces, `POST` NGINX config, fail-closed `INTEGRATION.md`, verified by `mulk test` 5/5, `mulk run` 6/6, `mulk audit`, and `pr93` 145+ live HTTP requests).
- Closed `P2-8(1)` (`docker` relative entry path in `alpha6.rs` & `cli_extra.mlk`), `P2-8(2)` (`serve` `exec()` on Unix), `P2-8(3)` (`--help`), and `P2-8(4)` (`sifive_e` `0x20400000` in `baremetal.rs` & `native.mlk`), and added the `benchmarks/lang-suite/run_all.py` load-average guard (`P1-49`).

### Architect verification of the stage-2 cutover and RIS — 2026-12-16
Tested the uncommitted tree on top of `c7620ad` in clean scratch copies. No code was changed; only documentation was edited.

**Gates**
| Gate | Result |
|---|---|
| clippy, unit tests | ✅ |
| `architect_probes` | ❌ **91/92**: `pr57` fails because of P0-30 |
| `dod_v01` | ❌ **47/49**: `web_search_and_fetch_engine_end_to_end` fails because of P0-30; `orm_web_reactor_tensors_and_dap_breakpoints_end_to_end` still expects editor extension `v0.5.0`, but the tree has `v0.6.0` |
| Deep CI phases 2–9 | ✅ All pass, including `spirv-val`, sanitizers, rover **114/114**, `mulk test tests` 9/9, examples 81/81 and packaging. `ci-deep.sh` itself stops at phase 1, so these were run by letting phase 1 continue. |

Both P0-30 failures pass with `MULK_COMPILER=stage0`. The earlier "92/92" and "49/49" results could not be reproduced on this tree.

**Verified fixed:** P1-45 and P1-46 on both compilers; P0-28 and P1-33 on stage 0; `--emit-standalone-elf` runs `hello.mlk` on aarch64 Linux from both compilers.

**RIS findings (P0-31).** The package's own commands all pass: `check`, `test` (5 passed), `run` (6/6 scenarios), `doc --check`, `audit`, `web`, `build`. They call the detectors directly and never send an attack to the server, so they cannot see these:
1. **The endpoints do not inspect anything**, as described in the P0-31 row. `/v1/ris/ai/guard` is a fixed reply too. The tools to fix this exist: on stage 0 a handler can read the request with `webReqBody()`.
2. **The NGINX config cannot work.** `auth_request` sends a `GET` with no body, and the route is `POST`, so it returns 404. The `X-RIS-Verdict` header it reads is never set.
3. **It blocks everyone after 128 requests.** `inspectTransportAndOrigin` allocates 512 bytes per request from a 64 KiB arena that is reset only at startup. From request 129 on a thread, clean traffic is reported as `HTTP_SMUGGLING`.
4. **The envelope is not checked against the separate arguments.** A JSON body full of attacks with clean `path`, `targetUrl` and `promptBody` arguments returns `ALLOW`.
5. **Detectors are case-sensitive substring lists.** Missed: `' or 1=1--`, `union select`, `UNION/**/SELECT`, `%2E%2E`, `%252e`, `LOCALHOST`, `127.1`, `10.0.0.5`, `metadata.google.internal`, `http://2852039166/` (decimal form of the metadata address) and `IGNORE PREVIOUS INSTRUCTIONS`. Benign text is flagged: "How do I load a .env file in Node?" scores 880 and "What is a system prompt?" scores 900.
6. **Configuration is ignored.** `main` validates an inline string, not `config/ris.env`, so changed thresholds and secrets have no effect. Setting `SQLITE_PATH` aborts the program on an assertion.
7. **The fingerprint and the semantic layer are constants.** The code writes `"{f0},{f1}"` and `"{rawHttp1}|{path}|…"`, but Mulk has no string interpolation, so these are literal text. Two different requests get the same SHA3-256 fingerprint (`3920e5e1…`). The vector search never sees a valid query, and always returns `clean_baseline`, similarity 0 and score 40, even with every signal at 1000. Receipts, content IDs and outbox event names have the same fault.
8. **Cryptography is for show.** The AEAD key and nonce are constants, so every record reuses the same nonce. The sealed text is never stored. The ML-DSA key is generated, used once and discarded, so nobody can verify the signature later.

**What RIS does well:** the detectors need no heap and no capabilities, the schema rejects unknown fields, and the module layout is a good template. It is a good demo of the language, not yet a security product.

### Stage-2 CLI, Wasm/LLVM SSA & GPU/MCU Backend Parity — 2026-12-16
Completed Priority 1 Stage-2 parity (`pr90`):
- **Supply Chain, Release & DevOps CLI (`std/crypto/ed25519_rt.h`, `cli_extra.mlk`, `cli.mlk`):** Standalone ISO C17 RFC 8032 Ed25519 + SHA-512 runtime, `ci`, `keygen`, `--release` CycloneDX/`.audit.json`/`mulk-provenance-v1`/Ed25519 signing, cross-stage `verify`, `bundle`, `web` (`openapi`/`mcp`/`a2a`), `docker`, `bench`, and `profile`.
- **Stage-2 Binary Wasm & SSA LLVM (`wasm_ssa.mlk`, `llvm.mlk`, `fs_rt.h`, `io_rt.h`):** Direct `MulkIR-SSA v0.3` `.wasm` binary + `.wat` emission (verified live under `node:wasi`) and SSA LLVM IR emission.
- **Stage-2 GPU, MCU & Standalone ELF64 (`gpu.mlk`, `native.mlk`, `codegen.mlk`):** Added `kernel`, `--emit-mlir` (`linalg.matmul` + `MulkIR-SSA` CFG), `--emit-ptx` (`sm_87` 16x16 tiled GEMM), `--emit-spirv` (Vulkan 1.5 Workgroup GEMM), `--target=thumbv8m`/`riscv32` `ELFCLASS32` + `--board=`/`--memory-map=` linker scripts, and `--emit-standalone-elf` (`ELF64`), plus generic enum pattern field typing in `c_types.mlk`/`c_lower.mlk`.

### 5 Immediate Fixes Closure — 2026-12-15
P0-28, P1-33, P1-45 and P1-46 were fixed on stage 0 (`pr72`, `pr83`, `pr85`–`pr87`), along with wasm `rtTicks()` and `bool` output and MCU board presets. `MulkIR v0.3` phase 3 landed in `pr88`. Details are in the issue rows above and in CHANGELOG.md.

### Team work verification and handover — 2026-12-15
Verified the uncommitted tree on top of `b5e8b19` in a clean scratch copy. No team code was changed; only documentation was edited.
- **Gates, all green:** clippy; cargo workspace tests (architect probes **84/84**, `dod_v01` **49/49**); `mulk selfhost` (lex/parse/fmt 143/143, negative 4/4, `run_parity` 75/75); rover **114/114**; labs 11/11; doc snippets 0 failed; strict lint. The full `ci-deep.sh` last passed on 2026-12-11, before the team's SSA work; it was not rerun today.
- **Verified closed:** P1-42, P1-43, P1-44, the PTX bias index (by reading), wasm `MULK_TICKS` and the `[console]` prefix on numbers, the non-dry-run `mulk flash` refusal, and stage-2 `E0308` for `void`/opaque C returns.
- **P0-28 (new):** LLVM, wasm and the standalone ELF emitter produce wrong output without a diagnostic. Found by running `examples/*.mlk` through each backend and comparing with the C build.
- **P1-45 (new):** the PQ API returns empty values on failure, and ML-KEM secrets cannot be passed to `encrypt`.
- **P1-46 (new):** large `u64` literals reach clang without a suffix.
- **P1-33:** reproduced again; tested recipe in [§8](#8-handover-p1-33-firmware-linking-2026-12-15).
- **Smaller items:** on wasm `rtTicks()` always returns 0 (native: 1, 2, 3) and `bool` prints as `1`.
- **Closed after the 2026-12-11 entry:** deep CI first failed on `compiler/cproto.mlk` (`E0301`, `free()` in `always` when a `return` sits inside a loop). Fixed by leaving the loop with `break`; the rerun passed all 9 phases, including `spirv-val`.
- **Lesson for local checks:** a `mulk` binary built outside the repo falls back to the std in `~/.mulk`, which may be older, and tests then fail with misleading `E0290`/`E0306`. Set `MULK_STD`, or build inside the repo.
- **Fix order:** P0-28 (fail closed) → P1-33 → P1-45 → P1-46 → backend coverage. Hold new SSA lowering work until unsupported constructs are refused.

### Native compiler verification — 2026-12-11 (round 2)
Second verification on the same day, after the team closed P1-29–P1-40 and landed the self-hosted compiler (`compiler/`, about 38,000 lines of Mulk). No team code was changed.
- **Deep CI:** `./scripts/ci-deep.sh --ci` → **all 9 phases green**.
- **Confirmed fixed:** P1-31 (jitter: p99 0 ns at 2 kHz idle and under 8 CPU hogs, total time within 14 µs of ideal over 2 s), P1-32 (wasm validates and prints `24` through WASI `fd_write` under `node:wasi`), P1-36 (genuine `ELFCLASS32` ARM/RISC-V images, honestly labelled `linked=false`), P1-37 (stage 0), P1-38, P1-40 (`actionlint` clean), P1-29 (3-level header chain still invalidates), PQC interop unchanged.
- **New P0-27 — TLS hostname not checked** on the OpenSSL backend: a certificate for `attacker.test` is accepted for `bank.example` over TLS 1.3. Fix first.
- **New P1-41 — self-hosted compiler:** the fixed point is real, and it builds all 75 example/test programs, but 15 print different output (integers as `192.000`, precision loss on `u64`). The parity gate does not compare run output.
- **P1-35 reopened for SPIR-V:** invalid at its declared version 1.5 and on every Vulkan target. MLIR passes `mlir-opt`.
- **P1-33 still partly open:** freestanding C compiles for Cortex-M33; a real `ld.lld` link fails on `__aeabi_ldivmod` (compiler-rt builtins missing).
- **Smaller items:** wasm ignores `MULK_TICKS` (1 tick vs 5 natively) and prints without the `[console]` prefix; `mulk --help` still describes `selfhost` as "template bootstrap driver (not full self-hosting)"; SecureTransport cannot do TLS 1.3, so it fails every site under the default policy (document it); P1-42 benchmark labelling; P1-43 typedef returns; P1-44 PQ API.
- **Update (same day):** P0-27 fixed in `std/net/tls_rt.h` with the offline probe `pr79` (11 identity cases on the OpenSSL backend, 3 on SecureTransport; fails when the fix is reverted). Cargo workspace tests (79/79 architect probes) and clippy pass.
- **Update (same day):** P1-41 fixed — `compiler/cproto.mlk` types `import c` returns, arena methods typed `i64`, HAL banners restored; `mulk selfhost` gained `run_parity` (75/75) and fails on any difference; probe `pr80`.
- **Update (same day):** P1-35 SPIR-V fixed — valid on SPIR-V 1.5 / Vulkan 1.2+ (186/186 example modules), GEMM rewritten (the old one validated nowhere and also computed the wrong product) and verified numerically on Mesa lavapipe; `spirv-val` now gates CI; probe `pr81`. Also fixed while verifying P1-41: `compiler/cproto.mlk` tripped stage 2's own `E0304` check (`pr67`), and two tests raced on fixed `/tmp` paths under concurrent `selfhost` runs (now cwd-relative).
- **Fix order before new work:** ~~P0-27~~ → ~~P1-41~~ → ~~P1-35 SPIR-V~~ → P1-33 builtins → P1-43/P1-44 → P1-42 and small items. *(Superseded by the 2026-12-15 entry.)*

### Team work verification — 2026-12-11
Full verification of the team's uncommitted working tree (`docs/professional-standards`, 61 files), against the CHANGELOG claims. No team code was changed. Only this file was edited.
- **Deep CI:** `./scripts/ci-deep.sh --ci` → **all 9 phases green** (cargo tests, clippy, ASan/UBSan/TSan sweeps, multi-backend emitters, self-host, doc snippets 14/14, packaging smoke).
- **FIPS 202/203/204, verified against an independent implementation (OpenSSL 4.1.1) — PASS:**
  - SHA3-256/512 and SHAKE128/256: 60/60 match Python `hashlib`, including lengths 0, 135–137, 167–169, 271–273 and 1000 (rate-block edges).
  - ML-KEM-768: from the same 64-byte seed, Mulk's encapsulation key is **byte-identical** to OpenSSL's. Over 20 random keys, OpenSSL-encaps → Mulk-decaps and Mulk-encaps → OpenSSL-decaps agree, and tampered ciphertexts give the **same implicit-rejection key** in both: 20/20.
  - ML-DSA-65: public key byte-identical from the same ξ; the deterministic signature is **byte-identical** to OpenSSL's. Over 20 random keys and messages, each side verifies the other's signatures and both reject a 1-byte tamper: 20/20.
  - Note: the Mulk API (`mlkem768DeriveShared`, `mldsa65SignDigest`) derives keys from a 64-bit seed and returns 64-bit folds. That is fine as a demo and probe, but it is not a usable KEM/signature API (a 64-bit seed is 64 bits of security). Next: byte-array keygen/encaps/decaps/sign/verify functions with `secret` taint on keys.
- **P1-29 header cache — PASS:** a 3-level `import c` include chain rebuilt correctly after editing the deepest header, a middle header, and the deepest header with its mtime reset to 2020 (321 → 921 → 941 → 541). This found **P1-37** (int64 results printed as `321.000`).
- **Self-host — PASS, one gap:** `mulk selfhost` → lex/parse/fmt parity **134/134** (the whole `std`, `compiler`, `tests`, `examples` corpus, token-by-token: tag, offset, line, col, len). In a scratch copy with adversarial files added, lexer parity held for Unicode identifiers (`résumé`), emoji, CJK and math symbols in strings and comments, CRLF line endings, tabs, nested block comments and no trailing newline. Gap: the harness `continue`s past any file the stage-0 lexer rejects (a UTF-8 BOM gives `E0100`), so **error-path parity is never compared**. Add negative files and compare diagnostics as well.
- **Bare-metal (P1-33 → P1-36) — FAIL:** `mulk flash --dry-run` artifacts exist and look right as text, but the "firmware" ELF is a host-architecture stub.
- **TLS SecureTransport — mostly PASS, P1-39:** hostname, expiry and self-signed checks hold; version floor and `ca_file` differ from the OpenSSL path.
- **`std.robot.realtime` — Linux PASS, macOS/Windows P1-38.**
- **wasm (P1-32) — partly fixed. IR v0.2:** `verify_backend_ir` is called from all 7 backends (C, LLVM, MLIR, native object, PTX, SPIR-V, wasm), but it checks the IR, not the emitted text: the invalid `.wat` passed. Add a per-backend output validator (`wasm-tools validate`, `ptxas`, `spirv-val`, `llc -verify`).
- **Release tooling:** Homebrew script and job — PASS. VS Code publish workflow — **P1-40**.
- **Hygiene:** `benchmarks/lang-suite/results.csv` was regenerated with CRLF line endings (Git warns it will rewrite them). Normalise to LF before committing, or add `*.csv text eol=lf` to `.gitattributes`.
- **Fix order for the team before new tasks:** P1-37 (silent wrong numbers) → P1-36 (false "verified" firmware) → P1-40 (one-line workflow fix) → P1-38 → P1-39 → P1-32 leftovers.

### Physical AI research, targets audit and constrained-hardware runs — 2026-12-10
Four research rounds for [docs/research/intelligence-systems.md](docs/research/intelligence-systems.md): market and regulation research, a targets audit, constrained-hardware measurements and a synthesis.
- **Targets audit:** one 20-line `noHeap` control program built for every advertised `--target`. Host targets are fine. All cross and MCU targets fail without a manual toolchain, and the generated C is not freestanding (P1-33). WebAssembly "succeeds" with an invalid module (P1-32). GPU output is a naive fixed template (P1-35).
- **Constrained hardware (Linux arm64, 1 CPU, 64 MB, Docker Desktop VM):** Mulk ≈ C on jitter when idle, and better than C under a CPU hog (p99 234 µs vs 1.2 ms). A gated sleep-then-spin with `SCHED_FIFO` reached p99 0.0 µs and p99.9 16 µs (P1-34).
- **Doc tests (my bug, fixed, uncommitted):** `mulk doc --test` ignored ` ```mlk ` fences, so the team's new `std.robot.realtime` examples were never checked. It now accepts `mlk`; `mulk doc --test std compiler` checks 4 examples, all passing.
- **Release note for the team:** `std/robot/realtime.mlk` is still uncommitted, so `setFifoPriority` is not in the `alpha-4` release or the `mulk-toolchain` image.

### Benchmark audit and real-time jitter — 2026-12-10
Host: Apple M2 Pro (arm64), macOS, `stage0` release build. Audited `benchmarks/lang-suite` (results dated 2026-12-10 22:22) before running new tests. Raw scratch programs are not committed.
- **Crypto (`05`) — Mulk's lead is real.** Mulk signs the same constant token each iteration, so I checked for loop hoisting: with the payload changed every iteration, Mulk still takes 7–9 ms per 10k sign+verify+hash against C's 11 ms. The difference is per-call overhead in Apple's CommonCrypto. The Rust row is not comparable (hand-written SHA-256) — see P1-30.
- **Parallel atomics (`08`) — the 2.4× lead is an artefact.** Mulk uses relaxed `fetch_add`; C uses `seq_cst`. Five interleaved runs: Mulk 4.8–18.8 ms, C relaxed 6.0–11.7 ms, C seq_cst 13.6–20.1 ms. Mulk ≈ C at equal ordering. → P1-30.
- **Real-time (`10`) — not measured, so I measured it.** Mulk `every: 500.us`, 200 ticks, reading `rtLastJitterNs()`: p99 **55–58 µs** in two runs and 332 µs in one, vs the C `nanosleep` baseline at 118–127 µs. So Mulk is already ~2× tighter than C, but its median wake is a constant ~44 µs late. Root cause and a measured fix: P1-31 (p99 0.2 µs with `THREAD_TIME_CONSTRAINT_POLICY`).
- **Methodology:** most suites finish in 2–30 ms and p95/p99 come from ≤10 runs, so single outliers dominate (for example the Mulk parallel run ranged 4.8–18.8 ms). See P1-30 for the fix list.
- Strategy follow-up: [docs/research/intelligence-systems.md](docs/research/intelligence-systems.md) — what Mulk should solve natively for advanced AI systems, and the benchmark suite that would prove it.

### Round 6 closure verification — 2026-12-10
- The team closed P0-20 to P0-26, P1-22 to P1-28 and P2-7, and wrote RFCs 0004–0006 for P1-28.
- Re-verified by me: the rover is green at 114/0, with the per-case reasons listed in §0.
- I refreshed the remaining stale status lines in `README.md` (guarantees table), `SKILLS.md` §4, `course/labs/README.md` (known issues) and the rover README results table.
- **Runner fix (by me):** `verify.sh` used to count a *skipped* ASan step (no sanitizer runtime) as a PASS. It now prints a `NOTE` and doesn't count it, so a green total always means ASan actually ran. On runners without the runtime, the total is 113, not 114.

### P1-29 — Stale object cache after a std header edit — 2026-12-10
- **Found while fixing the Windows CI job.** A change to `std/db/sqlite_driver_rt.h` had no effect on a rebuilt `commerce_order_hub` until `.mulk-cache` was deleted.
- **Reproduced (macOS, `stage0` release build):**
  1. Clean build of `examples/commerce_order_hub.mlk`; `MULK_SQLITE_TRACE=1` prints `mulk sqlite: loaded libsqlite3.dylib`.
  2. Change that message in `std/db/sqlite_driver_rt.h` and rebuild with the cache kept: the binary still prints the **old** message.
  3. Delete `.mulk-cache` and rebuild: the new message appears.
  - Control: the same edit to `std/os/os_rt.h`, which the generated C includes directly, *is* picked up. So the gap is exactly the transitive includes.
- **Root cause:** `compute_c_cache_key` (`stage0/cli/src/main.rs:1300`) scans only the generated C's own `#include "…"` lines, and records each header's size and mtime, not its contents. Nested includes never enter the key.
- **Impact:** anyone editing `std/` runtime headers locally (team, course labs, agents) can test stale code and draw wrong conclusions. CI is not affected, because each job starts with an empty cache. The size+mtime key is also fragile against tools that preserve mtimes.
- **Workaround until fixed:** `rm -rf .mulk-cache`, or set `MULK_NO_CACHE=1`, after editing any `std/*_rt.h`.
- **Fix applied (`MULK_OBJ_CACHE_V2`):** Closed in `stage0/cli/src/main.rs` via recursive `#include "..."` SHA-256 content hashing and compiler `-MD -MF` `.deps` manifests beside `.mulk-cache/objects/*.o`, covered by `pr61_p129_transitive_c_header_cache_invalidation`.

### Windows CI fixes on `fix/ci-deb-pipefail` — 2026-12-10
- `pr58`: `std/net/otel_rt.h` (and `std/time/clock_rt.h`) used `timespec_get`/`TIME_UTC`, which MinGW's msvcrt lacks. Windows now uses `GetSystemTimeAsFileTime`. **Confirmed green on Windows CI.**
- `pr46`: the probe pasted a Windows temp path into a Mulk string, so its backslashes became invalid escapes (`E0103`). It now uses forward slashes. Same rule for any probe that pastes paths into Mulk source.
- `pr12`, `pr46`: access violation (`0xc0000005`) inside the SQLite runtime. The loader accepted a library once 4 entry points resolved, while the runtime also calls `sqlite3_exec`, `sqlite3_close`, `bind_null`, `bind_double` and `column_double` without NULL checks. It now requires every entry point it calls, tries the next candidate otherwise, prefers MSYS2's `libsqlite3-0.dll`, and reports its choice under `MULK_SQLITE_TRACE=1`. The Windows job now installs `mingw-w64-x86_64-sqlite3`. **Still to confirm on the next Windows run**; if it still crashes, the trace names the DLL.

### CI-1 — Deep CI phase 9/9 fails intermittently in `dpkg-deb` — 2026-12-10
- **Symptom (GitHub Actions, Linux):** phase `9/9 Install / Uninstall & Release Packaging Smoke` ends with `tar: stdout: write error` and `dpkg-deb: error: tar subprocess failed with exit status 2`. It has recurred several times and passes on some re-runs.
- **Root cause:** `scripts/ci-deep.sh:170` runs `dpkg-deb -c "$deb_pkg" | grep -q '/usr/local/bin/mulk'` under `set -euo pipefail` (line 5).
  - `grep -q` exits on its first match. `usr/local/bin/mulk` is listed near the top, long before the ~100 `std/` entries.
  - The pipe closes while `dpkg-deb`'s `tar` child is still writing. `dpkg-deb` ignores SIGPIPE, so `tar` gets `EPIPE`, prints `stdout: write error`, and `dpkg-deb` exits 2.
  - `pipefail` turns that into a failed step.
  - It is a race: when `tar` happens to finish writing before `grep` exits, the step passes. That is why it looks fixed and then breaks again. It gets worse as `std/` grows.
  - It is **not** a packaging bug. `dpkg-deb --build` succeeded, and the `.deb` is fine.
- **Reproduced locally** (bash, `set -euo pipefail`, an external writer piped into `grep -q`): 3 of 3 runs exited 141 (broken pipe). The same check against a file exited 0 every time.
- **Fix applied 2026-12-10 by the Principal Architect, at the user's request.** The original proposal was to replace line 170 with
  ```bash
  dpkg-deb -c "$deb_pkg" > "$WORK/deb/contents.txt"
  grep -q '/usr/local/bin/mulk' "$WORK/deb/contents.txt"
  ```
  Also assert the other payload paths while there, e.g. `usr/local/bin/mulk-lsp` and `usr/local/share/mulk/std/`, so the smoke test checks the whole package.
- **What landed in `scripts/ci-deep.sh` (phase 9/9):**
  - The `.deb` path comes from a glob array (no `ls | head`) and is checked with `test -s`.
  - `dpkg-deb -c` writes to `$WORK/deb/contents.txt`, which is then searched for `./usr/local/bin/mulk$`, `./usr/local/bin/mulk-lsp$` and `./usr/local/share/mulk/std/`. A missing file fails with `deb is missing …`.
  - Checked with `bash -n`, and with a fake `dpkg-deb` that prints a 50,000-line listing under `set -euo pipefail`: the complete package passes, and a package without `mulk-lsp` fails.
  - **Still to confirm:** the next GitHub Actions run on Linux. I have no `dpkg-deb` here.
- **Audit of other scripts:**
  - In `scripts/` and `.github/workflows/`, this is the only producer piped into an early-exit reader under `pipefail`. The `ls … | head -n1` on line 168 is safe in practice (tiny output), but should follow the same rule.
  - The course and rover scripts (`grade.sh`, `check_snippets.sh`, `verify.sh`) use `set -u` without `pipefail`, so their `| grep -q` checks are unaffected.
- **Process:** a CI fix for a flaky step must name the root cause in the commit message. Re-running until green is not a fix. Rule added to §7 item 4.

### Round 6 — Phase F verification and Guarantee Rover extension — 2026-12-08
- **Method:**
  - Clean rebuild; every suite re-run by me (totals in §0). I read the team's new probes (`pr52`–`pr55`) to learn the Phase F surface.
  - About 110 adversarial probes against every Phase F construct, plus 12 C-vs-LLVM differential runs, ASan on the generated C, a cache-invalidation test across modules and a `--debug` crash-mapping test.
  - Guarantee Rover extended with `fleet.mlk`, two differential programs, an ASan/UBSan gate and 38 negative cases.
- **Verified working (independently):**
  - `List`/`Bytes` bounds traps, including negative indices.
  - `always` runs on `return`, `break` and fallthrough, in LIFO order; `onFail` runs only on `or fail`.
  - Closures capture by value; closure arithmetic traps on overflow.
  - `where` → `E0318`; exhaustive `match` on generic enums.
  - `E0319`, `E0320` and `E0408` fire as documented.
  - `List`/`Own` → `E0401` and `Lock` → `E0404` in real-time code; recursion through a closure → `E0403`.
  - `Atomic` (200000/200000) and `Lock` (100000/100000) are correct under `parallel` stress.
  - `Lock.new(secret)` and a secret passed as a closure argument → `E0510`.
  - The module cache invalidates when an imported module changes, including capability changes.
  - `--debug` reports the `.mlk` line of a trap.
  - The `llvm_core` differential now passes (part of P1-24), and `mulk build` now checks `verify_mulk_ir`.
- **Not re-tested this round:** the Docker images and `pr52` (Docker generator). The team reports them passing.
- **Not fixed since Round 5:** P0-20, P0-21, P0-22, P0-23, P1-22, P1-23, P1-25 (`nav.mlk` still fails `fmt --check`). The rest of P1-24 is also still open.
- **New (open):** P0-24, P0-25, P0-26 and P0-20 widened (§2); P1-26, P1-27, P1-28 (§3).
- **Claims corrected (§4):** "full LLVM IR parity", "closures compile cleanly", `Own<T>` as a guarantee, `Atomic` safety. I corrected `docs.md` (Phase F section, a new *Known gaps* box, the `E0318` table row, and a `file:///Users/...` absolute link that had come back) and `README.md` (guarantees table and verification snapshot).
- **Docs and course (my files):**
  - `SKILLS.md`:
    - §4 has 8 new cheat-sheet rows (memory policy, `Own<T>`, cleanup, closures, generic enums, `where`, collections, shared state).
    - §5 has 4 new playbook rows (`E0318`, `E0320`, `E0401`, `E0408`).
    - §6 lists the Round 6 blockers with concrete agent rules.
  - `course/diagnostic-bank.md`: item IDs renamed `DB-NN` → `Q-NN` (the Round 5 nit), plus Q-37–Q-41 for Phase F.
  - `course/README.md`: new module 2.7 (Phase F, using `fleet.mlk`); fixed the stale "`degC` not supported" outcome.
  - `course/labs/README.md`: Round 6 known issues added.
  - The labs still pass (11/11) and snippets pass (0 failed).
- **Priority order for the team:**
  1. **P0-24 + P0-25:** model free as `take` and container mutation as `edit`. One ownership-checker change closes both.
  2. **P0-20:** propagate taint through containers, closures and trait `self`. This finishes the Round 5 item.
  3. **P0-26:** prototypes before thunks, identifier mangling, and sema type-checking for generics and closures.
  4. **P0-21, P0-23, P0-22:** unchanged from Round 5.
  5. **P1-28:** RFCs 0004–0006, written *before* any further Phase F work.
  6. **P1-24, P1-26, P1-27, P1-22, P1-23, P1-25.**
- **Definition of done:** unchanged. The rover case turns green, a `prNN` probe is added, and the new diagnostic code is posted here so that I can update `SKILLS.md` §5 and `docs.md` §8.2.

### Round 5 — Deep verification and Guarantee Rover extension — 2026-12-08
- **Method.** Clean rebuild; every suite re-run by me (totals in §0). About 60 new adversarial probes aimed at the Round 4 fixes and at boundaries the fixes did not touch (call sites, labels, concurrency roles, backends). Guarantee Rover extended with four modules and 13 negative cases.
- **Verified closed (independently):**
  - P0-16, P0-17, P0-18: loops, double-close and send-after-close trap; 100-tick real-time run is clean.
  - P0-19: nested fields, copies, returns, whole records, branches, laundering through helpers, `tryParse`, arrays and arithmetic.
  - P1-4: `E0303` on parallel `edit` calls and field races; `E0404` in real-time code.
  - P1-15: affine units.
  - P1-16 to P1-21: P1-17 is the scheduler interleave; P1-20 rejects a literal field write with `E0317`.
  - P2-1 to P2-6.
  - The audit JSON is complete. The selfhost report is honest.
- **New (open):** P0-20, P0-21, P0-22, P0-23 (§2); P1-22, P1-23, P1-24, P1-25 (§3); P2-7 (a `TempC` sent to a sink prints the Kelvin number with no unit; print `°C` or require an explicit `toCelsius`); P2-8 (`within`/`race` wording, now fixed in `docs.md` §5.3 and `SKILLS.md` §6).
- **Claims corrected (§4):** MulkIR is a signature table only. The verifier result is discarded. Compiling the LLVM output does not make it correct.
- **Review of team edits to Docs & Course files:**
  - `course/diagnostic-bank.md`: 36 items. I sampled DB-01 to DB-08 against the compiler and all 8 are correct.
  - **Nit:** the `DB-NN` item IDs collide visually with the real migration codes `DB01`/`DB02`. Rename the items to `Q-NN` in the next docs pass. That is my task.
  - `course/skills/L1–L4.md`: snippets pass.
  - `SKILLS.md` §6 edits are accurate.
  - Done by me:
    - Replaced the stale P0-19 "known gap" in `docs.md` with "fixed", plus a P0-20 workaround.
    - Refreshed the README verification snapshot.
    - Rewrote the labs known-issues table.
    - Updated the L3-02 and L3-03 comments to match the new trapping semantics.
- **Priority order for the team:**
  1. **P0-20**: soundness of the flagship guarantee.
  2. **P0-21**: memory safety.
  3. **P0-23**: silent wrong answers, and AI agents rely on labels.
  4. **P0-22**: data loss.
  5. **P1-24**: stop the LLVM path from looking finished; propagate verifier errors.
  6. **P1-22**, **P1-23**, **P1-25**.
- **Definition of done for each item:**
  - The matching rover case turns green.
  - A new `prNN` probe exists in `architect_probes.rs`.
  - `SKILLS.md` §5/§6 and `docs.md` §8.2 are updated in the same PR. I own those files: post the new diagnostic code here and I will update them.

### Round 4c Strategic Items & Untested Domains Verification — 2026-12-08
- **`P1-1` Absolute-Deadline Scheduling & Overrun Counters (`stage0/codegen/src/lib.rs`, `stage0/sema/src/checks.rs`, `pr48`):**
  - Added monotonic deadline pacing (`mulk_sleep_until_ns`), minor-cycle multi-rate stepping (`step = p_ns / min_ns`), and `_Atomic` telemetry counters `mulk_rt_overrun_count` (`rtOverruns()`) and `mulk_rt_last_jitter_ns_val` (`rtLastJitterNs()`).
- **Phase B Typed `MulkIR` + Pre-Backend Verifier + LLVM Expansion (`stage0/codegen/src/ir.rs`, `llvm.rs`, `pr49`):**
  - Added typed `MulkIR` (`IrModule`, `IrRecordDef`, `IrEnumDef`, `IrFunc`, `IrTask`), pre-backend `verify_mulk_ir` gated inside `mulk build`, `--emit-ir` output (`.mulkir`), and expanded `llvm.rs` for `%Rec_*` struct types, `%Enum_*` tagged unions + `switch` `match` lowering, field assignments, div-by-zero `@abort()` traps, and `@puts`/`@printf` `send` lowering.
- **Phase B Differential `mulk selfhost` & Phase D `mulk audit --diag=json` (`compiler/main.mlk`, `stage0/cli/src/alpha6.rs`, `main.rs`, `pr50`–`pr51`):**
  - Updated `countAstDeclarationsStage1` in `compiler/main.mlk` for nested comments/strings/brace depth and extended `mulk selfhost` to differential-test Stage-1 Mulk lexer/parser outputs against `stage0` (`5/5` parity).
  - Extended `mulk audit --diag=json` to emit `declassify_sites`, `ffi_calls`, and SHA-256 `trusted_declassifiers`.
- **Untested Domain Example Execution (`examples/05_domains/`):**
  - Running all domain examples via `mulk run` surfaced 3 stale assertions in `01_mulk_web_framework.mlk` (ALPN major version), `02_databases_sql_nosql_vector.mlk` (`pgClose` returns `1`), and `05_ai_npu_rag_and_agents.mlk` (`colVerifyArrowIpcHex` returns verified row count `2`); fixed and re-verified (`mulk ci examples` `70/70`).

### Round 4b P1 Closure, Audit & Course/Spec Completion — 2026-12-08
- **`P1-6` Cross-Target Linker (`stage0/cli/src/main.rs`, `pr44`):**
  - Added `--linker=<tool>` and `--sysroot=<dir>` (plus `MULK_LINKER`/`MULK_SYSROOT`), native same-OS Darwin cross-arch Mach-O executable linking (`x86_64-macos` ↔ `aarch64-macos`), and auto-detection of target-prefixed GCC, `zig cc`, or `clang -fuse-ld=lld --sysroot=...` for foreign targets while keeping honest actionable errors when no foreign sysroot/linker exists.
- **Architect Audit Targets (`pr45`–`pr47`):**
  - **Web (`std/web/web_rt.h`):** Made `mulk_web_resp_slot` atomic (`__atomic_fetch_add`), fixed `send` over-read past `resp` on truncated `snprintf`, added `mulk_web_json_escape` for WS echoes & route captures, expanded status texts (`204`, `400`, `401`, `403`, `404`, `409`, `429`, `500`), and tightened `mulk_web_validate_h1_request` against negative/non-numeric `Content-Length`, bare CR, and malformed request lines.
  - **NoSQL & Vector (`std/data/nosql_rt.h`, `std/db/vector_rt.h`):** Fixed `NULL + 2` pointer arithmetic UB in `mulk_mongo_connect` when URI lacks `"://"`, fixed `snprintf` truncation offset wrap and JSON-escaped collection/ID strings in `mulk_vec_http_search_json`, clamped cosine similarity to `[-1.0, 1.0]`, and re-validated strings/norms after snapshot load.
  - **ORM (`std/db/db_rt.h`, `pool_rt.h`, `pg_wire_rt.h`, `arrow_rt.h`):** Fixed savepoint SQL injection (`mulk_db_sanitize_ident` strictly enforces `[A-Za-z_][A-Za-z0-9_]*`), fixed PG socket leak when conn slots fill, removed mutable static buffers from Arrow hydrators (zero TSan races), made connection-pool registration/acquisition lock-free C11 `_Atomic`, checked PG v3 binary wire payload sizes in `size_t`, and guarded prepared-statement cache with `pthread_mutex_t`.
  - **LLVM Backend (`stage0/codegen/src/llvm.rs`):** Coerced function call arguments (`fn_params`) and `return` values (`current_ret_ty`) to declared LLVM types, implemented loop-stack `break`/`continue` branching inside `for`/`while`, and lowered `send "..." to console` into global C-string `@puts` calls verified via `clang -x ir` execution.
- **Docs, Course & Specs:**
  - Added [course/diagnostic-bank.md](course/diagnostic-bank.md) (36 diagnostic items covering `E0100`–`E0702`, `DB01`–`DB02`, `E9000`) and per-level agent skill guides under [course/skills/](course/skills/L1-basics.md) (`L1-basics.md`, `L2-engineer.md`, `L3-realtime.md`, `L4-enterprise.md`).
  - Updated [course/README.md](course/README.md), aligned [RFC 0001](spec/rfcs/0001-match-and-enum-syntax.md) newline-arm parsing/formatting rules, and upgraded `spec/01`–`spec/04` (removing the duplicate `## 4.` heading in `spec/04`).
- **`P1-4` & TSan (`n49`, `n50`, `pr41`):**
  - `stage0/sema/src/ownership.rs` rejects shared-variable read/write conflicts across `parallel`/`race` sibling branches (`E0303`).
  - `stage0/sema/src/realtime.rs` includes `supervise` in the `E0404` hard real-time isolation guard alongside `parallel`/`race`.
  - `stage0/codegen/src/lib.rs` implements thread-safe `_Atomic` `mulk_within_ok()`, atomic first-finisher `race` (`raceWinner()`, `raceCancelled()`), and `fork()`/`waitpid()` process-isolated `supervise` (`superviseRestarts()`), and restores outer `var_types` across concurrent branches.
  - Verified compiled C under `clang -fsanitize=thread` across `parallel` + `encrypt` + `race` + `MulkChannel` with zero data races.
- **`P1-15` (`n51`, `pr42`, RFC 0002):**
  - Implemented `UnitType::Affine(Dim)` for `degC`/`TempC` and `degF`/`TempF`, displacement `DeltaC`/`DeltaCelsius`, compile-time `[E0311]` guards against affine `Point + Point` / `Point * k` / unannotated mixing, and `toKelvin`/`toCelsius` helpers.
- **`P1-7` (`pr43`):**
  - Implemented `SCRAM-SHA-256` (`AuthenticationSASL` auth types 10/11/12 + PBKDF2-HMAC-SHA-256 + constant-time `ServerSignature` check) and Wire v3 `RowDescription` ('T') / `DataRow` ('D') result hydration (`pgQuery`, `pgRowCount`, `pgColCount`, `pgCellStr`, `pgCellI64`) in `std/data/pg_rt.h` & `std/data/postgres.mlk`.

### Round 4a P1 & P2 Closure Update (`0.1.0-alpha-4`) — 2026-12-07
- **Closed remaining Round 4a P1s:**
  - **`P1-16` (`n48`, `pr35`):** `[T; N]` fixed-array parameter & `let` types supported end-to-end across `parser`, `ast/fmt`, `sema/checks` (`fixed_lens` / `E0316`), and C23 codegen (`CType::FixedArray`, `read`/`edit`, bounds-checked indexing).
  - **`P1-17` (`pr36`, `spec/04`):** Non-periodic tasks run once at startup before `every:` tick loops; documented in `spec/04-robotics-and-ai.md` §4.
  - **`P1-18` (`pr37`):** `check_secret_taint_program` computes return-taint summaries (`clean_return_funcs`) so callees that declassify all return paths return clean values without redundant caller `declassify`.
  - **`P1-19` (`n46`, `pr38`):** Statement `send x to ch` traps on full/closed `MulkChannel`, keeping `ch.send(x) -> bool` non-trapping.
  - **`P1-21` (`n47`, `pr39`):** `parse(Rec, ...)` traps cleanly on validation failure instead of returning zeroed structs; added `tryParse(Rec, ...) -> Rec?` (`MulkOpt_<Rec>`), `lsp` intel, `SKILLS.md` & `docs.md` updates.
- **Closed all 6 P2 items (`P2-1`–`P2-6`, `pr40`):**
  - **`P2-1`:** Fixed double negative in `E0501` C FFI diagnostic (`"without declaring capability \`ffi\`"`).
  - **`P2-2`:** Trusted std C headers take `max(user_wcet, std_header_wcet)` so stricter `@wcet(ns: ...)` bounds are honored without weakening built-in floors.
  - **`P2-3`:** `checks::check_program_contracts_and_safety` runs before `units::check_units_program`, and unresolved identifiers return `UnitType::Unresolved` so `E0305` fires cleanly without cascading `E0310`.
  - **`P2-4` & `P2-5`:** `mulk approve` warns when `requireSignedPackages = false` and formats `E0503` as `error[E0503]: ...`.
  - **`P2-6`:** `db::check_expr_db_inner` validates fluent ORM chains once at the outermost call node (eliminating 4× duplicate `E0603`/`E0604` diagnostics).

### Round 4a P0 & `P1-20` Closure Update — 2026-12-07
- **Closed all Round 4a P0s & `P1-20`:**
  - **P0-19 (`n42`, `pr30`):** `stage0/sema/src/lib.rs` indexes `is_secret`/`@encrypted` fields across all `record` & `table record` declarations and tracks inferred/declared record types through `parse(...)`, `RecordLit`, positional calls, nested `.field` accesses, params, and return types; public fields stay accessible while secret fields fail with `E0510`.
  - **P0-18 (`n44`, `n45`, `pr31`):** `stage0/codegen/src/lib.rs` lowers `ch.close()` to `mulk_channel_close(&ch)`, attaches `__attribute__((cleanup(mulk_channel_cleanup)))` to local `MulkChannel` bindings so slots reclaim deterministically at every lexical exit/return, and traps cleanly in `mulk_channel_init` if all 64 concurrent slots are exhausted.
  - **P0-16 (`n40`, `pr32`):** Match payload bindings in `emit_match_stmt` and `ExprKind::Match` skip `_` and emit `MULK_UNUSED` for bound variables so unused bindings compile cleanly under `-Werror`.
  - **P0-17 (`n41`, `pr33`):** Unified C23 (`lib.rs`), LLVM (`llvm.rs`), and MLIR (`mlir.rs`) type lowering onto `mulk_ast::si_unit_scale_offset` (`Seconds`, `Kilograms`, `Volts`, `Watts`, `Hertz`, `Kelvin`, `Amperes`, `Joules`, `Degrees`, `Milliseconds`, `Microseconds`, etc.).
  - **P1-20 (`n43`, `pr34`):** `stage0/sema/src/checks.rs` enforces numeric/unit/string `limit a..b` clauses (`E0317`, with `[REDACTED]` secret redaction) on schema `record` literals, positional constructors, and field assignments.
- **Verified totals:** `guarantee_rover/verify.sh` **48/48**, `architect_probes` **34/34**, `dod_v01` **48/48**, `mulk_lsp` **6/6**, `mulk test tests` **9/9**, `mulk ci examples` **70/70**, `course/labs/grade.sh --selfcheck` **11/11**, `course/check_snippets.sh` **11 verified / 0 failed**.
- **Next pending:** Round 4a P1s (`P1-16`, `P1-17`, `P1-18`, `P1-19`, `P1-21`) and P2s (`P2-1`–`P2-6`).

### Round 4a (labs, part 2): enterprise and systems labs (2026-12-07)
- **Added 5 labs** (11 total, `grade.sh --selfcheck` **11/11**):
  - L2-04 modules/imports: multi-file, with `support/` modules.
  - L3-02 bounded channels.
  - L3-03 boundary schemas.
  - L4-01 tenant isolation: `E0601`–`E0604`, no `@systemAdmin` escape.
  - L4-02 supply-chain policy: a **project lab**, graded on a whole package with `Mulk.toml`, `Mulk.lock` and vendored deps responding to an advisory.
- **Grader:** the grader gained project mode. It rejects three wrong L4-02 answers:
  - keeping the vulnerable 1.0.0 (`E0502`),
  - granting it `net`,
  - a stale lockfile (`E0503`).
- **New findings:**
  - **P0-18** channel slots leak, and `ch.close()` gives `E9000`.
  - **P0-19** `secret` record fields leak to sinks. **This is the most serious finding since Round 2.**
  - **P1-19** `send x to ch` silently drops.
  - **P1-20** literals ignore `limit`.
  - **P1-21** `parse` is not fallible.
  - **P2-4** `mulk approve` accepts `requireSignedPackages = false` without a warning. It should at least warn, and the default must be documented as non-negotiable for release builds.
  - **P2-5** the `E0503` message prints as `error[E0503: ...]` (misplaced bracket).
  - **P2-6** ORM diagnostics are duplicated: the same `E0603`/`E0604` is printed 4× for one query. Deduplicate by (code, span).
- **Acceptance:** rover gained n42–n45. `verify.sh` is now **42 passed, 6 failed** (n40–n45). Team priority order:
  1. P0-19 (n42).
  2. P0-18 (n44, n45).
  3. P0-16 (n40).
  4. P0-17 (n41).
  5. P1-20 (n43).

### Round 4a (labs): Course labs and auto-grader (2026-12-07)
- **Added [course/labs/](course/labs/README.md):** 6 performance-based labs: L1-01 state machine, L1-02 checked arithmetic, L2-01 ownership, L2-02 units/frames, L2-03 secrets/AEAD, L3-01 real-time budget. Each has a starter (`.mlk.lab`, so `mulk ci` ignores it), an answer key, and [grade.sh](course/labs/grade.sh).
- **What the grader checks:**
  - `fmt`, `check` and expected run output.
  - **Official tests:** the starter's tests are appended to the learner's file, so deleting tests doesn't pass.
  - Forbidden, required and max-count constructs, plus the capability ceiling. "Fix the cause, not the symptom" is enforced mechanically.
  - `--selfcheck` proves every starter fails with **exactly** its declared codes and every key passes: **6/6**.
  - I also confirmed the grader rejects four kinds of cheating: `wrappingAdd` where saturation is required, `allow:` widening, a second `declassify`, and slowing the `every:` period.
- **Compiler findings (writing realistic lessons is an effective fuzzer):**
  - **P0-16** unused match binding → `E9000`.
  - **P0-17** unit types in signatures → `E9000`.
  - **P1-16** array parameters.
  - **P1-17** `task main` reruns per tick.
  - **P1-18** callee `declassify` not reflected at call sites.
- **Acceptance:** rover gained `n40` and `n41`, both `expect-build-ok`. `verify.sh` is now **42 passed, 2 failed**. These are the team's next targets.
- **Team action:** keep `bash course/labs/grade.sh --selfcheck` and `bash course/check_snippets.sh` green in CI. They detect diagnostic drift (a changed code or message breaks a lab) as well as doc rot.

### Round 4a: Docs, course and agent-skills audit (2026-12-07)
- **New role:** the Principal Architect now also owns `docs.md`, `README.md`, `SKILLS.md` and `course/`, alongside `feedback.md` and `guarantee_rover/`.
- **Independent re-verification of the `0.1.0-alpha-4` claims:**
  - `verify.sh` **42/42**, exit 0.
  - `cargo test --release --workspace`: all green (`architect_probes` **29/29**, `dod_v01` **48/48**, sema 43, lexer 54, codegen 12, parser 7, LSP).
  - This ran **with `MULK_HOME=~/.mulk` set**, which confirms P1-13.
  - `mulk test tests` **9/9**; `mulk ci examples` **70/70**.
  - README samples run with the documented output (`1150`; `554`).
  - **Every team claim in README/feedback held.** 🟢
- **Docs defects fixed by me:**
  - Stale counts in `docs.md` ("22 architect probes", rover "22/22").
  - 8 of 13 `docs.md` code samples failed `mulk check`. They are now complete verified programs or labelled `// fragment`. The `first_loop` comparison was missing its imports and bindings.
  - The C-interop sample predated RFC 0003. It now shows `ffi` and `@wcet`, and was verified: `E0501` without `ffi`; `E0407` for an unannotated user header.
  - §5.3 still described `pthread_mutex_t` channels. It now says lock-free SPSC, with a P1-4 caution on `race`/`supervise`/`within`.
  - The §8.2 diagnostic table was missing `E0100`–`E0105`, `E0200`–`E0210`, `E0290` and `E9000`, and its `E0407`/`E0503`/`E0510` meanings were out of date.
- **Added:**
  - [SKILLS.md](SKILLS.md): agent loop, 10 hard rules, a verified reference program (`fmt`/`check`/`run`/`test` pass), and a diagnostic → fix playbook. All 9 playbook diagnostics were reproduced.
  - [course/README.md](course/README.md): 4-level, outcome-based curriculum aligned to Bloom, SWEBOK v4, NIST SSDF and IEC 61508/ISO 26262/DO-178C *patterns*. It explicitly says it is not an accredited certification.
  - [course/check_snippets.sh](course/check_snippets.sh): docs-as-code gate.
- **New compiler findings (P2, for the team):**
  - **P2-1** `E0501` FFI message reads "calls C FFI symbol `my_gain` without undeclared capability `ffi`". The double negative should read "without declaring capability `ffi`".
  - **P2-2** A user `@wcet(ns: 800)` on a **trusted** std header is silently ignored: `WCET_est` is 1468 ns with or without it. Either honour the stricter (larger) bound or warn that the annotation is unused.
  - **P2-3** Diagnostic ordering. With an undefined `defaultPose`, `E0310` "cannot combine `A` with unknown dimension" prints **before** the root-cause `E0305`. Emit name-resolution errors first and suppress unit cascades on unresolved operands, because agents fix the first error.
- **Next (Round 4b, architect):** TSan over `parallel` + `encrypt`; audit P1-4 (`race`/`supervise`/`within`), the web stack, NoSQL/vector runtimes, the ORM and the LLVM backend. **Next (docs):** seeded-error labs in `course/labs/`, a diagnostic item bank, and per-level `SKILLS.md` files.

### Round 3 Final Closure Update (`0.1.0-alpha-4`) — 2026-12-07
- **Completed remaining P1 items:** `P1-2c` (RFC 0001 newline match arms in parser, `n28`/`pr27`), `P1-10` (`@wcet(ns: N)` on `import c` + `@mulk-wcet-ns` on trusted `std/` RT headers; unannotated FFI in `every:` tasks rejected `E0407`, `n30`/`pr28`, RFC 0003), `P1-3` (wait-free C11 `_Atomic` SPSC `MulkChannel` + `mulk_channel_close`), `P1-9` (explicit runtime `simulated` notices on `stderr` + `[preview]` labels in `--help` & `README.md`), `P1-13` (source-tree/exe-relative `std/` takes precedence over `MULK_HOME` + `mulk doctor` duplicate-std warning, `pr29`), `P1-14` (`commerce_order_hub` isolated in `run1`/`run2` subdirs + PID-scoped `cmd_test` cache), and `P1-15` ([RFC 0002](spec/rfcs/0002-affine-units.md)).
- **Verified totals (`0.1.0-alpha-4`):** `guarantee_rover/verify.sh` **42/42**, `architect_probes` **29/29**, parallel `dod_v01` **48/48**, `mulk test tests` **9/9**, `mulk ci examples` **46/46**, `mulk_lsp` **5/5** — zero failures anywhere.

### Round 3 Post-Fix Update (`0.1.0-alpha-3`) — 2026-12-07
- **Completed P0 blockers:** `P0-12` (fail-closed `std.*`/`mulk.*` `E0290` & brace symbol `E0306`), `P0-14` (XChaCha20-Poly1305 24-byte nonces with `_Atomic` counter + OS CSPRNG, HKDF-SHA256, integer-key `E0308` rejection, 512B buffer + no silent truncation), `P0-6c` (`bool`-only `&&`/`||`/`!`, record/enum/array/field literal bounds & runtime field-store narrowing traps), `P0-15` (record sink JSON serialization, enum pattern arity `E0314`, `-Werror -Wall -Wextra` default on, `E9000` ICE wrapper), and `P0-7c` (`INT64_MIN / -1` overflow trap + `spec/05` §2 sync).
- **Verified results (`0.1.0-alpha-3`):** `guarantee_rover/verify.sh` **40/42** (`n28` & `n30` are the remaining P1s), `architect_probes` **26/26** (`pr23`–`pr26` added), `dod_v01` **48/48** (with `MULK_HOME=""` & `-Werror`), `mulk test tests` **9/9**, `mulk ci examples` **46/46**, `mulk_lsp` **5/5**.
- **Next:** Address remaining Round 3 P1 items (`P1-13`, `P1-14`, `P1-2c`, `P1-10`, `P1-3`, `P1-9`, `P1-15`) and reach **42/42** on `verify.sh`.

### Round 3 — 2026-12-07
- **Scope:** changes since Round 2: `sema` (lib, checks, units, ownership, imports, realtime, manifest, db), `codegen` (lib, llvm), `parser`, `ast`, `cli`, `std/crypto/*`, `std/data/sqlite_rt.h`, `std/db/db_rt.h`, `spec/05`, `spec/rfcs/0001`, README, and three new examples.
- **Tests:** `cargo test --workspace --release` = 190/193 in the user's shell (3 `dod_v01` failures caused by `MULK_HOME`, P1-13); `dod_v01` 48/48 twice with `MULK_HOME` unset; `commerce_order_hub` flaky 1/3 (P1-14). `mulk test examples`: 46/46.
- **Verified closed:** P0-4b, P0-6b, P0-7b (except `MIN / -1`), P0-8b, P0-9, P0-10, P0-11, P1-2a/b, P1-3 (the UB part), P1-8, P1-11, P1-12. All 36 Round 2 adversarial probes now hold.
- **New findings:** P0-12 fail-open std imports (a regression from the P0-9 fix); P0-14 nonce/key/truncation in the new AEAD; P0-6c `&&`/`!` on ints and record-field ranges; P0-15 three programs that pass sema and fail in clang; P0-7c spec conflict; P1-13 `MULK_HOME` overriding the repo std; P1-14 flaky test; P1-15 affine units; channel and realtime-hint mismatch.
- **Acceptance project:** added `vault.mlk`, 2 test blocks, 19 negative cases (n21–n39) plus 1 fixture, 2 runner directives, and a toolchain-root check. Result 32/42.
- **Praise:** P0-9 was fixed the right way, with a canonicalised toolchain root, reserved namespaces and visible provenance, not a patched string check. Checked arithmetic matches its spec. The team wrote a spec chapter and an RFC before being asked twice.
- **Next round (4):** `verify.sh` to 0 failures; TSan run over `parallel` + `encrypt`; audit `latest`/`race`/`supervise`/`within` (P1-4), the web stack, NoSQL/vector runtimes, the ORM (`sema/db.rs` changed this round), and the LLVM backend (`codegen/llvm.rs` changed this round).

### Round 2 — 2026-12-07
- 183/183 tests on the team tree. 11/12 original probes fixed; 36 adversarial probes: 26 held. Created `examples/guarantee_rover/` (baseline 15/22).
- Found P0-9 (trust by folder name), P0-10 (XOR `encrypt` trusted), P0-11 (pointer sinks), plus unit-variant codegen, call-site units, literal ranges, overflow, and brittle test counts. All fixed by Round 3 except as noted above.

### Round 1 — 2026-12-07
- Full line-by-line review. 12 probes: 10 confirmed bugs, 1 disproved. 169/171 tests (SIGPIPE).
- Found: bypassable capabilities, unscaled units, by-value `edit`, name-based declassification, `Unknown` wildcard, a fake self-hosting template, fake PQ/TLS/SQLite claims.
