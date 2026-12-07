# Chapter 1: One-Sight Syntax, Types, Control Flow & Native Tests

Mulk is designed for **One-Sight Legibility**: every function, permission, and control-flow path is explicit without macros or hidden side effects.

## Modules & Imports

```mlk
module app.hello

import std.math.{clamp, sqrt}
import std.core.str.{strEq, parseI64}
import hal.{console}
```

## Bindings, Records, Optionals & Enums

- `let` creates immutable bindings (`[E0304]` forbids mutation); `var` creates mutable bindings.
- Record literals use brace initialization validated at compile time (`[E0309]`):

```mlk
record Endpoint {
    host: str
    port: i64
}

func defaultEndpoint() -> Endpoint
    memory: noHeap
    allow: []
{
    return Endpoint { host: "127.0.0.1", port: 8080 }
}
```

- Optionals (`T?`, `some(v)`, `none()`, `??`, `if let`, `?.`) compile cleanly without null-pointer exceptions.
- Algebraic `enum` + `match` requires exhaustive arms (`[E0314]`).

## Loops & Control Flow

- Bounded range loops (`for i in 0..<N`, `for i in 1..=N`) are statically bounded and permitted inside hard real-time (`every:` / `memory: noHeap`) tasks.
- General `while` loops with `break` and `continue` are supported in standard `func` / `task` / `test` blocks (`[E0320]` rejects `break`/`continue` outside loops; `[E0402]` rejects unbounded `while` in `noHeap` real-time tasks).
- Dynamic array/tensor indexing emits `mulk_bounds_check` runtime traps when bounds cannot be proved statically.

## Polymorphic Generics & `trait` / `impl`

Mulk monomorphizes generic functions (`func id<T>(x: T) -> T`) per concrete argument type cleanly during code generation, and enforces `trait` completeness (`[E0318]`) and `impl` method signatures (`[E0306]`, `[E0307]`).

## Built-In Unit Testing

Write first-class `test` blocks with `assert` / `assertEq` directly alongside code or inside `tests/`:

```mlk
test "clamping math behaves" allow: [] {
    assertEq(clamp(50.0, 0.0, 10.0), 10.0)
    assert(sqrt(25.0) == 5.0)
}
```

Run tests natively with:

```bash
mulk test tests/
mulk test --diag=json examples/first_loop.mlk
```
