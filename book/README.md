# *The Mulk Book* (`0.1.0-alpha-4` · Edition `2027` preview)

Welcome to *The Mulk Book*—the complete standalone guide to **Mulk** (`.mlk`), designed for engineers and AI agents building deterministic robotics, edge AI, cryptography, and zero-trust backend systems.

---

## Standalone Chapters

| Chapter | Focus | Link |
| :--- | :--- | :--- |
| **Chapter 1** | One-Sight Syntax, Types, Control Flow & Native Tests | [01-syntax-and-types.md](01-syntax-and-types.md) |
| **Chapter 2** | Ownership (`read`/`edit`/`take`), SI Units, Spatial Frames & `mulk.schema` | [02-ownership-units-frames.md](02-ownership-units-frames.md) |
| **Chapter 3** | Hard Real-Time WCET Verification, Pthread Structured Concurrency & Fieldbus | [03-realtime-concurrency.md](03-realtime-concurrency.md) |
| **Chapter 4** | Standard Library, Cryptography (ChaCha20-Poly1305 / X25519), Secret Taint & Zero-Trust Supply Chain | [04-stdlib-and-security.md](04-stdlib-and-security.md) |
| **Chapter 5** | Stage-1 Bootstrap Parity, Native Backends & `@abi(stable)` C Interop | [05-selfhosting-and-abi.md](05-selfhosting-and-abi.md) |

---

## Migration Quick Reference

- **From C++20 / ROS 2:** Replace manual mutexes and raw physical `double` scalars with `every: 500.us` tasks, SI unit algebra (`Radians * NmPerRad -> NewtonMeters`), `std.sync` lock-free atomic rings, and `mulk sim`.
- **From Rust:** Keep move/borrow safety (`read`, `edit`, `take`) and polymorphic generics without lifetime sigils (`'a`), turbofish syntax, or `async` coloring (`parallel`, `race`, `within`).
- **From Python / TypeScript:** Replace heap-allocated runtime validation with zero-heap `mulk.schema` (`check`, `parse`, `toOpenApiSchema`, `.env` matching) and zero-GC native binaries (`mulk build --release`).
