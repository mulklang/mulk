# RFC 0001 — `enum` and `match` Syntax (`P1-2`)

- **Status:** Accepted (`0.1.0-alpha-2`)
- **Motivation:** Support both compact single-expression arms and multi-statement block arms cleanly while allowing either newline-separated or comma-separated variants and match arms without syntax surprise.

## Specification

### 1. Enum Variant Separators
Inside `enum Name { ... }`, variants may be separated by **either** commas or newlines (optional trailing comma allowed):

```mlk
enum Command {
    drive(distanceMm: i64),
    turn(milliDeg: i64),
    stop
}
```

Unit (zero-payload) variants (`Cmd.stop`, `Command.stop()`, `.stop`) produce a valid enum value whether written with or without `()`.

### 2. Match Arms (Expression, Block & Newline-Separated Forms)
Inside `match expr { ... }`, arms follow `<pattern>[(bindings...)] => <body_expr_or_block>`:
- **Patterns:** Enum variants may be written shorthand with a leading dot (`.Drive(mm)`), qualified (`Command.Drive(mm)`), unqualified (`Drive(mm)`), or wildcard (`_`). Duplicate variant arms and binding arity mismatches fail at compile time (`[E0314]`).
- **Expression arm (newline- or comma-separated):**
  ```mlk
  let res = match cmd {
      .Drive(mm) => mm / 10
      .Turn(md) => md / 100
      .Stop => 0
  }
  ```
  When parsing the expression body of an arm, a subsequent line starting with `.Ident =>` or `.Ident(...) =>` terminates the current arm expression rather than being parsed as postfix member access on the expression (`is_dot_match_arm_ahead` / `in_match_arm_expr`, verified by `n28` & `pr27`). Commas between expression arms are optional.
- **Statement-block arm:** `.Circle(r) => { send r to console }` — block arms may contain statements (`let`, `send`, `if`, `return`, etc.) and do not require trailing commas.

### 3. Canonical Formatting (`mulk fmt`)
- `mulk fmt` formats expression match arms separated by `, ` (`pat => expr, next => expr2`) and block match arms (`pat => { ... }`) followed by a space without trailing commas, preserving normalized unqualified/canonical pattern names consistently across parses.
