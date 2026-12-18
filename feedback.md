# Mulk — Principal Architect Feedback & Task Direction

> Living review document. Owner: Principal Programming Language Architect.  
> Audience: every Mulk contributor (human and AI agents).  
> Horizon: Mulk is meant to be used for 20–30 years. Every decision below is judged against that horizon, not against the next demo.

---

## Open Now (2026-12-18)

| # | ID | Severity | Problem | Fix Direction |
| :---: | :--- | :--- | :--- | :--- |
| 1 | **`P0-32`** | **P0** | **Contracts that cannot be decided at compile time are silently ignored.** `mulk check` reports "verified", then the program violates its own `requires:`/`ensures:` and exits `0`. Misspelled names inside contracts are accepted too (both compilers, all backends tested). | Full brief below: prove it, check it at run time, or reject it. |
| 2 | **`P1-52`** | **P1** | Stage-2 `mulk otel --endpoint=http://…` ([compiler/cli_aux.mlk](compiler/cli_aux.mlk)) posts `/v1/traces` only — not `/v1/metrics` — and still reports `exported:true`. | Match [stage0/cli/src/alpha6.rs](stage0/cli/src/alpha6.rs): post both payloads and report `exported:true` only when both succeed. |

### `P0-32` Brief: Make Contracts Real

**Goal.** Every `requires:` and `ensures:` ends in exactly one of three states, and the user can see which: **proved** at compile time, **checked** at run time, or **rejected** with an error. None is ever dropped silently.

[Rattle](https://github.com/anthropics/rattle) turns each contract into a proof obligation and refuses to call a program verified while one is open. We adopt that rule, not its proof system: what Mulk cannot prove, it checks at run time. Reimplement the idea only (Rattle is Apache-2.0 and Mulk is dual-licensed — do not copy its code).

**Reproduce** (both compilers, normal and `--release`, macOS arm64, `0.1.0-alpha.6` working tree):

```mlk
module probe.contracts

import hal.{console}
import std.os.os.{osArgsCount}

func half(p: i64) -> i64
    memory: noHeap
    allow: []
    requires: p > 100
    ensures: result > 1000
{
    return p / 2
}

task main allow: [console, env] {
    send half(osArgsCount()) to console
}
```

| Case | Today | Required |
| :--- | :--- | :--- |
| The program above | `check` says "verified (0 errors)"; prints `0`, exit `0` | Traps on `requires: p > 100` |
| `requires: nosuchname > 100` | Accepted | `E0305`, as in a function body |
| `requires: p + 1` (not a `bool`) | Accepted | Type error |
| `requires: osExit(3) == 3` in an `allow: []` function | Accepted | Rejected: a contract must be pure |
| `requires: k > 5` where `k` is `secret` | Accepted | `E0510`: the check would branch on a secret |
| `requires:` on a `task` | Ignored | Checked each time the task body starts |
| `--emit-llvm`, `--target=wasm32-wasip3` | Contract missing from output | Same trap, or `E0801` |

**Where it goes wrong**

| Part | Location | Problem |
| :--- | :--- | :--- |
| Stage-0 checker | `check_contract_expr` in `stage0/sema/src/checks.rs` | Reports only a condition known to be false; "unknown" passes silently (same for call-site and `return` checks). |
| Stage-0 names | `in_contract` in `checks.rs` (near line 2072) | Disables undefined-name errors for the whole contract. Define `result` for `ensures:` instead. |
| Stage-0 codegen | `emit_func` in `stage0/codegen/src/lib.rs` and `llvm.rs` | Never reads `requires`/`ensures` (only record `ensures` is emitted). |
| Stage-2 checker | `compiler/sema_types.mlk` (near lines 1685 and 2025) | Same silent "unknown". |
| Stage-2 codegen | `emitCFuncBody` in `compiler/backends/c_lower.mlk`, plus `llvm.mlk`, `wasm.mlk`, `wasm_ssa.mlk` | Contracts are stored in `packFnMetaSema` but never lowered. |
| Both checkers | `tighten_interval_from_cond` (Stage-0), `seedReqIntervalTypes` (Stage-2) | Body is analysed assuming `requires:` holds even though nothing enforces it yet. |

`spec/01-lexical-and-syntax.md` already lists a failed `requires:` as a runtime trap, so this is a bug against our own spec.

**Design**
1. **`requires:`** is checked once on callee entry, before any other statement (covers closures, exports, trait calls, and C callers).
2. **`ensures:`** is checked on every normal return: evaluate return value once into a temp, bind `result`, check, then run `always` cleanup and return. Skip when a `throws` function fails. For `edit` params, observe final values.
3. **Skip a check only when proved.** Known-false conditions stay `E0315`.
4. **Keep checks on in `--release`.** Any opt-out flag must be reported by `mulk audit`.
5. **Contracts are pure:** allow parameters, `result`, constants, fields, indexing, `len()`, operators, and calls to `memory: noHeap` + `allow: []` functions. Arithmetic keeps its overflow trap.
6. **Trap via `mulk_panic_msg`** with a fixed string and zero allocation: `panic: requires failed in half: p > 100 (file.mlk:9)`. Must work under `--profile=freestanding`, and its cost counts toward `every:`.
7. **Never pass an unproved contract as an assumption** (`__builtin_assume`, `__builtin_unreachable`).
8. **Report contract states:** `mulk check` prints proved vs. runtime-checked counts; `--diag=json` and `mulk audit` list each contract's state.

**Order of work**
1. Both checkers: reject unknown names, non-`bool`, impure, and secret-dependent contracts.
2. C backend (Stage-0 + Stage-2): entry and return checks.
3. LLVM, Wasm, and native backends: lower the same checks, or refuse with `E0801`.
4. Reporting in `check`, `--diag=json`, and `audit`.
5. Run every example with a contract (22 clauses across 9 example files); fix violated programs, not contracts.

**Done when**
- Next free probe (`pr102`) covers every table row on both compilers, plus multiple `requires:`, early returns, `throws` success/failure, `edit` params, `always` cleanup, and a proved contract emitting no check.
- Negative tests for the four rejected forms live in `examples/guarantee_rover/negative/`, and the runtime trap has a case in `verify.sh`.
- C and LLVM produce the same failing-contract message and exit behavior.
- `mulk selfhost`, `verify.sh`, `labs/grade.sh --selfcheck`, and freestanding builds pass.
- `docs.md` §4.3 and `SKILLS.md` R11 drop their "not enforced yet" warnings.

*(Later, separate items: `old(x)` in `ensures:`, loop invariants, and SMT/Z3 proving.)*

---

## 1. Architectural Principles (The Mulk Constitution)

1. **One-sight auditability:** permissions (`allow`), memory policy (`memory`), timing (`every`), and secrecy (`secret`) live on signatures.
2. **Fail closed:** unknown modules, invalid escapes, missing keys, bad certificates, invalid schemas, and unproved assumptions must never degrade silently.
3. **Zero ambient authority & zero hidden GC:** default `allow: []`, `allowBuildScripts = false`, `requireSignedPackages = true`.
4. **Honest labeling:** simulated hardware fallbacks print `simulated` notices; partial backends refuse unsupported constructs with `E0801`.
5. **Single source of truth & regression lock:** every closed soundness bug gets a `prNN` probe and/or a `guarantee_rover` negative test; `stage2` is the default CLI driver (`--compiler=stage0` fallback).

---

## 2. P0 — release blockers

### Open
- **`P0-32`** — Undecidable `requires:`/`ensures:` contracts silently dropped ([brief above](#p0-32-brief-make-contracts-real)).

### Closed P0s (Through `0.1.0-alpha.6`)
- **`P0-28` (`stage0` + `stage2`):** LLVM/Wasm int→float coercion (`sitofp`/`uitofp`), `u64` max, and `E0801` fail-closed parity (`pr69`, `pr86`, `pr89`, `pr95`).
- **`P0-29`:** CWD-isolated `find_compiler_root` ignores hostile `compiler/main.mlk` (`pr92`).
- **`P0-30`:** Per-request web arena/status resets and live RIS inspection (`pr57`, `pr93`).
- **`P0-31`:** Stage-2 route callback lowering and freestanding firmware emission (`pr91`, `pr92`).
- **Earlier Rounds (`0.1.0-alpha-3` .. `0.1.0-alpha-4`):** `P0-12` (fail-closed imports), `P0-14` (AEAD nonces/keys), `P0-6c` (type holes), `P0-15` (never fail inside clang), `P0-7c` (`INT64_MIN / -1`), `P0-20`–`P0-26` (taint, arrays, SPSC, labels, `Own`/borrow/race, C/LLVM parity).

---

## 3. Straight Execution Roadmap

See local `todo.md` for the active phase-by-phase task queue:
1. **Phase 1 (`v0.1.0-alpha.6` release):** `P0-32`, `P1-52`, `./scripts/install.sh --from-source`, PR/merge & tag `v0.1.0-alpha.6`.
2. **Phase 2:** Super-Intelligence Live Server Watcher (`MULK_HTTP_LOG`, `webLog*`, `mulk serve --watch`, IDE watcher view).
3. **Phase 3:** Production-mode integrity & live-service conformance (`features-todo.md` `P0-01`–`P0-09`).
4. **Phase 4 (`v0.1.0`):** MCU QEMU/hardware CI, `PREEMPT_RT` + Jetson/Cortex-M runs, GPU CI, external PQC audit.
5. **Phase 5 (`v1.0.0`):** Edition `2027` freeze & qualification, hosted `MulkHub` registry *(post-1.0)*.

---

## 4. Verification Snapshot (`0.1.0-alpha.6` — 2026-12-18)

| Gate | Result |
| :--- | :--- |
| `scripts/pre-push-check.sh` | **PASS** (`clippy -D warnings`, `mulk doc --check: 64`, `snippets: 15`, `links: 53`, `version: 0.1.0-alpha.6`, `extension: v0.7.5`) |
| Workspace unit tests (`--exclude mulk_cli`) | **145 / 145** (`ast` 5, `codegen` 20, `lexer` 54, `lsp` 14, `parser` 7, `sema` 45) |
| `mulk test tests` | **10 / 10** |
| `mulk selfhost --diag=json` | **`stage2_eq_stage3: true`** (`161/161` lex/parse/fmt, `87/87` run, `156/156` non-C) |
| `examples/guarantee_rover/verify.sh` | **114 / 114** |
| `course/labs/grade.sh --selfcheck` | **11 / 11** |
| `dod_v01` | **49 / 49** |
| `architect_probes` | **102 / 102** (`95` sandbox + `7` loopback) |

---

<details>
<summary>Archived Closed Items & Review History (2026-12-07 to 2026-12-18)</summary>

- **2026-12-18 (`0.1.0-alpha.6`, `mulk-lang v0.7.5`):** Closed `pr100` (value-returning `if/else` expressions, `toJson(val)`, `TextBuf.{addBool, addF64, addJsonStr}`, scalar/string generic enum ordering) and `pr101` (`Bug 4` diverging/loop-exit `E0301` relaxation, `TextBuf.toStrOwned()`, `std.data.sqlite` parameterized `SELECT` cursor, `std.core.{i64ToF64, f64ToI64}`). Also closed Industry Report Batches 1–3 (`pr97`–`pr99b`); full table in local `feedback-bug.md`.
- **2026-12-18 (Withdrawn):** `P1-51` (stage-2 stack overflow) and `P2-10` (server examples hanging on Linux) were caused by test-container env vars `MULK_HTTP_PORT=8080` and `MULK_HOME`. Fixed Docker toolchain image env and confirmed green on Linux arm64.
- **2026-12-18 (CI Sharding):** Split Linux Deep CI into parallel jobs via `scripts/ci-shard.sh`, ran `mulk selfhost` once per suite (`MULK_SELFHOST_REPORT`), added 10-minute step timeouts, and path-gated runs (`scripts/ci-changes.sh`).
- **2026-12-17 (M3 Verification Closure):** Closed `P1-47` (freestanding board HAL for Stage-2 `flash`), `P0-28` (`stage2` int→float coercion & `u64` max), `P1-50` (RIS `\uXXXX`/SSRF/normalization/`JWT_SECRET`), `P2-8` (`stage2` `serve` `exec()`, traps exit `1`, `E0102`/`E0103`, `L0105`), and `P2-9` (installers bundle `compiler/`, Stage-2 LLVM stderr panics, `serve` scalar/bool reply capture) via `pr64`, `pr69`, `pr93`–`pr96`.
- **2026-12-10 to 2026-12-16 (`v0.1.0-alpha-4` → `v0.1.0-alpha.5`):** Shipped `Stage-2.0`–`Stage-2.6` pure-Mulk self-hosting (`stage2 == stage3`, `template_bootstrap: false`), `MulkIR v0.3` SSA across C23/LLVM/Wasm/MLIR/PTX/SPIR-V, NIST FIPS 202/203/204 PQC, TLS 1.3 default (`P1-39`), XNU/SCHED_FIFO real-time determinism (`P1-31`/`P1-34`/`P1-38`/`P1-42`), SocketCAN-FD/EtherCAT (`pr63`), WASI Preview 1/2/3 (`P1-32`), transitive C header cache (`P1-29`), MCU linking (`P1-33`), and `u64` literals above `i64::MAX` (`P1-46`, `pr87`).
- **2026-12-07 to 2026-12-08 (Rounds 1–6):** Closed `P0-01`–`P0-26`, `P1-1`–`P1-28`, RFCs `0001`–`0006`, Phase F1–F3 (`Own<T>`, `always`/`onFail`, closures, `List`/`Map`/`Set`/`Text`/`Bytes`, `Atomic`/`Lock`/`ReadWrite`, `where`, `#line`/DWARF, LLVM IR), *The Mulk Book*, and the 11-lab course grader. Detailed commit-by-commit logs remain in `git log`.

</details>
