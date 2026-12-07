# RFC 0003 — FFI Worst-Case Execution Time (`@wcet`) & Wait-Free SPSC Channels (`P1-10`, `P1-3`)

- **Status:** Accepted (`0.1.0-alpha-4`)
- **Motivation:** Hard real-time tasks (`every: ...`) must account for every called C FFI symbol's WCET rather than assuming a flat dummy call cost, and channels cited in real-time compiler diagnostics must actually use wait-free SPSC synchronization instead of blocking mutexes.

## Specification

### 1. Explicit `@wcet(ns: N)` on Real-Time C FFI Imports
- `import c "header.h"` inside a module whose functions or tasks run under `every:` (directly or transitively) **must** provide an explicit WCET bound:
  - User C headers: annotate the import with `@wcet(ns: N) import c "header.h"`.
  - Trusted toolchain `std/` RT headers: declare `// @mulk-wcet-ns: N` inside the canonical `std/` header file.
- Unannotated C FFI calls (`mulk_str_len`, arbitrary host C functions) inside `every:` real-time call graphs are rejected at compile time with `[E0407]`.
- Declared WCET bounds are added directly into static task `WCET_est` and verified against `every: deadline`.

### 2. Wait-Free Atomic SPSC `Channel<T, limit: N>` (`MulkChannel`)
- `MulkChannel` lowers to a lock-free/wait-free C11 `_Atomic` SPSC ring buffer (`head`, `tail` with `memory_order_acquire`/`memory_order_release` and slot reclamation via `mulk_channel_close`), containing zero `pthread_mutex_lock` calls.
- Capacity is bounded (`<= 256` per slot) and non-blocking `tryRecv()` integrates directly with `latest ch.tryRecv() or fallback`.
