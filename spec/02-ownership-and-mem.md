# `02` — Ownership, Borrowing & Memory Model (`v0.1`)

> **Status:** Normative (`0.1.0-alpha-4`) · **Related:** [spec/03](03-zero-trust-security.md) · [spec/04](04-robotics-and-ai.md) · [spec/05](05-arithmetic-and-overflow.md)

---

## 1. Zero Garbage Collection & Deterministic Lifetimes

Mulk has **no runtime garbage collector** and **no implicit heap allocations**. Every value has a single owning binding determined at compile time, and resources (`secret` keys, channels, sockets, arenas) clean up deterministically at scope exit or explicit `.close()`.

---

## 2. The Three Ownership Modes

| Keyword | Semantics | Aliasing & Mutability Rule | Diagnostic |
|---|---|---|---|
| **`read`** | Immutable shared borrow | Multiple concurrent `read` borrows permitted; cannot coexist with `edit` or `take` | `[E0302]` |
| **`edit`** | Exclusive mutable borrow | Strictly one active `edit` borrow; writes back in place; requires `var` binding | `[E0303]`, `[E0304]` |
| **`take`** | Linear ownership move | Transfers ownership out of the binding; any subsequent read/edit/move is rejected | `[E0301]` |

- Call sites must spell `read`, `edit`, and `take` explicitly when calling functions with non-value parameters (`bump(edit pkt, 2)`, `inspect(read pkt)`, `consume(take pkt)`).
- Inside `parallel { ... }` and `race { ... }`, conflicting cross-branch shared-variable writes (`var x` mutated concurrently) are rejected at compile time with `[E0303]`.

---

## 3. Bindings (`let` vs `var`), Copy Semantics & Fixed Arrays

- `let x = ...` creates an **immutable** binding; reassigning `x = ...` or taking `edit x` fails with `[E0304]`.
- `var x = ...` creates a **mutable** binding.
- Scalar primitives (`i8`..`i64`, `u8`..`u64`, `f16`..`f64`, `bool`, unit values) copy on value assignment unless explicitly moved with `take`. Non-copy handles, `secret` bindings, and structs owning handles follow move-on-`take` linearity.
- Fixed-size arrays `[T; N]` (including `read`/`edit` parameters such as `read xs: [i64; 8]`) enforce compile-time constant index bounds where statically known (`[E0316]`) and trap on out-of-bounds dynamic indexing at runtime.

---

## 4. `StaticArena`, `memory: noHeap` & Secret Zeroization

- Functions or tasks annotated with `memory: noHeap` (or periodic `every:` tasks) execute strictly on the call stack, static BSS buffers, or fixed-capacity pools/`StaticArena<N>`.
- Any dynamic heap allocation (`alloc`, `Box`, `Vec`, `heap`) reachable from `memory: noHeap` fails at compile time with `[E0401]`.
- `secret` buffers and AEAD key material are automatically zeroed (`explicit_bzero` / `memset_s`) when their owning C scope exits.
