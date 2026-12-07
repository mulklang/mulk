# `02` — Ownership, Borrowing & Memory Model (`v0.1`)

## 1. Zero Garbage Collection & Deterministic Lifetimes

Mulk has **no runtime garbage collector** and **no implicit heap allocations**. Every value has a single owning binding determined at compile time, and memory is deterministically reclaimed on scope exit.

## 2. The Three Ownership Modes

| Keyword | Semantics | Aliasing Rule | Diagnostic on Violation |
| :--- | :--- | :--- | :--- |
| **`read`** | Immutable shared borrow | Multiple concurrent `read` borrows permitted; no `edit` or `take` while borrowed | `[E0302]` |
| **`edit`** | Exclusive mutable borrow | Strictly one active `edit` borrow; cannot coexist with `read` or another `edit`; requires `var` binding | `[E0303]`, `[E0304]` |
| **`take`** | Ownership move (linear transfer) | Transfers ownership out of the binding; any subsequent use of the moved binding is rejected | `[E0301]` |

## 3. Bindings (`let` vs `var`)

- `let x = ...` creates an **immutable** binding. Attempting to reassign `x = ...` or pass `edit x` fails with `[E0304]`.
- `var x = ...` creates a **mutable** binding. Only `var` bindings can be reassigned or borrowed with `edit`.
- Primitive scalar copy types (`i32`, `i64`, `u8`, `u64`, `f16`, `f32`, `f64`, `bool`, unit scalars) copy implicitly on value assignment unless explicitly moved with `take`. Non-copy resources (buffers, sockets, DMA handles, `secret` keys, records containing handles) follow strict move-on-`take` semantics.

## 4. `StaticArena` & `memory: noHeap`

- Functions or tasks annotated with `memory: noHeap` execute strictly on the call stack, static BSS buffers, or pre-allocated `StaticArena<N>` regions.
- All dynamic heap primitives (`alloc`, `Box`, `Vec`, `heap`) are forbidden inside `memory: noHeap` (`[E0401]`).
- `secret` values are automatically zeroed (`explicit_bzero` / `memset_s`) when their owning scope exits.
