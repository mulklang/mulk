# `00` — Constitutional Design Laws (Frozen `v0.1`)

These six laws are permanently frozen before Line 1 of `stage0`. Every lexer, parser, semantic pass, and codegen decision must obey them.

## The Six Laws

1. **One-Sight Legibility:** Any engineer—human or AI—must be able to glance at a `.mlk` block and immediately see what it does, what hardware/network capabilities it can touch, and what timing/memory bounds the compiler guarantees.
2. **Everyday English Vocabulary (Under 30 Core Keywords):** Reject punctuation soup (`'a`, `::<>`, `&mut`, `*const`). Use clear English words inside explicit `{ }` blocks with dot-path notation (`.`).
3. **Zero Macros & Zero Hidden Control Flow:** No text or token macros, no hidden operator overloading, no implicit type coercions, and no deep OOP inheritance trees. What is visible on screen is literally what executes.
4. **Zero Ambient Authority (Pure by Default):** No function or imported dependency has access to the network, filesystem, environment variables, clock, or hardware unless explicitly granted via `allow`.
5. **Zero Garbage Collection & Zero Hidden Heap:** Deterministic compile-time ownership (`read`, `edit`, `take`) and explicit arena/stack allocation guarantee flat P99 tail latency.
6. **Complexity Lives in the Compiler, Never in the Syntax:** `mulkc` carries the heavy lifting—ownership inference, SIMD/NPU kernel lowering, constant-time assembly verification, and static WCET cycle counting.

## Frozen Core Keyword Table (29 Keywords)

| Category | Keywords |
| :--- | :--- |
| **Modules & Declarations** | `module`, `import`, `task`, `func`, `record`, `enum` |
| **Bindings & Ownership** | `let`, `var`, `read`, `edit`, `take` |
| **Task Contracts & Zero-Trust** | `every`, `memory`, `allow`, `secret`, `requires`, `ensures` |
| **Dataflow & Control** | `latest`, `or`, `send`, `to`, `if`, `else`, `match`, `for`, `in`, `return` |
| **Literals** | `true`, `false` |

## Diagnostic Code Ranges (Reserved)

* `E01xx` — Lexical errors (unterminated comments/strings, invalid UTF-8, malformed numeric/unit literals)
* `E02xx` — Syntax / grammar errors
* `E03xx` — Type, ownership (`read`/`edit`/`take`), and dimensional unit errors
* `E04xx` — Hard real-time 7-rule verifier (`noHeap` `[E0401]`, bounded loops `[E0402]`, recursion `[E0403]`, blocking locks `[E0404]`, syscalls `[E0405]`, implicit aborts `[E0406]`, WCET `[E0407]`)
* `E05xx` — Zero-trust security passes (`allow` capability violation `[E0501]`, `secret` taint leak/branch `[E0510]`)
