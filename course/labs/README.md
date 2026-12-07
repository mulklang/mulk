# Mulk course labs

Hands-on labs for the [Mulk Professional Engineer curriculum](../README.md). Each lab is a **broken starter program**. You fix it so it compiles, behaves as specified, and still keeps its safety guarantees. A script grades the result. Multiple-choice answers don't count here; a lab passes only when the program does.

Verified against `mulk 0.1.0-alpha-4` on 2026-12-07 (`bash course/labs/grade.sh --selfcheck`: 11 labs, 0 problems).

## How to take a lab

```bash
cp course/labs/L1-01-battery-state-machine/starter.mlk.lab my_l101.mlk
```

```bash
mulk check my_l101.mlk
```

Edit the file and re-run `mulk check` until it reports 0 errors. Then grade it:

```bash
bash course/labs/grade.sh L1-01 my_l101.mlk
```

**Multi-file and project labs.**
- **L2-04:** copy its `support/fleet/` folder next to your file. The grader does the same.
- **L4-02:** this is a whole package. Copy the folder, fix it, and grade the folder:

```bash
cp -R course/labs/L4-02-supply-chain-policy/project my_l402
```

```bash
bash course/labs/grade.sh L4-02 my_l402
```

Starter files use the `.mlk.lab` extension so `mulk ci` and `mulk test` never pick up the intentionally broken code. The header comment in each starter states the requirements. Read it before fixing anything.

## What the grader checks

| Check | Why |
|---|---|
| `mulk fmt --check` | One canonical style |
| `mulk check`: 0 errors | The program is accepted by every analysis |
| **Official tests**: the starter's `test` blocks are appended to your file and must pass | Deleting or weakening tests doesn't pass |
| Your file still has the required number of `test` blocks | Tests are part of the work |
| `expect-output` lines from a real run | Behaviour, not just compilation |
| `forbid` / `require` / `max-count` constructs | You fixed the cause, not the symptom (no extra `declassify`, no deleted `transform`, no `while` in real-time code) |
| `allow-max` capabilities | Silencing `E0501` by widening `allow:` fails |

## Labs

| Lab | Level | Seeded problems | You learn to… |
|---|---|---|---|
| [L1-01 Battery state machine](L1-01-battery-state-machine/starter.mlk.lab) | Associate | `E0304` `E0305` `E0308` `E0314` `E0501` | Read diagnostics; fix mutability, typos, non-`bool` conditions, non-exhaustive `match` and missing capabilities without a wildcard arm |
| [L1-02 Checked arithmetic](L1-02-checked-arithmetic/starter.mlk.lab) | Associate | Runtime overflow trap and division by zero | Choose `wrappingAdd` vs `saturatingAdd` vs a guard from a requirement ([spec/05](../../spec/05-arithmetic-and-overflow.md)) |
| [L2-01 Ownership](L2-01-ownership/starter.mlk.lab) | Engineer | `E0301` `E0302` `E0303` `E0304` | Fix call sites, not signatures: `read`/`edit`/`take`, aliasing and use-after-move |
| [L2-02 Units and frames](L2-02-units-and-frames/starter.mlk.lab) | Engineer | `E0311` `E0310`×2 `E0313` | Correct the physics: unit suffixes, dimensional algebra, `transform` between frames. One error appears only after another is fixed |
| [L2-03 Secrets and AEAD](L2-03-secrets-and-aead/starter.mlk.lab) | Engineer | `E0510`×2 `E0501` `E0308` | Keep a PIN out of every output, compare in constant time (`ctDiffU64`), seal with `encrypt`, declassify only the public verdict, exactly once |
| [L2-04 Modules and imports](L2-04-modules-and-imports/starter.mlk.lab) | Engineer | `E0510` `E0290` `E0306`, then `E0501` | Reserved namespaces, fail-closed imports, transitive capabilities across modules |
| [L3-01 Real-time budget](L3-01-realtime-budget/starter.mlk.lab) | Professional | `E0402` `E0403` `E0407` | Meet a 1 kHz deadline: bounded loops, no recursion, move heavy work out of the `every:` task (without slowing the loop) |
| [L3-02 Bounded channels](L3-02-bounded-channels/starter.mlk.lab) | Professional | `E0404`×2 `E0402`, plus silent message loss | No `parallel`/`wait` in deterministic code; non-blocking `latest ch.tryRecv() or`; count drops with `ch.send(x)` instead of `send x to ch` |
| [L3-03 Boundary schemas](L3-03-boundary-schemas/starter.mlk.lab) | Professional | `E0317` `E0308`, plus parse-without-check and a missing invariant | Parse, don't validate: `limit`, cross-field `ensure`, always `check` before `parse` |
| [L4-01 Tenant isolation](L4-01-tenant-isolation/starter.mlk.lab) | Enterprise Architect | `E0601` `E0602` `E0603` `E0604` | Compile-time multi-tenancy: `conn.scoped(to: org)`, least-privilege `db.only(tables:)`, valid projections and foreign keys, no `@systemAdmin` escape |
| [L4-02 Supply-chain policy](L4-02-supply-chain-policy/lab.directives) (project) | Enterprise Architect | `E0502` (then `E0503`) | Secure `Mulk.toml` defaults, respond to a dependency advisory by upgrading (not by granting `net`), re-lock after review |

Answer keys are in [answers/](answers/). Instructors: try a lab before opening its key.

## Known compiler issues that affect labs (`0.1.0-alpha-4`)

These are tracked in [feedback.md](../../feedback.md). The labs are designed around them, so you won't hit them while doing the labs as written.

| Issue | Effect | Workaround used in the labs |
|---|---|---|
| **P0-16** An unused `match` payload binding (even `_`) passes `mulk check` but fails the C build with `E9000` | `Charging(p) => "Charging"` doesn't build | Use every binding you name (L1-01 returns `p`) |
| **P0-17** Only `Meters`, `Radians` and `NewtonMeters` work as parameter or return types. `Seconds`, `Kilograms`, `Volts` and others fail with `E9000` | `func f(t: Seconds)` doesn't build | Use unit literals inside the body (`250.0.ms`) and `Meters` in signatures (L2-02) |
| **P1-16** Array parameter types (`[i64; 8]`) don't parse (`E0202`) | Arrays can't be passed to functions | Keep the fixed window inside the task (L3-01) |
| **P1-17** A plain `task main` runs again on every tick when the program also has `every:` tasks | The "one-off" calibration in L3-01 prints once per tick | The grader only checks that the line appears |
| **P0-18** Channels are never freed: 64 global slots, then `channel()` silently returns a dead channel. `ch.close()` fails with `E9000` | A channel created per tick stops working after 64 ticks | L3-02 creates channels in a function that runs only a few times |
| **P0-19** `secret` record fields are not tainted: `send r.apiToken to console` prints the token | The compiler won't stop the leak in L3-03 | The grader forbids it textually; never send secret fields |
| **P1-19** `send x to ch` silently drops the value when the channel is full | Data loss with no signal | L3-02 teaches `ch.send(x)` (returns `false` when full) |
| **P1-20** Record literals ignore field `limit` clauses | `Reg { rateHz: 5000 }` compiles despite `limit 1..2000` | L3-03 validates through `check` |
| **P1-21** `parse` on invalid JSON returns zero values instead of failing | Unchecked input looks valid | L3-03 requires `check` before `parse` |

## For maintainers

- `bash course/labs/grade.sh --selfcheck` checks that every starter fails with **exactly** its declared codes (or traps, for `expect-starter-runtime-fail`) and that every answer key passes full grading. Run it on every compiler change. If a starter's codes change, a diagnostic changed. Update the lab and [SKILLS.md](../../SKILLS.md) §5 together.
- New lab: create `course/labs/LX-NN-name/starter.mlk.lab` with directives (see the top of [grade.sh](grade.sh)) and `answers/LX-NN.mlk`, then run the self-check.
