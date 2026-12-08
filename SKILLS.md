---
name: mulk
description: Write, fix, review and test Mulk (`.mlk`) programs with the `mulk` toolchain. Use when a task touches `.mlk` files, `Mulk.toml`, `Mulk.lock`, or mentions Mulk, mulk-lsp, `mulk check`, capabilities (`allow:`), `secret`, SI units, or `every:` real-time tasks.
version: 0.1.0-alpha-4
edition: "2027"
owner: Mulk Docs & Course (see feedback.md)
verified: 2026-12-07 against mulk 0.1.0-alpha-4 (every code block and diagnostic below was run)
---

# SKILLS.md: Mulk for AI code agents

This file is the operating manual for an AI agent working in a Mulk codebase. It is short on purpose. Every rule here was checked against the real compiler. When this file and the compiler disagree, **trust the compiler and report the mismatch** in `feedback.md`.

Deeper references: [docs.md](docs.md) (handbook) · [course/](course/README.md) (curriculum) · [spec/](spec/) (normative rules) · [examples/](examples/README.md).

---

## 1. The agent loop (always do this)

```bash
mulk fmt <file.mlk>                      # canonical formatting; never hand-format
mulk check --diag=json <file.mlk>        # lex, parse, types, ownership, units, capabilities, secrets, real-time
mulk test <file-or-dir> --diag=json      # runs `test "..."` blocks natively
mulk run <file.mlk>                      # build + execute (MULK_TICKS=N limits periodic tasks)
```

Before you say a change is done:

```bash
mulk ci examples                          # repo-wide gate: manifest + check + tests
bash examples/guarantee_rover/verify.sh   # soundness acceptance suite; must stay 0 failed
```

**Fixing errors.**
1. Read `diagnostics[].code`, `line`, `col` and `hint` from the JSON. They are stable; prose is not.
2. Fix the **first** error first; later ones are often cascades.
3. Re-run `check`. Stop after 3 failed attempts on the same code and explain the blocker instead of guessing.

JSON shape (abridged):

```json
{"tool":"mulk","version":"0.1.0-alpha-4","ok":false,"diagnostics":[
  {"code":"E0305","severity":"error","message":"undefined identifier `foo`",
   "file":"app.mlk","line":7,"col":20,"hint":"declare with `let` / `var` or import the defining module"}]}
```

**MCP.** `mulk mcp` (stdio JSON-RPC) exposes `check_file`, `inspect_ast`, `query_wcet_budget` and `list_approved_packages`. Prefer these over scraping text output.

---

## 2. Hard rules (never break these)

| # | Rule | Why |
|---|---|---|
| R1 | Never widen `allow:` to silence `E0501`. Add only the capability the code genuinely needs, and add it at every caller up the chain. | Capabilities are the security model. |
| R2 | Never add `declassify(...)` to silence `E0510` unless the value is truly public. Always give a specific reason string. | Every `declassify` is audited. |
| R3 | Never put a module under `std.*` or `mulk.*`. Those names are reserved for the toolchain (`E0510`). | Trust is rooted in the toolchain `std/`. |
| R4 | Never use `@declassifies` outside toolchain `std/`. | Same. |
| R5 | Never "fix" overflow by switching `+` to `wrappingAdd` unless wrap-around is the intended behaviour. Use `checkedAdd` or `saturatingAdd` when unsure. | `+ - * /` trap by default (`spec/05`). |
| R6 | Never add `while`, recursion, heap use or blocking calls inside an `every:` task or a `memory: noHeap` function. | The real-time verifier rejects them (`E0401`–`E0407`). |
| R7 | Every `import c` of **your own** header that is reachable from an `every:` task needs `@wcet(ns: N)`, with a measured, honest bound. | `E0407`, RFC 0003. |
| R8 | Do not edit generated C in `.mulk-cache/`. A C compiler error there is a **compiler bug** (`E9000`): report it, don't work around it. | Principle 8 in `feedback.md`. |
| R9 | Do not set `allowBuildScripts = true` or `requireSignedPackages = false` in `Mulk.toml` without explicit human approval. | Supply-chain defaults are secure on purpose. |
| R10 | New guarantees need a negative test: a `.mlk.neg` file in `examples/guarantee_rover/negative/` with an `// expect-reject: E0xxx` header. | No guarantee without a test. |

---

## 3. Reference program (verified: `fmt --check`, `check`, `run`, `test` all pass)

Copy its shapes. It covers modules, records, payload enums, `match`, `edit` borrows, SI units, contracts, bounded loops, a periodic task, secrets, AEAD and tests.

```mlk
module app.skill_reference

import std.units.{Meters}
import hal.{console, radio}

record Odometer {
    trips: i64
    meters: Meters
}

enum Command {
    Drive(i64)
    Turn(i64)
    Stop
}

func cost(cmd: Command) -> i64
    memory: noHeap
    allow: []
{
    return match cmd { Drive(mm) => mm / 10, Turn(md) => md / 100, Stop => 0 }
}

func record_trip(edit odo: Odometer, leg: Meters)
    memory: noHeap
    allow: []
{
    odo.trips = odo.trips + 1
    odo.meters = odo.meters + leg
}

func clampPct(pct: i64) -> i64
    memory: noHeap
    allow: []
    requires: pct >= 0
    ensures: result <= 100
{
    if pct > 100 {
        return 100
    }
    return pct
}

func sumBelow(n: i64) -> i64
    memory: noHeap
    allow: []
{
    var acc: i64 = 0
    for i in 0..<10 {
        if i < n {
            acc = acc + i
        }
    }
    return acc
}

task control
    every: 10.ms
    memory: noHeap
    allow: [console, radio]
{
    var odo = Odometer { trips: 0, meters: 0.0.m }
    record_trip(edit odo, 1.0.km + 250.0.mm)
    send odo.meters to console
    send cost(Command.Drive(5000)) to console
    let secret key = "rover-root-key-2027"
    let sealed = encrypt(odo.trips, using: key)
    send sealed to radio
    let ok = declassify(decrypt(sealed, using: key) == 1, "self-test verdict is public")
    send ok to console
}

test "reference idioms"
    allow: []
{
    assertEq(cost(Command.Stop), 0)
    assertEq(cost(Command.Turn(900)), 9)
    assertEq(clampPct(250), 100)
    assertEq(sumBelow(4), 6)
    assertEq(wrappingAdd(9223372036854775807, 1), -9223372036854775807 - 1)
    assertEq(saturatingAdd(9223372036854775807, 1), 9223372036854775807)
}
```

Output of `MULK_TICKS=1 mulk run`: `[console] 1000.250`, `[console] 500`, `[radio] tx sealed=<hex>`, `[console] true`.

---

## 4. Syntax cheat sheet

| Construct | Write it like this | Notes |
|---|---|---|
| Module | `module org.area.name` | First line. Not `std.*` / `mulk.*`. |
| Import | `import hal.{console, radio}` · `import std.units.{Meters}` | Missing module → `E0290`; missing name in `{…}` → `E0306`. |
| Function header | `func f(x: i64) -> i64` then `memory: noHeap`, `allow: [...]`, optional `requires:`/`ensures:`, then `{ }` | Clauses go on their own indented lines. |
| Task | `task main` / `task control` + `every: 10.ms` | `every:` makes it hard real-time. |
| Bindings | `let x = 1` (immutable) · `var y: i64 = 0` | Assigning to `let` → `E0304`. |
| Borrow modes | `read p: P` (shared) · `edit p: P` (exclusive, writes through) · `take p: P` (move) | Call site repeats the mode: `bump(edit pkt, 2)`, `eat(take pkt)`. |
| Record | `record P { a: i64 \n b: Text }` · literal `P { a: 1, b: "x" }` | Methods in `impl P { func m(read self: P) ... }`. |
| Enum | one variant per line: `Drive(i64)`, `Stop` | Construct `Command.Drive(5)`, `Command.Stop`. |
| Match | `match c { Drive(mm) => mm, Stop => 0 }` | Must be exhaustive (`E0314`). |
| Optional | `T?` · `if let v = maybe { ... }` · `latest x or fallback` | |
| Loops | `for i in 0..<10 { }` · `while cond { }` (not in real-time code) | Conditions must be `bool` (`E0308`). |
| Errors | `-> i64 throws(Text)` · `let v = f() or fail "reason"` | `or fail` outside `throws` → `E0319`. |
| Units | `1.5.m`, `1.0.km`, `250.0.mm`, `500.us`, `0.5.rad`, `40.0.Nm` | `km` normalises to `Meters`. Mixing dimensions → `E0310`. |
| Secrets | `let secret k = "..."` · param `secret key: Text` | Cannot be printed, branched on or matched (`E0510`). |
| AEAD | `encrypt(v, using: k)` → `Sealed<T>` · `decrypt(s, using: k)` | XChaCha20-Poly1305. Integer keys → `E0308`. |
| Declassify | `declassify(expr, "specific reason")` | Reason is required and audited. |
| Arithmetic | `+ - * /` trap on overflow · `wrappingAdd`, `saturatingAdd`, `checkedAdd` | `INT64_MIN / -1` traps; `INT64_MIN % -1 == 0`. |
| Output | `send value to console` / `to radio` / `to canBus` | Sink must be in `allow:`. |
| Tests | `test "name" \n allow: [] { assert(x) \n assertEq(a, b) }` | Run with `mulk test`. |
| C FFI | `@wcet(ns: 300) import c "my.h"` · trusted `import c "std/robot/shm_ring.h"` | Needs `ffi` in `allow:` (`E0501`). Your own headers need `@wcet` when called from `every:` code (`E0407`). |
| Memory policy | `memory: noHeap` · `memory: arena` · `memory: heap` (header clause, not on `test`) | Unknown name → `E0408`. Heap work in `noHeap`/`every:` → `E0401`. |
| Owned heap value | `let p = Own.new(Node { ... })` · `Own.free(p)` · field `next: Own<Node>?` | **Not checked yet (P0-24):** free exactly once, never touch `p` after the free. |
| Cleanup | `always { ... }` (every exit) · `onFail { ... }` (only `or fail` exits) | Put `xs.free()` / `Own.free(p)` in `always` right after creating the value. A runtime trap skips cleanup. |
| Closures | type `fn(i64) -> i64` · literal `fn(k: i64) -> i64 => k + base` | Captures by value. **Call only as `let y = f(x)` or `return f(x)` (P0-26).** |
| Generic enum | `enum Page<T> {` one variant per line `}` · `let p: Page<i64> = Page.Ready(7)` | Built-ins `Option<T>`, `Result<T, E>`. Match must be exhaustive (`E0314`). |
| Trait bound | `func maxOf<T>(a: T, b: T) -> T` then `where T: Order` | Unsatisfied or unknown trait → `E0318`. |
| Collections | `let xs: List<i64> = List.new()` · `xs.add(v)` · `xs[i]` · `for x in xs { }` · `Map<K, V>`, `Set<T>`, `Text.new()`, `Bytes.new()` | Index out of range traps. Call `.free()` (in `always`). Don't mutate from two `parallel` branches (P0-25). |
| Shared state | `Atomic<i64>` (`add`, `get`, `compareExchange`) · `Lock<T>` (`update`, `withLock`) · `ReadWrite<T>` | Locks are rejected in real-time code (`E0404`). `Atomic.add` wraps on overflow (P1-26). |

---

## 5. Diagnostic → fix playbook (each row was reproduced)

| Code | Typical message | Correct fix | Wrong fix |
|---|---|---|---|
| `E0501` | undeclared capability `console` accessed inside func `f` | Add `console` to `f`'s `allow:` **and** to every caller's. Or move the I/O into the task. | Adding unrelated capabilities |
| `E0510` | cannot send unencrypted `secret` value to an output sink | `encrypt` it, or send a derived public fact via `declassify(expr, "reason")` | Removing `secret` from the binding |
| `E0310` | dimensional unit mismatch in `+`: cannot combine `L` and `A` | Fix the formula, or convert explicitly | Stripping units to bare `f64` |
| `E0313` | frame mismatch | `transform(x, from: LidarFrame, to: BodyFrame)` | Casting |
| `E0314` | non-exhaustive `match` … missing variant(s) B | Add the missing arm | Adding `_ =>` that hides a real state |
| `E0301` | use of moved value `p` | Use `read`/`edit` instead of `take`, or don't use `p` after the move | |
| `E0304` | cannot mutate immutable `let` binding | Change to `var` | |
| `E0308` | `if` condition must have type `bool` · integer literal out of range for `u8` | Compare explicitly (`x != 0`); use a wider type or a valid literal | |
| `E0305` / `E0306` | undefined identifier / function | Declare, or import the module | |
| `E0290` | failed to read imported module | Fix the module path | Creating a fake `std/` folder |
| `E0402` | unbounded `while` loop forbidden in real-time / `noHeap` task | Use `for i in 0..<N` with a fixed bound | Removing `every:` |
| `E0403` | recursion in real-time call graph | Make it iterative and bounded | |
| `E0407` | WCET exceeds `every:` deadline, or unannotated FFI | Reduce the work, raise the period with human approval, or add `@wcet(ns: N)` to the C import | Inventing a tiny `@wcet` value |
| `E0315` / `E0316` | contract violation / index out of bounds | Fix the caller's value or the bound | Deleting the contract |
| `E0318` | type `R` does not implement trait `Order` (in `where`) · unknown trait | Implement the trait for the type, or call with a type that has it | Deleting the `where` bound |
| `E0320` | `break`/`continue` used outside of a loop | Move it inside the loop, or use `return` | |
| `E0401` | `List.new` / `Own.new` in `noHeap` or `every:` code | Pre-allocate outside the real-time task, or use fixed arrays `[T; N]` | Removing `every:` or `memory: noHeap` |
| `E0408` | unknown memory policy | Use `noHeap`, `arena` or `heap` | |
| `E9000` | internal compiler error: C backend failed | **Stop.** Make a minimal repro and report it (compiler bug). Check §6 for known Round 6 triggers first | Editing `.mulk-cache/*.c` |

The full code list is in [docs.md §8.2](docs.md#82-compiler-diagnostic-codes-e01xx--e07xx--migration-guardrails-db01db02).

---

## 6. Honest-capability notes (don't over-promise to users)

- Host builds of `canBus.jointAngles()` and `aiPolicy.predict(...)` are **simulated**, and they print a `simulated` notice on stderr. Real hardware needs a HAL binding.
- `mulk debug`, `mulk sim`, `mulk flash` and `mulk play` are `[preview]`.
- `mulk selfhost` is a template bootstrap, not real self-hosting. `mulk bench` is a synthetic micro-harness.
- Affine temperature units (`degC`/`TempC`, `degF`/`TempF`, `DeltaC`) follow [RFC 0002](spec/rfcs/0002-affine-units.md): use `toKelvin(t)`/`toCelsius(k)` or `DeltaC` displacements rather than adding two absolute temperatures (`E0311`).
- **Recent fixes in `0.1.0-alpha-4`:**
  - Fixed-size array parameters (`read xs: [i64; 8]`, `edit xs: [i64; 8]`) are supported with compile-time `[E0316]` and runtime bounds checks (`P1-16`).
  - Plain tasks without `every:` (such as `task main`) run **once** at startup even when `every:` tasks are present (`P1-17`).
  - Functions whose every return path is public or explicitly `declassify(...)`d return clean values at call sites without requiring double declassification (`P1-18`).
  - Statement `send x to ch` traps loudly if the channel is full or closed; use `ch.send(x) -> bool` for explicit non-trapping backpressure handling (`P1-19`).
  - `parse(Record, ...)` traps loudly on invalid input instead of returning zeroed fields, and `tryParse(Record, ...) -> Record?` provides fallible `Optional` parsing (`P1-21`).
- **Open release blockers found in Round 5 (verified 2026-12-08). Code defensively until `verify.sh` is green:**
  - **P0-20:** passing a `secret` to a parameter **not** marked `secret` drops the taint, so the callee can print it. Mark every parameter that may receive a secret as `secret`.
  - **P0-21:** array lengths are not checked at call sites. Passing `[1, 2, 3]` to `[i64; 8]` compiles and reads out of bounds. Always pass exactly `N` elements.
  - **P0-22:** `Channel` is single-producer. Never send to one channel from two `parallel` branches; it compiles and loses messages.
  - **P0-23:** **argument labels are ignored.** `f(speed: 10, distanceMm: 1000)` binds positionally, and unknown labels are accepted. Always pass arguments in declared order.
  - **P1-22:** `limit a..b` is enforced for literals only; computed values can violate it. Validate computed values yourself.
  - **P1-23:** don't return a channel from the function that created it; it is freed at scope exit.
  - **P1-24:** `--emit-llvm` output is experimental. It passes `edit` parameters by value and its sinks differ from the C backend. Use the C backend.
  - **P1-25:** `mulk fmt` deletes enum payload field names (`drive(distanceMm: i64)` becomes `drive(i64)`).
- **Open release blockers found in Round 6 (Phase F, verified 2026-12-08).** The compiler accepts these, so you must avoid them yourself:
  - **P0-24 `Own<T>` / `Text` lifetimes are not checked.** Use-after-free, double free and freeing in one `parallel` branch while reading in another all compile (ASan confirms). `Text.asStr()` returns a borrow that dangles after `tb.free()`. Free once, in `always`, and send or copy the `str` before the free.
  - **P0-25 collections are not thread-safe.** Two `parallel` branches calling `xs.add(...)` on one `List` crash every run. Share state across branches only through `Atomic<T>` or `Lock<T>`.
  - **P0-20 (wider): secret taint is lost** when a secret goes into a `List`, `Map`, `Set`, `Text` builder or `Atomic`, is captured by a closure, or is returned from a trait method via `self`. `Lock.new(secret)` *is* caught. Never put secrets into these.
  - **P0-26 valid-looking code fails inside clang (`E9000`):**
    - a closure call inside a larger expression (`f(x) + 1`)
    - a closure that calls a named function
    - a `fn` field in a record
    - a trait method that never reads `self`
    - identifiers that are C keywords or libc names (`int`, `char`, `double`, `div`, `abs`)
    - type errors in generics or closures (wrong closure arity or type, mixed `T`, wrong generic-enum payload, `<` on an unbounded `T`) that should be Mulk diagnostics
  - **P1-26:** `Bytes.addByte(300)` stores 44 and `Atomic.add` wraps at `INT64_MAX`. Range-check yourself.
  - **P1-27:** a function declared `allow: []` can still do I/O by calling a closure argument. Don't rely on `allow: []` meaning "no effects" when a function takes an `fn(...)` parameter.
  - **`--emit-llvm` is still experimental.** The Phase F differential doesn't compile as LLVM IR, and overflow and bounds traps are missing in LLVM builds. Ship with the C backend.
- Structured concurrency guarantees: `parallel` and `race` reject conflicting cross-branch shared-variable writes (`E0303`); `parallel`/`race`/`supervise` are rejected in hard real-time `every:`/`noHeap` tasks (`E0404`); `race` tracks first finisher atomically (`raceWinner()`, `raceCancelled()`); `within:` *measures* the block and sets atomic `withinOk()` (it does not abort it); `race` losers are not pre-empted (they observe `raceCancelled()` cooperatively); and `supervise` runs process-isolated child supervision (`superviseRestarts()`).

---

## 7. Definition of done for an agent change

1. `mulk fmt --check` is clean.
2. `mulk check` reports 0 errors.
3. `mulk test` passes.
4. There is a positive test **and** a negative test (`.mlk.neg`) for any new guarantee.
5. `mulk ci examples` passes and `verify.sh` reports 0 failed.
6. No new `declassify`, `allow:` widening or `Mulk.toml` policy change goes in without a stated reason the human can review.
7. Docs are updated if behaviour changed. The PR or commit cites the test that proves the change.
