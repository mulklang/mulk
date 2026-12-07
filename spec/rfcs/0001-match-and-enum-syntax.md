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

### 2. Match Arms (Expression & Block Forms)
Inside `match expr { ... }`, arms follow `<pattern>[(bindings...)] => <body_expr_or_block>`, separated optionally by commas or newlines:
- **Expression arm:** `.drive(mm) => mm / 10,` (comma optional)
- **Statement-block arm:** `.circle(r) => { send r to console }` (block arms may contain statements such as `let`, `send`, `if`, etc., and do not require commas)

### 3. Canonical Formatting (`mulk fmt`)
- Expression match arms emit comma-separated canonical formatting (`pat => expr, ...`).
- Block match arms (`pat => { ... }`) emit braced indented blocks without trailing commas.
