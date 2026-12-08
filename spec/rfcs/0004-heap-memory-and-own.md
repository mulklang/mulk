# RFC 0004 — Explicit Heap Memory Modes (`memory:`), `Own<T>`, and Scope Cleanup (`always` / `onFail`)

- **Status:** Accepted (`0.1.0-alpha-4`)
- **Motivation:** Safety-critical firmware targets (`memory: noHeap`) must guarantee zero hidden dynamic allocations statically, while server, compiler, and pipeline tasks that opt into `memory: heap` or `memory: arena` need explicit unique heap ownership (`Own<T>`) and deterministic resource cleanup (`always` / `onFail`) without garbage collection.

## Specification

### 1. Module / Task Memory Policies (`memory:`)
- Tasks and functions may declare `memory: noHeap` (hard real-time / zero dynamic allocation), `memory: arena` (scoped fixed-capacity arena allocation via `StaticArena<limit: N>`), or `memory: heap` (explicit heap ownership and growable collections).
- Unknown `memory:` policy names are rejected at compile time with `[E0408]`.
- Calling `Own.new(...)` or allocating heap-backed containers (`List`, `Map`, `Set`, `Text.new()`, `Bytes`, capturing closures) inside a `memory: noHeap` or `every:` real-time context is rejected at compile time with `[E0401]`.

### 2. Owned Heap Children (`Own<T>`)
- `Own<T>` represents a unique owning pointer to a heap-allocated `T` (recursive types such as `record Node { val: i64, next: Own<Node>? }` are supported).
- `Own.new(value)` allocates a single `T` on the C heap and initializes it with `value`.
- Field access (`node.val`) and dereference (`node.get()`) borrow without transferring ownership.
- `Own.free(ptr)` consumes ownership (`take` semantics):
  - Reading, field-accessing, or freeing `ptr` after `Own.free(ptr)` is rejected at compile time with `[E0301]`.
  - Freeing an outer `Own<T>` inside a loop is rejected with `[E0301]`.
  - Mutating or freeing a shared `Own<T>` or container inside `parallel` / `race` triggers a concurrent-access error (`[E0303]`).
- `Own<T>?` lowers to `MulkOptOwn_<T>` (`some(p)` / `none()` / `if let next = p.next`).

### 3. Deterministic Cleanup (`always { ... }` & `onFail { ... }`)
- `always { ... }` registers cleanup statements executed in LIFO order on every lexical block exit (normal fallthrough and early `return` / `break` / `continue`).
- `onFail { ... }` registers cleanup statements executed on `or fail` error propagation paths in `throws(...)` functions.
- Cleanups remain checked by ownership analysis so freeing in both the body and an `always` block is caught at compile time (`[E0301]`).
- Returning a local `Channel` created inside a function (where scope-exit cleanup closes it) is rejected at compile time (`[E0302]`).
