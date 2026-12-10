# Mulk — Principal Architect Feedback

> Living review document. Owner: Principal Programming Language Architect.
> Audience: every Mulk contributor (human and AI agents).
> Rule: this file is the single channel for architectural direction. Each review round adds a dated entry to the **Review Log** at the bottom and updates the tables above it.
> Horizon: Mulk is meant to be used for 20–30 years. Every decision below is judged against that horizon, not against the next demo.

---

## 0. Current verdict (Round 6 — 2026-12-08)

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
| **P0-20** | **A secret passed to a non-`secret` parameter loses its taint.** `func show(t: Text) allow: [console] { send t to console }` called with `show(apiToken)` or `show(r.apiToken)` compiles and prints the secret | `n52` (binding), `n53` (record field); probes s07, s12 | Taint is a property of the **value**, not the parameter declaration. Either (a) reject passing a secret argument to a non-`secret` parameter with `E0510` (simplest and sound; recommended), or (b) make taint polymorphic and re-check the callee body per call. Option (b) needs a summary per (func, secret-arg-mask) in the existing fixpoint. Regression: `n52`, `n53` must reject with `E0510` |
| **P0-21** | **`[T; N]` length is not checked at call sites.** Passing a `[i64; 3]` to `windowSum(read xs: [i64; 8])` compiles; the callee reads 5 slots past the stack array (printed `8673608064`) | `n54`; probe a02 | Unify array types structurally in `checks.rs` (`fixed_lens` already exists for declarations). A length mismatch should be `E0316` (or `E0308`) at the call site. Also emit an ASan-friendly length assert in C for every `read`/`edit` array parameter as a second line of defence |
| **P0-22** | **The SPSC channel accepts multiple producers.** Two `parallel` branches that both `ch.send(...)` compile; in 2 of 200 runs 30 of 60 messages were lost, and TSan stays quiet because the ring uses atomics | `n55`; probe r08 | `ownership.rs` already rejects shared `edit` across `parallel` branches (`E0303`). Treat a channel's **sender role** as an exclusive `edit` capability, so two branches that send to the same channel are rejected with `E0303`. If MPSC is wanted later, give it a separate type (`MpscChannel`) with a CAS-based ring; don't widen `Channel` |
| **P0-23** | **Argument labels are parsed and then ignored.** `ratio(speed: 10, distanceMm: 1000)` with signature `ratio(distanceMm, speed)` binds positionally and returns `0`; a bogus label such as `f(nonsense: 1)` is accepted | `n56` (wrong order must reject or print `100`), `n57` (unknown label must reject); probe in Round 5 | In sema, when any argument has a label: every label must name a parameter (new code, e.g. `E0318 unknown argument label`), no duplicates, and either (a) reorder to declaration order before codegen, or (b) require declaration order (simpler; emit `E0318 labels out of order`). Recommend (b) for 0.1 and (a) behind an RFC. This matters for AI agents: an agent that writes labelled calls will believe they are checked |

> **Round 6 (2026-12-08):** P0-20 to P0-23 are all **still open**; none of their rover cases changed. Four new P0s come from Phase F. Each is locked in as failing rover cases.

| ID | Item | Repro (rover case) | Fix direction |
|---|---|---|---|
| **P0-24** | **Heap lifetimes are unchecked.** `Own.free(p)` then `p.val` reads freed memory (printed `4`, not `42`; ASan `heap-use-after-free`). `Own.free(p)` twice, or `free` in `always` plus an explicit free, lowers to two raw `free()` calls (ASan `attempting double-free`). Freeing in one `parallel` branch while reading in the other is accepted. `Text.asStr()` returns a borrow that dangles after `tb.free()` | `n65`, `n66`, `n68`, `n102` | Treat `Own.free(p)` (and `xs.free()`) as a **`take`** of `p`, so any later use is `E0301` "use of moved value", reusing the ownership checker that already exists. Apply the same rule inside `always` (a value freed in `always` must not be freed in the body). `Own<T>` must not be shared into `parallel` branches without `take`. `asStr()` must copy into the caller's arena, or return a `read`-borrow whose lifetime the checker ties to `tb` (`E0302` on free while borrowed). Add an ASan job to CI (the rover now has one) |
| **P0-25** | **Collections are not data-race free.** Two `parallel` branches calling `xs.add(i)` on one `List` compile; **20/20** stress runs crash (exit 133/134). `E0303` already rejects plain `var` writes in two branches (`n100`), but method calls on a collection are not treated as writes | `n67` | Classify every mutating container method (`add`, `set`, `pop`, `remove`, `clear`, `free`, `addByte`, …) as an `edit` of the receiver in `ownership.rs`, so two branches mutating one container → `E0303`. Read-only methods are `read`. If shared mutation is wanted, require `Lock<List<T>>` |
| **P0-26** | **Never fail inside clang, regressed.** 10 distinct triggers that pass sema and end in `E9000`. Valid programs: closure call inside an expression (`f(x) + 1`, `n83`); closure calling any user function (`n84`); `fn`-typed record field (`n85`); trait method that does not read `self` (`-Werror` unused parameter, `n86`); identifiers that are C keywords or libc names (`int`, `double`, `div`, pre-existing, `n101`). Invalid programs that need a Mulk diagnostic: `<` on unbounded `T` with records (`n78`), `lt(1, 2.5)` binding `T` twice (`n79`), wrong generic-enum payload (`n80`), closure arity/type mismatch (`n81`, `n82`) | `n78`–`n86`, `n101` | (1) Lower closure calls through one helper in every expression position, not only `let`/`return`. (2) Emit all function prototypes before closure thunks. (3) Mark `self` `MULK_UNUSED`. (4) Mangle **every** user identifier (`mulk_u_<name>`) in C and LLVM. (5) Add sema type-checking for closure signatures, generic unification (one `T` per call), generic-enum payloads, and operators on `T` without `Order`/`Eq`. Add a CI fuzz step: random small programs that pass `mulk check` must build with `-Werror` |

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
| **P1-22** | **`limit` is not enforced on computed values** | 🔴 **Open (Round 5, `n58`)**: `r.rateHz = base * 10` stores `5000` into `rateHz: i64 limit 1..2000`. Literals are checked (`E0317`, P1-20); runtime values are not. Fix: emit a runtime range trap on every store into a `limit`ed field (and on record construction from non-literals), like the narrowing traps for `i32` |
| **P1-23** | **A channel returned from a function is freed at callee exit** | 🔴 **Open (Round 5, `n59`)**: `func make() -> Channel<i64> { var ch = channel(4) ... return ch }` compiles; the cleanup attribute frees the slot when `make` returns, so the caller's `tryRecv` silently yields `-1`. Fix: either reject returning/moving a `Channel` out of its scope (`E0302`-style, recommended for now) or transfer ownership (`take`) and suppress the callee cleanup |
| **P1-24** | **LLVM backend miscompiles; MulkIR verifier is ignored** | 🔴 **Open (Round 5, rover `llvm-differential`)**: `differential/llvm_core.mlk` prints `2 / 3.750 / 509 / 45` via C and `0 / 0.000 / 509 / 45` via `--emit-llvm` (`edit` record params passed by value; sealed radio send missing; no `[console]` prefix). `--emit-ir` emits a 15-line signature table (no bodies), and `llvm.rs:84` does `let _ = verify_mulk_ir(...)`. Fix: propagate verifier errors as `E9000`, label `--emit-llvm` **experimental** in `--help`, and make the rover differential a CI gate before claiming parity |
| **P1-25** | **`mulk fmt` drops enum payload field names** | 🔴 **Open (Round 5)**: `enum Cmd { drive(speed: f64) }` is printed as `drive(f64)`, so `examples/guarantee_rover/nav.mlk` now fails `mulk fmt --check`. A formatter that changes meaning (or loses information) breaks principle 7. Fix in the AST formatter, and add a round-trip test (`parse ∘ fmt ∘ parse` equal) over every file in `examples/` |
| **P1-26** | **Silent narrowing and wrap in Phase F built-ins** | 🔴 **Open (Round 6, `n76`, `n77`)**: `Bytes.addByte(300)` stores `44`; `Atomic<i64>.add(1)` at `INT64_MAX` wraps to `INT64_MIN`. `spec/05` says arithmetic traps unless explicitly `wrapping*`. Fix: range-check `addByte` (literal → `E0308`, runtime → trap); make `Atomic.add` checked (CAS loop with overflow test) and add `Atomic.wrappingAdd` for the explicit case |
| **P1-27** | **Capabilities launder through closures** | 🔴 **Open (Round 6, `n87`)**: `func pureApply(f: fn(i64) -> i64, x: i64) -> i64 allow: []` can call a closure that sends to `console`. The caller holds the capability, but `allow: []` no longer means "this function performs no I/O", which audits, real-time analysis and AI agents rely on. Fix: give function types an effect row (`fn(i64) -> i64 allow: [console]`), check closure literals against it, and require the callee's `allow:` to include the parameter's effects. RFC required |
| **P1-28** | **No spec or RFC for Phase F** | 🔴 **Open (Round 6)**: `memory:` policies, `Own<T>`, `always`/`onFail` ordering, closure capture semantics (by value, verified), generics/`where`, container APIs and sync primitives exist only in `docs.md` prose and probes. Principle 7 requires an RFC with migration story; principle 9 needs a spec the compiler can be held to. Fix: RFC 0004 (memory and ownership of heap values, covering P0-24), RFC 0005 (closures, function types and effects, covering P1-27), RFC 0006 (containers and concurrency, covering P0-25) |
| **P1-29** | **Object cache ignores indirectly included headers** | 🔴 **Open (2026-12-10, Review Log "P1-29")**: `compute_c_cache_key` (`stage0/cli/src/main.rs:1300`) keys `.mulk-cache/objects/*.o` on the generated C plus the size and mtime of each `#include "…"` line *written in that C file*. Headers those headers include (for example `std/data/sqlite_rt.h` → `std/db/sqlite_driver_rt.h`) are not part of the key, so editing them leaves `mulk build` and `mulk run` linking a stale object until `.mulk-cache` is deleted. A std runtime fix can look "not working" locally while CI (clean cache) is fine. Fix: key on the full transitive header set, preferably from the compiler's own dependency output (`clang -MD -MF`) recorded beside the object, and hash header *contents* rather than size+mtime. Add a probe: build, edit a transitively included header, rebuild, assert the new behaviour |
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

## Review Log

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
- **Fix requested from the compiler team:** see the P1-29 row in §3.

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
