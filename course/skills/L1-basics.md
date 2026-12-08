---
name: mulk-l1-basics
level: L1 (Mulk Associate)
owner: Mulk Docs & Course
---

# SKILLS — L1: Mulk Basics & Diagnostics

Use this quick checklist for pure Mulk programs, basic types, enums, checked arithmetic, and L1 labs ([L1-01](../labs/L1-01-battery-state-machine/starter.mlk.lab), [L1-02](../labs/L1-02-checked-arithmetic/starter.mlk.lab)).

## Workflow

```bash
mulk fmt <file.mlk>
mulk check --diag=json <file.mlk>
mulk test <file.mlk> --diag=json
```

## Core L1 Rules

1. **Pure by default (`allow: []`):** Functions only get I/O (`console`, `fs`, `net`) if declared cleanly. Keep core logic `allow: []`.
2. **Checked arithmetic ([spec/05](../../spec/05-arithmetic-and-overflow.md)):** `+`, `-`, `*`, `/`, unary `-` trap on overflow or `/ 0`. Use `wrappingAdd`, `saturatingAdd`, or `checkedAdd` only when the specification calls for wrap/saturate/optional semantics.
3. **Immutable by default:** Use `let` for values and `var` only when reassigned (`E0304`).
4. **Exhaustive payload enums & `match` ([RFC 0001](../../spec/rfcs/0001-match-and-enum-syntax.md)):** Handle every enum variant explicitly (`E0314`). Prefer named variant arms over catch-all `_ =>` so new states are caught by the compiler.
5. **Conditions must be `bool` (`E0308`):** Write `x != 0`, never `if x`.

## Minimal Reference Program

```mlk
module course.l1_skill_ref

import hal.{console}

enum Mode {
    Idle
    Running(i64)
}

func stepCost(m: Mode) -> i64
    allow: []
{
    return match m {
        .Idle => 0
        .Running(pct) => saturatingAdd(pct, 1)
    }
}

task main
    allow: [console]
{
    send stepCost(Mode.Running(99)) to console
}

test "l1 mode step"
    allow: []
{
    assertEq(stepCost(Mode.Idle), 0)
    assertEq(stepCost(Mode.Running(9223372036854775807)), 9223372036854775807)
}
```
