# Mulk Diagnostic-Reading Item Bank (`E0100`–`E0702`, `DB01`–`DB02`, `E9000`)

> Aligned to `mulk 0.1.0-alpha-4` and [SKILLS.md §5](../SKILLS.md#5-diagnostic--fix-playbook-each-row-was-reproduced).  
> Used by L1–L4 assessments and AI agent diagnostic literacy drills. Rules: name the exact diagnostic code, explain the root cause, give the minimal principled fix, and never silence errors via `allow:` widening or unreviewed `declassify(...)`.

---

## How to use this bank

Each item shows:
1. **Prompt / Failing shape** (intentionally broken fragment or config)
2. **Expected code** (`--diag=json` `diagnostics[].code`)
3. **Root cause**
4. **Correct fix** vs. **Forbidden workaround**

---

## Lexer (`E0100`–`E0105`) — L1 Associate

| ID | Prompt / Symptom | Expected Code | Root Cause | Correct Fix |
|---|---|---|---|---|
| **Q-01** | Stray `@` or `#` outside comments/strings | `E0100` | Unexpected character outside valid lexical tokens | Remove or replace with valid syntax (`//` for comments) |
| **Q-02** | `/* outer /* inner */` missing second `*/` | `E0101` | Block comments nest arbitrarily; inner close left outer open | Balance every nested `/*` with a matching `*/` |
| **Q-03** | `"hello` across EOF | `E0102` | Unterminated double-quoted string literal | Close the string with `"` |
| **Q-04** | `"bad\qescape"` | `E0103` | Unknown string escape sequence (only `\n`, `\r`, `\t`, `\0`, `\\`, `\"` are valid) | Use `\\q` or a valid escape |
| **Q-05** | `0x`, `0b2`, `0o9` | `E0104` | Empty or out-of-radix digits in base-N literal | Supply valid base digits (`0xFF`, `0b101`, `0o755`) |
| **Q-06** | `if a & b { ... }` | `E0105` | Single `&` where logical AND (`&&`) is required | Replace `&` with `&&` |

---

## Parser & Imports (`E0200`–`E0290`) — L1 / L2

| ID | Prompt / Symptom | Expected Code | Root Cause | Correct Fix |
|---|---|---|---|---|
| **Q-07** | Top-level `let x = 1` outside a `func`/`task` | `E0200` | Statements are only allowed inside `func`, `task`, `impl`, or `test` | Move inside a `task`/`func`, or use `const` |
| **Q-08** | `for i in 0..10 { ... }` | `E0206` | Unambiguous bounds require `..<` (exclusive) or `..=` (inclusive) | Replace `..` with `..<` or `..=` |
| **Q-09** | `import missing.pkg.{foo}` or non-existent file | `E0290` | Imported module not found in search roots or canonical `std/` | Fix the module path/import name; never fabricate a fake `std/` folder |

---

## Ownership, Types, Units, Shapes, Exhaustiveness & Schemas (`E0301`–`E0320`) — L1–L3

| ID | Level | Prompt / Snippet | Expected Code | Correct Fix (Never Silence) |
|---|---|---|---|---|
| **Q-10** | L2 | `consume(take p)` followed by `send p.x to console` | `E0301` | Pass `read p` / `edit p` if caller still needs `p`, or move reading `p` before `take` |
| **Q-11** | L2 | Passing `read buf` and `edit buf` to the same call | `E0302` | End/separate the `read` borrow from the exclusive `edit` borrow |
| **Q-12** | L2 | Two `parallel` branches mutating the same `var total` | `E0303` | Return/channel branch results or give each branch disjoint state |
| **Q-13** | L1 | Reassigning `let count = 0; count = 1` | `E0304` | Declare `var count: i64 = 0` when mutation is intended |
| **Q-14** | L1 | Calling `foo()` when `foo` is undefined / not imported | `E0305` / `E0306` | Declare `foo` or import it cleanly via `import mod.{foo}` |
| **Q-15** | L1 | `if flags { ... }` where `flags: i64`, or `let b: u8 = 300` | `E0308` | Use explicit comparison (`flags != 0`) or widen `u8` -> `u16` (`spec/05`) |
| **Q-16** | L2 | `let d = 5.0.m + 1.0.rad` or `1.0.degC + 2.0.degC` | `E0310` / `E0311` | Keep unit algebra valid (`1.0.degC + 2.0.deltaC` per RFC 0002); never cast to raw floats |
| **Q-17** | L3 | `matmul(Tensor<[4, 8], f16>, Tensor<[4, 8], f16>)` | `E0312` | Fix inner dimensions to `[4, 8] * [8, K]` |
| **Q-18** | L2 | Mixing `LidarFrame` and `BodyFrame` without `transform` | `E0313` | Apply `transform(vec, from: LidarFrame, to: BodyFrame)` |
| **Q-19** | L1 | `match cmd { .Drive(d) => d }` missing `.Stop` | `E0314` | Add an explicit arm for every enum variant instead of hiding bugs under `_ =>` |
| **Q-20** | L3 | Invalid schema `limit 10..2` (`min > max`) | `E0317` | Specify ascending `limit min..max` bounds (`1..100`) |
| **Q-21** | L3 | Calling `x = f() or fail "err"` inside non-throwing func | `E0319` | Add `throws(Text)` to signature or handle `Result`/fallback explicitly |
| **Q-22** | L1 | `break` or `continue` written outside `for`/`while` | `E0320` | Keep `break`/`continue` strictly inside a loop body |

---

## Hard Real-Time Verifier (`E0401`–`E0407`) — L3 Professional

| ID | Prompt / Snippet inside `every:` / `memory: noHeap` | Expected Code | Correct Fix |
|---|---|---|---|
| **Q-23** | Dynamic `alloc`/`Vec`/`Box` inside `memory: noHeap` | `E0401` | Pre-allocate fixed `[T; N]` / `StaticArena` outside the control loop |
| **Q-24** | `while sensorReady() { ... }` in `task control every: 1.ms` | `E0402` | Replace with bounded `for i in 0..<MAX_RETRIES { ... }` |
| **Q-25** | Direct or mutual recursion in RT call graph | `E0403` | Rewrite iteratively with bounded `for` loops |
| **Q-26** | `parallel { ... }`, `race { ... }`, `supervise { ... }`, `lock`, or `sleep` in `every:` | `E0404` | Use lock-free SPSC `Channel` or `latest x or fallback`; move `parallel`/`supervise` into a non-RT supervisor task |
| **Q-27** | Blocking file/network/DNS calls inside `every:` | `E0405` | Push telemetry over SPSC `Channel` to a non-RT task that performs I/O |
| **Q-28** | Statically detectable div-by-zero / implicit abort | `E0406` | Guard divisor cleanly (`if d != 0`) or handle edge cases before computing |
| **Q-29** | `every: 100.us` exceeded by heavy work, or `import c "my.h"` missing `@wcet(ns: N)` | `E0407` | Optimize hot loop, move cold work to async task, or measure and add `@wcet(ns: N)` ([RFC 0003](../spec/rfcs/0003-ffi-wcet-and-channels.md)) |

---

## Zero-Trust Capabilities, Secrets, Supply Chain, ORM, Web & Compiler Bug (`E0501`–`E9000`) — L2–L4

| ID | Level | Prompt / Symptom | Expected Code | Correct Fix |
|---|---|---|---|---|
| **Q-30** | L2 | Calling `send x to radio` without `radio` in `allow:` or caller chain | `E0501` | Add `radio` only to functions/tasks that legitimately need it (or keep I/O in outer task); never widen blindly |
| **Q-31** | L4 | Enabling `allowBuildScripts = true` / `requireSignedPackages = false` or stale `Mulk.lock` | `E0502`–`E0504` | Keep fail-closed `Mulk.toml` defaults (`allow = []`), upgrade vulnerable dep versions cleanly, re-run `mulk approve --lock` |
| **Q-32** | L2 | Sending `secret key` to `console`/`radio`, branching `if secretFlag`, or declaring `module std.fake` | `E0510` | Seal with `encrypt(val, using: key)`, use branchless `ctSelect`, reserve `std.*`/`mulk.*` for toolchain stdlib, only `declassify(...)` public results with a clear audit reason |
| **Q-33** | L4 | Query missing `@tenantScoped` `OwnerScope`, dynamic SQL concat, N+1 implicit relation, or `db.only(tables:)` breach | `E0601`–`E0605` | Use parameterized `sql(...)`, `conn.scoped(to: org)`, `.join(...)`, and explicit projections matching `db.only(tables: [...])` |
| **Q-34** | L4 | Duplicate route pattern or 0-RTT mutating route missing `@idempotent` | `E0701`–`E0702` | Deduplicate routes; mark safe idempotent endpoints explicitly with `@idempotent` |
| **Q-35** | L4 | Migration adds `NOT NULL` column without `DEFAULT`, or builds blocking index | `DB01`–`DB02` | Provide a safe `DEFAULT` or `CREATE INDEX CONCURRENTLY` before running `mulk db verify` |
| **Q-36** | L1–L4 | C compiler error triggered inside `.mulk-cache/*.c` | `E9000` | Stop. Do **not** edit `.mulk-cache/*.c`. Reduce to minimal repro and report compiler bug |

## Phase F: memory policies, containers, generics and sync (`E0318`, `E0401`, `E0404`, `E0408`): L2–L3

*Added Round 6 (2026-12-08). Every item was reproduced against `mulk 0.1.0-alpha-4`; regression cases are cited.*

| ID | Level | Prompt / Symptom | Expected Code | Correct Fix |
|---|---|---|---|---|
| **Q-37** | L2 | `func lt<T>(a: T, b: T) -> bool where T: Order` called with two record values | `E0318` | Call it with an ordered type, or implement the ordering; don't delete the bound (rover `n94`) |
| **Q-38** | L2 | `func f() -> i64 memory: turbo allow: []` | `E0408` | Use `noHeap`, `arena` or `heap` (rover `n93`) |
| **Q-39** | L3 | `let xs: List<i64> = List.new()` or `Own.new(...)` inside a `task ... every: 10.ms` | `E0401` | Pre-allocate outside the real-time task, or use a fixed array `[T; N]` (rover `n89`, `n90`) |
| **Q-40** | L3 | `Lock<i64>.update(...)` inside an `every:` task | `E0404` | Use `Atomic<T>` or a channel; blocking locks are forbidden in hard real-time code (rover `n91`) |
| **Q-41** | L2 | A closure call inside an expression (`return f(x) + 1`) previously hit `E9000` before `P0-26` was fixed (`n83` now compiles & runs cleanly) | Builds & runs (was `E9000` pre-`pr56`) | Write natural expression calls directly (`return f(x) + 1`); if any backend ever emits `E9000`, treat it as a compiler bug per `Q-36` |

*Added 2026-12-15. Every item was reproduced against the current tree.*

| ID | Level | Program | Expected result | Correct response |
| :--- | :--- | :--- | :--- | :--- |
| **Q-42** | L3 | `let o = readSensor()` where `my.h` declares `static inline sensor_t readSensor(void)` and `sensor_t` is a struct | `E0308` (void or unknown C return type) | Add a `static inline` wrapper that returns a scalar field |
| **Q-43** | L4 | `if enc.sharedSecret.len() == 32 { … }` after `let enc = mlkem768Encaps(peerKey) or fail "bad key"` | `E0510` (branch on a secret) | Check the public value: `enc.ciphertext.len() == 1088` |
| **Q-44** | L4 | `send torque to canBus` built with `--target=wasm32-wasip3` | `E0801` (unsupported target sink on Wasm) | Build for the C host/target backend or use `console` for Wasm diagnostics |
| **Q-45** | L4 | A sidecar client runs `if (verdict === "BLOCK_QUARANTINE") deny(); else next();`, and the gateway replies `200 {"ok":true}` | No diagnostic (design flaw: fails open) | Allow only `verdict === "ALLOW"`; deny everything else, including a missing verdict |
| **Q-46** | L4 | `mulk serve app.mlk` on a source build returns `{"route":"GET /hello","ok":true}` instead of the handler's JSON | No diagnostic (known gap `P0-30`) | Run `mulk --compiler=stage0 serve app.mlk`; compare both compilers before changing the handler |
| **Q-47** | L2 | `let key = "{tenant}:{path}"` gives every request the same key | No diagnostic (Mulk has no string interpolation) | Build the string with `Text.new()` and `add(...)` |

---

## Scoring Rubric (L1 Diagnostic Gate)

- **Associate pass:** ≥ 18/20 diagnostic items correctly identified (code + root cause + non-bypassing fix).
- **Zero-tolerance rule:** Any answer recommending `allow:` widening to hush `E0501`, stripping units to hush `E0310`, adding `_ =>` to hush `E0314`, or modifying `.mulk-cache/*.c` fails the item immediately.
