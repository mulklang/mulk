# RFC 0005 — First-Class Closures (`fn(...) -> ...`), Effect Discipline, and Argument Labels

- **Status:** Accepted (`0.1.0-alpha-4`)
- **Motivation:** Higher-order callbacks (such as synchronized `Lock.update` / `ReadWrite.withWrite`, sort comparators, and generic pipelines) require first-class closure types that preserve Mulk's capability (`allow:`), secret taint (`secret`), and named-parameter soundness guarantees.

## Specification

### 1. Closure Syntax and Lowering (`fn(params) -> Ret => body`)
- Function types use the syntax `fn(T1, T2) -> R` (and `fn(T1) -> void` for unit callbacks).
- Closures (`fn(x: i64) -> i64 => x + base`) capture outer free variables by value into a typed environment struct (`clos_N_Env`) paired with a static trampoline (`MulkFn_* { call, env }`), callable identically from C23 and LLVM IR backends.
- Record fields may hold `fn(...) -> ...` callbacks and be invoked as expressions (`rec.f(arg)` or `rec.f(arg) + 1`).

### 2. Static Typing & Pure-by-Default Effects (`[E0308]`, `[E0501]`, `[E0510]`)
- Type checking validates closure parameter count, parameter types, and return type against the expected `fn(...) -> ...` signature (`[E0308]`).
- Function types without an effect clause default to `allow: []` (pure): passing a closure that exercises undeclared capabilities (such as calling an `allow: [console]` helper) to a pure `fn(...)` parameter is rejected with `[E0501]`.
- Secret taint tracking follows captured `secret` variables into closures and rejects leaking them to unencrypted sinks (`[E0510]`).

### 3. Argument Labels (`func f(a: i64, b: i64)` called with `f(b: 2, a: 1)`)
- Argument labels must name valid parameters of the target function; unknown, duplicate, or out-of-order positional-after-labelled arguments are rejected at compile time with `[E0318]`.
- Valid labelled calls are reordered to parameter declaration order before type/contract checking and code generation across backends.
