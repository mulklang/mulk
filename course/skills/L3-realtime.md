---
name: mulk-l3-realtime
level: L3 (Mulk Professional Engineer)
owner: Mulk Docs & Course
---

# SKILLS — L3: Hard Real-Time, Channels, FFI WCET & Boundary Schemas

Use this guide for `every:` real-time control loops, bounded SPSC `Channel`, `@wcet(ns: N)` C FFI ([RFC 0003](../../spec/rfcs/0003-ffi-wcet-and-channels.md)), structured concurrency (`parallel`/`race`/`within`/`supervise`), and zero-heap schemas ([L3-01](../labs/L3-01-realtime-budget/starter.mlk.lab)–[L3-03](../labs/L3-03-boundary-schemas/starter.mlk.lab)).

## Core L3 Rules

1. **The 7-Rule Real-Time Verifier (`every:` / `memory: noHeap`):**
   - No heap allocation (`E0401`).
   - Only bounded `for i in 0..<N` loops — no `while` (`E0402`).
   - No direct/mutual recursion (`E0403`).
   - No blocking locks, `sleep`, `parallel`, `race`, or `supervise` (`E0404`). Keep `parallel`/`race`/`supervise` in supervisory/non-RT tasks!
   - No blocking I/O syscalls (`E0405`); stream telemetry via wait-free SPSC `Channel`.
   - Avoid static traps (`E0406`) and keep total `WCET_est <= every:` period (`E0407`).
2. **C FFI WCET Bounds ([RFC 0003](../../spec/rfcs/0003-ffi-wcet-and-channels.md)):**
   - Every user `import c "..."` reachable from an `every:` task requires `@wcet(ns: N)`. Measure honestly rather than guessing a tiny value.
   - Return types are read from the header (scalars, `enum`, `const char*`, `typedef` aliases). Using a `void` or struct return as a value is `E0308`.
3. **Wait-Free Channels (`Channel`):**
   - `send val to ch` traps cleanly on full/closed rings so telemetry isn't silently lost.
   - Inside non-blocking `every:` loops that must count or drop gracefully, call `ch.send(val) -> bool` and read with `latest ch.tryRecv() or fallback`.
4. **Structured Concurrency Safety:**
   - Conflicting shared writes across `parallel`/`race` branches trigger `E0303`.
   - `race` cancels losing work cleanly (`raceWinner()`, `raceCancelled()`); `within:` tracks atomic deadline status (`withinOk()`); `supervise` restarts faulted child workers in isolated processes (`superviseRestarts()`).
5. **Parse, Don't Validate:**
   - Validate untrusted input at the boundary with `check` / `parse` / fallible `tryParse(Record, input) -> Record?` and enforce invariants with `limit` / `ensure`. Never print `@encrypted` or `secret` record fields.

## Minimal Reference Program

```mlk
module course.l3_skill_ref

import hal.{console}

func stepFilter(x: i64) -> i64
    memory: noHeap
    allow: []
{
    var sum: i64 = 0
    for i in 0..<4 {
        sum = sum + x + i
    }
    return sum
}

task main
    allow: [console]
{
    let ch = channel(4)
    let pushed = ch.send(stepFilter(10))
    let got = latest ch.tryRecv() or 0
    if pushed {
        send got to console
    }
}

task control
    every: 5.ms
    memory: noHeap
    allow: [console]
{
    send stepFilter(1) to console
}
```
