# Guarantee Rover (`examples/guarantee_rover`)

An end-to-end acceptance project owned by the Principal Architect. It checks that Mulk's safety guarantees hold **across modules, at build time and at run time**, not only in single-file unit tests. Every review round re-runs it; see [feedback.md](../../feedback.md) §6.

## Positive program (must build, run and pass its tests)

| File | Exercises |
|---|---|
| [nav.mlk](nav.mlk) | SI unit scaling (`1.0.km + 250.0.mm == 1000.25` m), `edit` record parameters writing through to the caller, payload enums with exhaustive `match` bindings, guarded division |
| [link.mlk](link.mlk) | A module that needs `radio` (callers must declare it transitively), real ChaCha20-Poly1305 sealing via `std.crypto`, explicit audited `declassify(expr, "reason")` |
| [vault.mlk](vault.mlk) | *(Round 3)* Real ChaCha20-Poly1305 `encrypt`/`decrypt` (`Sealed<T>`) sent over radio, round-trip with an audited `declassify`, explicit `wrappingAdd` / `saturatingAdd` |
| [thermal.mlk](thermal.mlk) | *(Round 5)* Affine temperatures: `TempC + DeltaC`, `toKelvin`, unit algebra `(payload / 1.0.kg) * 100.0.ms` |
| [registry.mlk](registry.mlk) | *(Round 5)* Boundary schema with `Email`, `Port`, `limit`, a `secret` field, cross-field `ensure` and `tryParse` fallback |
| [buffers.mlk](buffers.mlk) | *(Round 5)* Fixed-size arrays with `read`/`edit`, a bounded `channel(2)` with counted drops via `ch.send` and explicit `close()` |
| [fleet.mlk](fleet.mlk) | *(Round 6)* Phase F across a module boundary: `List`/`Map`/`Set`/`Text`, `Own<T>` freed in `always`, `always`/`onFail` on a `throws` function, a capturing closure argument, generic `enum Reading<T>`, `where T: Order`, a trait impl, and `Atomic`/`Lock` updated from two `parallel` branches. Run once from the one-shot `fleet` task |
| [differential/](differential/) | *(Round 5–6)* Built by both the C and the LLVM backend; outputs must be identical: `llvm_core.mlk` (records, `edit`, enums, loops), `llvm_phase_f.mlk` (Own, generic enum with a record payload, `List<record>`, `Result`, closures) and `llvm_traps.mlk.diff` (checked arithmetic must trap; the `.diff` extension keeps `mulk test` from running it) |
| [main.mlk](main.mlk) | Two periodic tasks (`every: 10.ms`, `every: 20.ms`) that both run, plus a one-shot `boot` task that must run exactly once; `secret` key handling; six native `test` blocks |

## Negative suite (must be rejected or trap)

`negative/*.mlk.neg` holds programs the compiler must **refuse**, or that must **trap** at runtime. They use the `.mlk.neg` extension so `mulk test examples` and `mulk ci` never pick them up. Each file's first line states the expectation:

| Header | Meaning |
|---|---|
| `// expect-reject: E0xxx` | build fails with that diagnostic code |
| `// expect-reject: any` | build fails with a **Mulk** diagnostic (`error[E…]`), never a clang error and never `E9000` (an internal compiler error is a bug, not a rejection) |
| `// expect-runtime-fail` | builds, then traps (non-zero exit) |
| `// expect-build-ok` | builds and exits 0 |
| `// expect-output-excludes-line: TEXT` | builds and runs, and no output line starts with `TEXT` |
| `// expect-reject-or-runtime-fail` | either rejected with a Mulk diagnostic, or builds and traps (non-zero exit); exit 0 fails |
| `// expect-reject-or-output: LINE` | either rejected with a Mulk diagnostic, or builds, runs and prints `LINE` (the correct answer); a silent wrong answer fails |

Fixtures that other cases import live in `negative/fixtures/`. Lines marked `// GAP (Round N)` are open compiler gaps tracked in feedback.md. Lines marked `// Regression` lock in a fix.

The `negative/spoof/` folder holds an attacker-style project whose own folder is named `std/crypto`. It checks that `@declassifies` trust cannot be gained by choosing a folder name.

## Run

```bash
cargo build --release --manifest-path stage0/Cargo.toml
```

```bash
bash examples/guarantee_rover/verify.sh
```

```bash
./stage0/target/release/mulk test examples/guarantee_rover
```

The script also prints which `std/` root the toolchain trusts. If `MULK_HOME` points at an installed copy that differs from the repo's `std/`, it warns, because results then reflect the installed copy.

Round 6 also rebuilds the rover's generated C with `-fsanitize=address,undefined` and runs it for 3 ticks. Any sanitizer report fails the gate.

The script exits non-zero while any guarantee is broken.

| Round | Result | Failing cases |
|---|---|---|
| 2 | 15 passed, 7 failed | n07, n12, n13, n16, n18, n19, n20 |
| 3 | 32 passed, 10 failed | n21–n28, n30, n31 (all new Round 3 cases); every Round 2 case now passes |
| 3 (alpha-4) | 42 passed, 0 failed | all Round 3 cases fixed by the team |
| 4a | 42 passed, 6 failed | n40 (P0-16), n41 (P0-17), n42 (P0-19 secret record field leak), n43 (P1-20 literal ignores `limit`), n44 + n45 (P0-18 channel slots / `close`), all found while building `course/labs` |
| 4a (P0 closure) | 48 passed, 0 failed | all Round 4a cases (`n40`–`n45`) fixed & verified (`pr30`–`pr34` added to `architect_probes.rs`) |
| 5 | 62 passed, 9 failed | `llvm-differential` (P1-24), n52 + n53 (P0-20 secret → plain param), n54 (P0-21 array length), n55 (P0-22 two producers on SPSC), n56 + n57 (P0-23 argument labels), n58 (P1-22 computed `limit`), n59 (P1-23 returned channel) |
| 6 | 79 passed, 35 failed | n52–n59 (all Round 5 items still open); `llvm-differential-llvm_phase_f`, `llvm-differential-llvm_traps` (P1-24); n65, n66, n68, n102 (P0-24 memory lifetimes); n67 (P0-25 `List` data race); n69–n75 (P0-20 taint through containers, closures and traits); n78–n86, n101 (P0-26 `E9000` in clang); n76, n77 (P1-26 silent narrowing/wrap); n87 (P1-27 capability laundering through closures). Regression locks n88–n100 pass |
| 6 (closure) | 114 passed, 0 failed | all Round 5 and Round 6 cases fixed by the team (`pr56`, RFCs 0004–0006); re-verified by the Principal Architect on 2026-12-10 |
