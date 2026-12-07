# Guarantee Rover (`examples/guarantee_rover`)

An end-to-end acceptance project owned by the Principal Architect. It checks that Mulk's safety guarantees hold **across modules, at build time and at run time**, not only in single-file unit tests. Every review round re-runs it; see [feedback.md](../../feedback.md) §6.

## Positive program (must build, run and pass its tests)

| File | Exercises |
|---|---|
| [nav.mlk](nav.mlk) | SI unit scaling (`1.0.km + 250.0.mm == 1000.25` m), `edit` record parameters writing through to the caller, payload enums with exhaustive `match` bindings, guarded division |
| [link.mlk](link.mlk) | A module that needs `radio` (callers must declare it transitively), real ChaCha20-Poly1305 sealing via `std.crypto`, explicit audited `declassify(expr, "reason")` |
| [vault.mlk](vault.mlk) | *(Round 3)* Real ChaCha20-Poly1305 `encrypt`/`decrypt` (`Sealed<T>`) sent over radio, round-trip with an audited `declassify`, explicit `wrappingAdd` / `saturatingAdd` |
| [main.mlk](main.mlk) | Two periodic tasks (`every: 10.ms`, `every: 20.ms`) that both run; `secret` key handling; six native `test` blocks |

## Negative suite (must be rejected or trap)

`negative/*.mlk.neg` holds programs the compiler must **refuse**, or that must **trap** at runtime. They use the `.mlk.neg` extension so `mulk test examples` and `mulk ci` never pick them up. Each file's first line states the expectation:

| Header | Meaning |
|---|---|
| `// expect-reject: E0xxx` | build fails with that diagnostic code |
| `// expect-reject: any` | build fails with a **Mulk** diagnostic (`error[E…]`), never a clang error |
| `// expect-runtime-fail` | builds, then traps (non-zero exit) |
| `// expect-build-ok` | builds and exits 0 |
| `// expect-output-excludes-line: TEXT` | builds and runs, and no output line starts with `TEXT` |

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

The script exits non-zero while any guarantee is broken.

| Round | Result | Failing cases |
|---|---|---|
| 2 | 15 passed, 7 failed | n07, n12, n13, n16, n18, n19, n20 |
| 3 | 32 passed, 10 failed | n21–n28, n30, n31 (all new Round 3 cases); every Round 2 case now passes |
| 3 (alpha-4) | 42 passed, 0 failed | all Round 3 cases fixed by the team |
| 4a | 42 passed, 6 failed | n40 (P0-16), n41 (P0-17), n42 (P0-19 secret record field leak), n43 (P1-20 literal ignores `limit`), n44 + n45 (P0-18 channel slots / `close`), all found while building `course/labs` |
| 4a (P0 closure) | 48 passed, 0 failed | all Round 4a cases (`n40`–`n45`) fixed & verified (`pr30`–`pr34` added to `architect_probes.rs`) |
