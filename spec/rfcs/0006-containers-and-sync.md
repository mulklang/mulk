# RFC 0006 — Standard Containers (`List`, `Map`, `Set`, `Text`, `Bytes`), Shared Sync Types, and Generic Trait Bounds

- **Status:** Accepted (`0.1.0-alpha-4`)
- **Motivation:** General-purpose and cloud-native Mulk services need ergonomic heap containers, growable text/byte builders, safe shared synchronization primitives, and checked trait constraints on generic functions without compromising memory safety, race freedom, taint tracking, or checked arithmetic.

## Specification

### 1. Containers and Iteration (`memory: heap` / `arena`)
- `List<T>` (`new`, `add`, `get`, `set`, `pop`, `has`/`contains`, `len`, `clear`, `free`), `Map<K, V>` (`new`, `set`, `get`, `getOr`, `has`/`contains`, `remove`, `len`, `clear`, `free`), `Set<T>` (`new`, `add`, `has`, `remove`, `len`, `clear`, `free`), `Text.new()` / `TextBuf` (`add`, `addLine`, `addInt`, `asStr`, `len`, `clear`, `free`), and `Bytes` (`new`, `addByte`, `addStr`, `get`, `set`, `len`, `slice`, `clear`, `free`).
- `for item in collection` iterates over `List<T>`, `Bytes`, and fixed `[T; N]` arrays cleanly.
- `Bytes.addByte(v)` and `Bytes.set(i, v)` enforce `0..=255` range bounds (trapping on out-of-range values per `spec/05`), while `Text.asStr()` borrows are invalidated upon `.free()` (`[E0302]`).
- Mutating methods (`add`, `set`, `pop`, `remove`, `clear`, `free`, `addLine`, `addInt`, `addByte`, `addStr`) are modeled as writes (`edit`) / moves (`free`) for borrow/race checking (`[E0301]`, `[E0303]`) and propagate `secret` taint onto containers and retrieved elements (`[E0510]`).

### 2. Safe Shared Concurrency (`Lock<T>`, `ReadWrite<T>`, `Atomic<T>`)
- `Lock<T>` (`withLock`, `update`, `get`, `set`) and `ReadWrite<T>` (`withRead`, `withWrite`, `get`, `set`) allow synchronized shared access in `parallel` / `race` blocks (`[E0404]` rejects blocking primitives inside `memory: noHeap` or `every:` tasks).
- `Atomic<T>` provides lock-free atomic operations (`new`, `get`/`load`, `set`/`store`, `add`, `wrappingAdd`, `swap`, `compareExchange`) legal in `memory: noHeap` and `every:` tasks. `Atomic.add` performs overflow-checked CAS arithmetic and traps on signed overflow; explicit `wrappingAdd` provides modular wraparound.
- SPSC `Channel<T>` allows at most one producer branch and one consumer branch concurrently in `parallel` / `race` (`[E0303]`).

### 3. Generic Constraints & Polymorphic Calls (`[E0308]`, `[E0318]`)
- Generic functions support `where T: Trait` bounds (`Order`, `Compare`, `Equal`, `Hash`, `Show`, and user `trait`s), enforced at call sites (`[E0318]`).
- Unconstrained `<` / `<=` / `>` / `>=` comparisons inside generic functions require `T` at the call site to be an ordered primitive or implement `Order`/`Compare` (`[E0318]`), and all arguments mapped to the same type parameter `T` must agree on one consistent type (`[E0308]`).
- Generic enum constructors (`Enum<Concrete>.Variant(arg)`) validate payload arity and concrete substituted field types (`[E0308]`).
