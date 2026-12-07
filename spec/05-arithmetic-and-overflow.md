# `05` — Arithmetic & Integer Overflow Semantics (`v0.1`)

> Owner: Core Language & Compiler Team  
> Addresses: `P0-7` / `P0-7b`

---

## 1. Integer Widths & Literal Bounds
Mulk provides fixed-width signed and unsigned integer types:

| Type | Bit width | Valid range |
|---|---|---|
| `i8` | 8 | `-128 ..= 127` |
| `i16` | 16 | `-32768 ..= 32767` |
| `i32` | 32 | `-2147483648 ..= 2147483647` |
| `i64` (`Int`) | 64 | `-9223372036854775808 ..= 9223372036854775807` |
| `u8` | 8 | `0 ..= 255` |
| `u16` (`Port`) | 16 | `0 ..= 65535` |
| `u32` | 32 | `0 ..= 4294967295` |
| `u64` | 64 | `0 ..= 18446744073709551615` |

Compile-time check (`E0308`): integer literals assigned, passed, or returned to a typed slot outside that type's representable range are rejected at compile time.

---

## 2. Division & Modulo
- Integer `/ 0`, `% 0`, and floating-point `/ 0.0` are **always trapped** at runtime (`panic: division by zero at line N`, process exits with code `1`).
- `INT64_MIN / -1` **traps** at runtime (`panic: signed integer overflow in '/' at line N`, process exits with code `1`), matching the zero-silent-wrap rule in §3, while `INT64_MIN % -1` evaluates to `0` (exact remainder).

---

## 3. Overflow Policy (`+`, `-`, `*`, unary `-`, narrowing)
Silent C-style wraparound is **not** permitted on standard `+`, `-`, `*`, unary `-`, or narrowing conversions (`i8`, `i16`, `i32`, `u8`, `u16`, `u32`):

1. **Default checked arithmetic:** `+`, `-`, `*`, and unary `-` on integer operands check overflow via compiler overflow intrinsics (`__builtin_add_overflow`, `__builtin_sub_overflow`, `__builtin_mul_overflow`, or exact range checks).
2. **Trap behavior:** On overflow or unsigned underflow, execution terminates deterministically with `panic: ... overflow at line N` on `stderr` and non-zero exit code `1`.
3. **Explicit wraparound / saturation / checked optional APIs:** When wraparound or saturation is intentional (e.g., cryptographic modular subtraction or cyclic counters), authors must opt in explicitly using:
   - `wrappingAdd(a, b) -> i64`, `wrappingSub(a, b) -> i64`, `wrappingMul(a, b) -> i64`
   - `saturatingAdd(a, b) -> i64`, `saturatingSub(a, b) -> i64`, `saturatingMul(a, b) -> i64`
   - `checkedAdd(a, b) -> i64?`, `checkedSub(a, b) -> i64?`, `checkedMul(a, b) -> i64?`

---

## 4. Declassification Trust Model (`P0-9`)
`@declassifies` and standard-library capability trust apply **exclusively** to modules resolved from the toolchain's own canonical `std/` root (`MULK_STD`, `MULK_HOME`, executable sysroot, or `~/.mulk`). User projects declaring `module std.*` or `module mulk.*` are rejected (`E0510`). User code must use explicit `declassify(expr, "reason")` or verified cryptographic primitives (`std.crypto`).
