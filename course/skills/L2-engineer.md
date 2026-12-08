---
name: mulk-l2-engineer
level: L2 (Mulk Engineer)
owner: Mulk Docs & Course
---

# SKILLS — L2: Ownership, Units, Secrets & Multi-Module Code

Use this guide for ownership borrows, SI dimensional/affine units, spatial frames, secrets/AEAD, and multi-module apps ([L2-01](../labs/L2-01-ownership/starter.mlk.lab)–[L2-04](../labs/L2-04-modules-and-imports/starter.mlk.lab)).

## Core L2 Rules

1. **Ownership modes (`read` / `edit` / `take`):**
   - Pass `read x` when inspecting without mutating.
   - Pass `edit x` (on `var x`) when mutating in place without concurrent aliases (`E0302`/`E0303`).
   - Pass `take x` only when transferring ownership permanently (`E0301`).
2. **Physical units & affine temperatures ([RFC 0002](../../spec/rfcs/0002-affine-units.md)):**
   - Never strip typed units (`Meters`, `Radians`, `NewtonMeters`) down to untyped floats.
   - Use `transform(vec, from: FrameA, to: FrameB)` across coordinate frames (`E0313`).
   - Temperatures (`degC`/`TempC`, `degF`/`TempF`) vs increments (`DeltaC`): never add two absolute temperatures (`E0311`); subtract two temps -> `DeltaC`, or add `Temp + Delta`.
3. **Secrets & AEAD (`E0510`):**
   - Keep `secret` values out of output sinks and conditional branches (`if`, `match`).
   - Seal secrets with `encrypt(v, using: key)` (`ChaCha20-Poly1305` `Sealed<T>`), compare secrets with `ctDiffU64`, and use `declassify(expr, "specific audit reason")` **only** on public booleans/status values.
4. **Modules & Capabilities:**
   - User modules must never start with `std.*` or `mulk.*` (`E0510`).
   - Fix `E0290`/`E0306` import failures cleanly; propagate only genuinely needed capabilities up callers (`E0501`).

## Minimal Reference Program

```mlk
module course.l2_skill_ref

import std.units.{Meters}
import hal.{console, radio}

record Leg {
    dist: Meters
}

func extend(edit l: Leg, delta: Meters)
    allow: []
{
    l.dist = l.dist + delta
}

task main
    allow: [console, radio]
{
    var leg = Leg { dist: 2.0.m }
    extend(edit leg, 500.0.mm)
    let secret key = "l2-skill-key-2027"
    let sealed = encrypt(leg.dist, using: key)
    send sealed to radio
    let ok = declassify(decrypt(sealed, using: key) == 2.5.m, "self-check verdict is public")
    send ok to console
}
```
