# Mulk — Principal Architect Feedback

> Living review document. Owner: Principal Programming Language Architect.
> Audience: every Mulk contributor (human and AI agents).
> Rule: this file is the single channel for architectural direction. Each review round adds a dated entry to the **Review Log** at the bottom and updates the tables above it.
> Horizon: Mulk is meant to be used for 20–30 years. Every decision below is judged against that horizon, not against the next demo.

---

## 0. Current verdict (Round 3 — 2026-12-07)

**Headline: Phase A is nearly done.** Every Round 2 P0 is closed and independently verified, including P0-9 (trust by folder name), P0-10 (toy `encrypt`) and P0-11 (pointers on the radio). The team also wrote the first spec chapter (`spec/05`) and the first RFC (`0001`), which is exactly the discipline a 30-year language needs.

This round I attacked the *new* code (the std trust model, the real AEAD, checked arithmetic, call-site units) with 38 fresh adversarial probes, 19 new negative acceptance cases and a new positive module. The remaining issues fall into three groups:
1. **Fail-open std imports**: a side effect of the P0-9 fix.
2. **AEAD nonce generation** is not safe enough for a primitive the compiler now *certifies*.
3. **"Never fail inside clang"**: three programs pass sema and then break in the generated C.

> **Update (Round 4a Complete Closure, `0.1.0-alpha-4`, 2026-12-07):** **All Round 4a P0s (`P0-16`–`P0-19`), P1s (`P1-16`–`P1-21`), and P2s (`P2-1`–`P2-6`) are now implemented & verified.** `guarantee_rover/verify.sh` exits `0` at **`51 passed, 0 failed`** (`n46`–`n48` added), `architect_probes` is **`40/40`** (`pr01`–`pr40`), parallel `dod_v01` is **`48/48`**, `mulk test tests` is **`9/9`**, `mulk ci examples` is **`70/70`**, `course/labs/grade.sh --selfcheck` is **`11/11`**, and `course/check_snippets.sh` is **11 verified, 0 failed**. Remaining roadmap / Round 4b items: `P1-4` (`race`/`supervise`/`within` audit), `P1-6` (cross-linking), `P1-7` (PostgreSQL SCRAM-SHA-256 / `DataRow`), and `P1-15` (affine units `degC`).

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
| P1-1 | All tasks run | ✅ Two periodic tasks at different rates interleave correctly (`fast slow fast`). Next: absolute-deadline scheduling and overrun counters |
| P1-2 | Payload enums and match | ✅ **Closed (`0.1.0-alpha-4`)**: (a) unit variants as values, (b) block arms, nested match, duplicate-arm/arity detection (`E0314`), (c) RFC 0001 newline-separated `.variant => expr` arms (`n28`, `pr27`) |
| P1-3 | `MulkChannel` | ✅ **Closed (`0.1.0-alpha-4`)**: `MulkChannel` backed by lock-free/wait-free C11 `_Atomic` SPSC ring (`head`/`tail` acquire-release, CAS slot allocator, `mulk_channel_close`) matching `realtime.rs` hint (`spec/rfcs/0003-ffi-wcet-and-channels.md`) |
| P1-4 | `latest`/`transform`/`race`/`supervise`/`within` | 🟡 `latest ... or` for Optionals & `Channel` + `send ... to ch` fixed (`pr22`); `race`/`supervise`/`within` for Round 4 |
| P1-6 | Cross-compilation | ✅ honest error. Next: real linking |
| P1-7 | Postgres | ✅ R2. Next: SCRAM-SHA-256, read `DataRow` results |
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
| **P1-15** | Affine units | 📝 RFC drafted ([spec/rfcs/0002-affine-units.md](spec/rfcs/0002-affine-units.md)); unrecognized affine suffixes reject cleanly with `[E0311]` pending Phase B implementation |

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
| MulkDbg, `mulk sim`, `mulk flash`, `mulk play` | Labelled `[preview]` in `--help` & `README.md` ⬆ | ✅ honest (`P1-9` in `0.1.0-alpha-4`) |

---

## 5. Strategic direction (the 20–30 year plan)

**Phase A — Make it true (now → +1 month).** After this round, only P0-12, P0-14, P0-6c, P0-15 and P0-7c remain. **Phase A is done when `examples/guarantee_rover/verify.sh` exits 0 in CI.**

**Phase B — Make it a real language (+1 → +12 months). Start the typed IR now.** Round 3's remaining C-level failures (n22, n26, n27) are the same class as Round 2's (unit variants, `declassify` types, pointer sinks): codegen re-deriving types from the AST. A typed IR (MulkIR) that sema produces and every backend consumes removes the class.
1. Typed MulkIR, with an IR verifier that runs before every backend.
2. LLVM as the primary native backend; C as the portable fallback.
3. `spec/`: chapters 01–04 (lexical, types, units/frames, capabilities and secrets) to match the quality of `spec/05`. Next RFCs: affine units (P1-15), FFI WCET annotations (P1-10), channel semantics (P1-3), sink serialisation (P0-15/n26).
4. Real self-hosting: a Mulk lexer and parser differential-tested against stage0.

**Phase C — Make it trustworthy (+12 → +36 months).** Machine-checked core calculus; real WCET; certification path; editions. The toolchain-pinned std hash manifest (Round 2) builds directly on the P0-9 trust root that now exists.

**Phase D — Humans + AI (continuous).** `mulk check` listing declassifier origins is exactly the right instinct. Extend it to `mulk audit --diag=json`: every `declassify` site with its reason, every FFI call with its capability and WCET, every trusted declassifier with its file hash.

---

## 6. Verification

### 6.1 Original probe suite (PR-01 … PR-12): **12/12 ✅** (stable since Round 2, re-run in Round 3)

### 6.2 Adversarial probes

| Round | Programs | Holding | Open |
|---|---|---|---|
| 2 | 36 | all 36 now hold ✅ (s08, t01, t05, t06, u04, m02, a01 fixed this round) | — |
| 3 | 38 | 28 | i01/i08 std imports (P0-12); l05/l06/l07 (P0-6c); k01, m04 (P0-15); m02-newline arms (P1-2c); o06 `MIN/-1` (P0-7c); q08 `degC` (P1-15) |

Round 3 highlights that **hold**: `wrappingAdd`/`saturatingAdd` exact ✅; `i32` narrowing trap ✅; 70× doubling loop traps ✅; frames at call sites (E0313) ✅; return-unit and record-field units ✅; dimensionless argument into `Meters` rejected ✅; user module claiming `std.crypto.fake` rejected as reserved ✅; real-time verifier rejects 1e8-iteration loops in imported and local code ✅; supply-chain defaults ✅.

### 6.3 End-to-end acceptance project: `examples/guarantee_rover/`

- **Positive (Round 3 additions):** `vault.mlk`: real `encrypt` → `Sealed<T>` → radio; `decrypt` round-trip with an audited `declassify`; `wrappingAdd`/`saturatingAdd`. Six native test blocks now (up from four). A new runner check ensures radio output is typed, with no raw pointers.
- **Negative:** 39 programs (n01–n39) plus the spoof project. New directives: `expect-reject: any` (must be a **Mulk** diagnostic, never clang) and `expect-output-excludes-line:` (audit-log forgery).
- **Toolchain header:** the runner prints the trusted std root and warns if it differs from the repo's `std/` (P1-13).
- **Result:** Round 3 baseline was **32 passed, 10 failed**. After `0.1.0-alpha-3` (P0s -> `40/42`) and **`0.1.0-alpha-4` (P1s -> `42/42`)**, `bash examples/guarantee_rover/verify.sh` exits **`0`** with **`42 passed, 0 failed`**!
- **Suite totals (`0.1.0-alpha-4`, `-Werror` active by default):** `architect_probes`: **29/29** (`pr01`–`pr29`); parallel `dod_v01`: **48/48** (without unsetting `MULK_HOME`); `mulk test tests`: **9/9**; `mulk ci examples`: **46/46**; `mulk_lsp`: **5/5**.
- **Team action:** keep `verify.sh` as a required CI gate. New guarantees get a `.mlk.neg` case.

---

## 7. Team process

1. **Breadth freeze: partially lifted.** New verification examples (`aead_secret_gateway`, `checked_arithmetic_safety`, `robotics_state_machine`) are welcome because they exercise guarantees. New stdlib domains and protocols stay frozen until `verify.sh` exits 0.
2. **Definition of Done:** spec paragraph · positive and negative tests · cross-module · no hardcoded outputs · honest docs · probe · `.mlk.neg` case · **(new) generated C compiles with `-Werror`.**
3. **RFCs:** RFC 0001 is good. Fix its one inconsistency (newline arms, n28). Owed next: affine units, FFI `@wcet`, channels, sink serialisation, the `MIN / -1` amendment to `spec/05`.
4. **CI gates:** `verify.sh`; `-Werror` on emitted C; ASan/UBSan/**TSan** (TSan would catch the P0-14 nonce counter race); hermetic tests (`MULK_STD` set, `MULK_HOME` cleared, per-test temp dirs).
5. **AI contributors:** exact assertions; cite the probe or `.mlk.neg` case that proves each change. Agents follow [SKILLS.md](SKILLS.md).
6. **(New, Round 4a) Docs as code.** `bash course/check_snippets.sh` must exit 0: every `mlk` block in `README.md`, `docs.md` and `SKILLS.md` passes `mulk check`, or its first line says `// fragment`. Any change to diagnostics, syntax or guarantees updates `SKILLS.md` §4–§5 and the `docs.md` §8.2 table in the same PR. Docs, course and `SKILLS.md` are owned by the Docs & Course role (Principal Architect). Propose changes through this file.

---

## Review Log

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
