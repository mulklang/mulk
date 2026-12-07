# Mulk Complete Feature Specification (`FEATURES.md`)

* **Language:** Mulk (`.mlk`)
* **Ecosystem:** Mulk (`mulkc` compiler · `mulk` unified CLI · `mulk-lsp` language server)
* **Target Domains:** AI, Infrastructure, Machines/Robotics, IoT, Cybersecurity, and Cryptography
* **Design Law:** **One-Sight Legibility** — plain-English surface syntax, zero garbage collection, zero ambient authority, colorless structured concurrency, and compile-time mathematical verification for Human + AI parallel engineering.
* **Status Legend:** `[x]` Implemented & verified in `stage0` / `compiler/` (`159` passing workspace tests + `4` native `tests/*.mlk` suites + `22` examples across `v0.1-alpha`..`v0.1-alpha-6`) · `[ ] *(In progress: ...)*` Foundation ready · `[ ] *(Planned: ...)*` Post-`alpha-6` milestone

---

## 1. Surface Syntax & One-Sight Ergonomics

Designed so any human engineer or AI agent can audit logic, permissions, and limits at a single glance.

* [x] **Sub-30 Core English Vocabulary:** Frozen 29-keyword vocabulary (`read`, `edit`, `take`, `task`, `func`, `record`, `enum`, `every`, `memory`, `allow`, `secret`, `requires`, `ensures`, `latest`, `or`, `send`, `to`, `let`, `var`, `if`, `else`, `match`, `for`, `in`, `return`, `true`, `false`, `module`, `import`) replaces punctuation-heavy systems syntax (`'a`, `::<>`, `&mut`, `*const`), extended cleanly with contextual `trait`, `impl`, `throws`/`or fail`, `parallel`, `race`, `within`, and `supervise` in `v0.1-alpha-3`.
* [x] **Explicit `{ }` Block Scoping:** Clean Swift/Dart-inspired braces with zero indentation-sensitivity bugs during copy-paste or AI code generation.
* [x] **Uniform Dot-Path Notation (`.`):** Single separator across modules, types, methods, and unit suffixes (`import std.units.Radians`, `500.us`).
* [x] **Immutability by Default:** `let` for immutable bindings (`[E0304]` enforced) and `var` for mutable bindings. *(`const` declarations deferred.)*
* [x] **Native Optionals (`T?`, `??`, `if let`, `?.`):** `T?` types, `some(...)`/`none()`, `??` nil-coalesce, `if let` unwrapping, `?.` optional record field chaining, and `latest ... or ...` wait-free fallback lower to zero-overhead C23 structs.
* [x] **Scoped Typed Errors (`throws(E)` / `or fail`):** Zero-alloc tagged result structs (`MulkRes_<fn>`), `<expr> or fail <err>` error propagation (`[E0319]` outside `throws` scope), and `??` fallback unwrapping.
* [x] **Algebraic Enums & Exhaustive `match`:** Tagged enums and `match` lower cleanly to C17/C23 with compile-time exhaustiveness checking (`[E0314]`).
* [x] **Trailing Closures & Leading-Dot Inference:** Supporting `{ row in ... }`, `step("name") { ... }`, and `.Variant` enum/symbol inference in parser, formatter, sema & C23 codegen (`examples/orm_web_fullstack.mlk`).
* [x] **Zero Macros & Zero Hidden Control Flow:** No text or token macros, no implicit type coercions, no operator overloading, and no hidden inheritance trees.
* [x] **Zero-Config Canonical Formatting (`mulk fmt`):** One universal style across every Mulk codebase (`--check`, `--stdout`, in-place formatting).

---

## 2. Memory Safety & Zero-GC Ownership

Bare-metal C/C++ execution speed with compile-time memory safety and zero runtime pauses.

* [x] **Zero Garbage Collection & Zero ARC:** Deterministic compile-time lifetimes and C23 / direct native codegen with flat P99 tail latency.
* [x] **Plain-English Ownership Modifiers (`stage0/sema/src/ownership.rs`):**
  * [x] `read` *(borrowing, default)* — shared read-only view (`[E0302]`).
  * [x] `edit` *(inout)* — strictly exclusive mutable access (`[E0303]`, `[E0304]`).
  * [x] `take` *(consuming)* — full ownership transfer that invalidates the previous binding (`[E0301]`).
* [x] **Region-Based Aliasing Inference:** Compiler checks local borrows and moves automatically without `'a` lifetime annotations.
* [x] **Linear (Non-Copyable) Resource Types:** Hardware ports, DMA buffers, sockets, handles, and `secret` keys follow linear move-on-`take` semantics.
* [x] **Explicit Arena & Stack Allocation (`StaticArena<N>`):** Zero-`malloc` `StaticArena<N>` stack allocator (`.alloc()`, `.remaining()`, `.reset()`) verified inside `memory: noHeap` real-time tasks.
* [x] **No Hidden Heap (`memory: noHeap`):** Compile-time guarantee (`[E0401]`) that a function or task performs zero dynamic heap allocations.
* [ ] **Bounds-Checked Slices & Static Arrays:** *(In progress: compile-time out-of-bounds index checking `[E0316]` implemented for fixed arrays/arenas; dynamic slice runtime checks planned.)*

---

## 3. Zero-Trust Supply Chain & Capability Security

First-class defense against AI slopsquatting, poisoned dependencies, and lateral movement.

* [x] **Pure-by-Default Dependencies (`allow = []`):** Imported dependencies have zero access to network, filesystem, env vars, clock, or hardware unless explicitly allowed in `Mulk.toml` (`[E0502]`).
* [x] **Zero Install-Time or Build-Time Code Execution:** `mulk build` never executes third-party scripts (`allowBuildScripts = false` enforced via `[E0503]`/`[E0504]`).
* [x] **Cryptographic Publisher Identities & SHA-256 Pinning:** Publisher-scoped dependencies pinned in `Mulk.lock` with SHA-256 hashes + RFC 8032 Ed25519 release signing (`mulk keygen` / `mulk verify`).
* [x] **Human-Gated Dependency Approval (`mulk approve`):** `mulk approve --lock` and `--check` block unverified or tampered dependencies.
* [x] **Explicit `allow: [...]` Task Headers:** Every task and function declares exact hardware, network, or OS capabilities (`[E0501]` enforced in both `stage0` and Stage-1 `compiler/main.mlk`).
* [x] **Capability Attenuation (Shrink-Only Permissions):** Transitive call verification enforces `callee.allow ⊆ caller.allow`; permissions can only shrink across calls, never widen (`[E0501]`).

---

## 4. Native Cryptography & Information-Flow Safety

Makes credential leaks and timing side-channels impossible to compile.

* [x] **First-Class `secret` Taint Tracking:** Marking a value `secret` propagates taint through every derived expression (`stage0` + Stage-1 `compiler/main.mlk`).
* [x] **Compile-Time Exfiltration Blocking:** Passing a `secret` value into `log`, `print`, disk storage, or unencrypted `send` fails with `[E0510]` unless sealed via `encrypt`, `seal`, `hash`, `hmac`, `sha256`, `blake3`, or `aeadSeal`.
* [x] **Constant-Time Execution Verification:** `[E0510]` rejects `if`/`match` branches, loop bounds, and array/table indexing driven by `secret` values.
* [x] **Branchless Machine Lowering:** Constant-time unsigned bitwise masking (`mulk_ct_select_i64` / `std/crypto/aead.mlk`) + post-codegen `[MULK_CT_AUDIT]` verification marker in C23 output.
* [x] **Automatic Memory Zeroing:** Generated C23 zeroes `secret` buffers deterministically on scope exit.
* [x] **Built-In `std.crypto` Suite:** FIPS 180-4 SHA-256, RFC 2104 HMAC-SHA256, constant-time RFC 8439 ChaCha20-Poly1305 AEAD, RFC 7748 X25519 ECDH (`std/crypto/sha256_rt.h`, `pq_aead_rt.h`, `aead.mlk`), plus RFC 8032 Ed25519 in `stage0/sema`.

---

## 5. Hard Real-Time & Fault-Tolerant Determinism

Engineered for 1–10 kHz motor loops, aerospace, industrial PLCs, and mission-critical edge nodes.

* [x] **Declarative Real-Time Headers (`every: 500.us`, `memory: noHeap`):** Full 7-rule static verifier implemented in `stage0/sema/src/realtime.rs`:
  1. [x] No dynamic heap allocation (`[E0401]`).
  2. [x] No unbounded loops — loops require static upper bounds (`[E0402]`).
  3. [x] No direct or mutual recursion (`[E0403]`).
  4. [x] No blocking locks, mutexes, or sleep/wait (`[E0404]`).
  5. [x] No unbounded syscalls or open dynamic dispatch (`[E0405]`).
  6. [x] No implicit runtime aborts or unhandled division traps (`[E0406]`).
  7. [x] Static Worst-Case Execution Time ($\text{WCET}_{\text{est}} \le \text{deadline}$) cycle verification (`[E0407]`).
* [x] **Wait-Free Concurrency Primitives (`std.sync`):** Lock-free `std/sync/ring.mlk`, POSIX `shm_open`/`mmap` atomic `std/robot/shm_ring.h`, and `latest ... or ...` wait-free fallback.
* [x] **Hardware-Isolated Supervision Trees (`supervise`):** `std/robot/supervisor.mlk`, `examples/robot_supervisor.mlk`, and OS-isolated `fork`/`waitpid` process restart supervision (`std/robot/supervisor_rt.h`).

---

## 6. Colorless Structured Concurrency (Zero `async`/`await`)

Replaces `async`/`await`/`Future` function coloring and Go-style fire-and-forget goroutines with lexical, leak-free concurrency.

* [x] **No `async`, `await`, `Future`, or Goroutines:** Core language excludes `async`/`await` coloring by design.
* [x] **Colorless I/O via Capabilities:** Synchronous-looking direct code gated by `allow: [...]` with zero `async` coloring (`io_uring` reactor in `v0.1-alpha-5`).
* [x] **`parallel { ... }` & `supervise { ... }` (Structured Fan-Out):** Lexical, leak-free structured concurrency blocks.
* [x] **`race { ... }` & `within: <duration>` (First-Wins & Hard Timeouts):** Monotonic nanosecond `within:` deadline verification (`mulk_now_ns()` / `withinOk()`).
* [x] **Bounded Channels (`Channel<Msg, limit: N>`):** Fixed-capacity zero-GC ring channels (`channel()`, `.send()`, `.recv()`).
* [x] **Strict Real-Time Isolation (`parallel`/`race` vs `every:`):** `[E0404]` rejects `parallel`/`race` inside deterministic `every:` / `memory: noHeap` loops.
* [x] **Target-Adaptive Concurrency Compilation (`io_uring` / `kqueue` / `epoll`):** POSIX event loop multiplexor in `std/net/reactor_rt.h` & `std/net/reactor.mlk`. *(MCU bare-metal ISR adapter planned.)*

---

## 7. Physical AI, Robotics & Bare-Metal IoT

Eliminates the "Two-Brain" latency, serialization, and unit-mismatch gaps in physical machines.

* [x] **Built-In SI Dimensional Units (`std.units`):** Compile-time 6D exponent algebra ($[\text{L}, \text{M}, \text{T}, \text{I}, \Theta, \text{A}]$) with unit literals (`45.0.Nm`, `500.us`, `42.0.NmPerRad`) and `[E0310]`/`[E0311]` enforcement in `stage0/sema/src/units.rs`.
* [x] **Spatial Coordinate Frames:** Frame checking (`BodyFrame`, `LidarFrame`, `JointSpace`) rejects untransformed frame mixing with `[E0313]`.
* [ ] **Hardware-Synchronized Sensor Frames:** *(Planned.)*
* [ ] **Declarative Memory-Mapped I/O (`@mmio`):** *(Planned.)*
* [ ] **Ownership-Tracked DMA Buffers:** *(In progress: linear move-on-`take` semantics verified; DMA IRQ handoff driver planned.)*
* [ ] **Zero-Copy Robot Bus (`std.robot.bus`):** *(In progress: `std/robot/bus.mlk`, `supervisor.mlk`, `shm_ring.h`, `socketcan_rt.h`, `examples/robot_supervisor.mlk`, and `benchmarks/ros2-vs-mulk` harness verified; Linux SocketCAN-FD / EtherCAT / ROS 2 hardware runtime bridge pending.)*

---

## 8. Native AI & Accelerator Compute

Unifies edge inference and systems control in a single binary without Python/C++ FFI glue.

* [x] **First-Class Fixed-Shape Tensors (`Tensor<[M, N], f16>`):** Compile-time shape checking for `matmul` and elementwise ops (`[E0312]`) verified in `stage0/sema/src/tensor.rs` and `std/tensor/tensor.mlk`.
* [x] **64-Byte Cache-Line Aligned Memory:** `@aligned(64)` lowers directly to standard C23 `_Alignas(64)` alongside contiguous row-major tensor storage (`examples/orm_web_fullstack.mlk`).
* [x] **Declarative Accelerator Offload (`on: npu0`, `@accelerator`):** `--emit-mlir`, `--emit-ptx`, `--emit-spirv`, `mulk kernel`, and `mulk_accelerator_launch_matmul` host probe/launcher (`std/tensor/tensor_rt.h`).
* [ ] **Zero Implicit Host-Device Copies:** *(Planned alongside dedicated device-arena allocator.)*
* [x] **Explicit Mixed-Precision Control:** `f16`, `bf16`, `f32`, `f64`, `int8`, and `int4` tensor dtypes verified in `stage0/sema/src/tensor.rs` + C23 conversion/quantized dot kernels (`std/tensor/tensor_rt.h`).

---

## 9. High-Throughput Cloud & Network Infrastructure

Built for ultra-low-latency gateways, telemetry ingestion, and distributed edge fleets.

* [x] **Zero-Serialization Wire Layouts (`@wire(endian: .little)`):** Parsed/formatted `@wire(endian: .little | .big)` with C23 byte-swap helpers (`examples/orm_web_fullstack.mlk`).
* [x] **Native `kqueue`/`io_uring`/`epoll` & `mulk.web` / `mulk.db` Frameworks:** Non-blocking reactor (`std/net/reactor.mlk`), HTTP/1.1 anti-smuggling parser + router + durable WAL (`std/web/web.mlk`), and `mulk.db` compile-time ORM (`std/db/db.mlk`).
* [x] **Zero-Friction C ABI Interop (`import c "..."`):** Directly consumes C23 headers (`std/robot/shm_ring.h`, `std/robot/socketcan_rt.h`, `std/net/quic_rt.h`, `std/core/io_rt.h`) with zero wrapper boilerplate.

---

## 10. Human + AI Parallelism & Enterprise Compliance

Built to pass CTO, CISO, and regulatory audits from day one.

* [x] **AI-Native Structured Diagnostics (`--diag=json`):** Implemented in `stage0` CLI (`mulk check --diag=json`), `mulk-lsp`, and Stage-1 `compiler/main.mlk` (`MULK_STAGE1_DIAG=json`).
* [x] **Modular Formal & Deductive Contracts (`requires` / `ensures`):** Syntax parsed/formatted, compile-time call-site precondition & return `ensures` checking enforced (`[E0315]`). *(Full external SMT solver discharge planned for `v0.1-alpha-5`.)*
* [x] **Automatic Signed SBOMs:** `mulk build --release --sign-key=...` emits **CycloneDX 1.5 SBOM**, **Capability Audit Report**, and Ed25519 `.provenance.json`, verified via `mulk verify`.
* [x] **100% Offline & Air-Gapped Toolchains:** Reproducible builds with `mulk bundle` air-gapped tarballs + SHA-256 digests and zero telemetry.
* [x] **Edition-Based Long-Term Support (LTS):** Supported `edition = "2026"` (LTS) and `"2027"` validated in `Mulk.toml`, `mulk new --edition=...`, and `mulk approve --check` (`v0.1-alpha-6`).
* [x] **Built-In Observability:** `mulk otel --diag=json` emits OTLP spans with latency, `heap_alloc: 0`, redacted secrets, and declared capabilities (`v0.1-alpha-6`).

---

## 11. Unified `mulk` CLI Toolchain

One standalone binary replacing Cargo, CMake, ROS `colcon`, PlatformIO, and Python virtual environments.

| Category | Implemented (`v0.1-alpha` .. `v0.1-alpha-6`) | Future / External |
| :--- | :--- | :--- |
| **Core Lifecycle** | `mulk init`, `mulk new` (`2026`/`2027` LTS), `mulk check` (`--target=`), `mulk build` (`--debug`/`-g`, `--release`, `--emit-llvm`/`mlir`/`ptx`/`spirv`/`wasm`/`native-obj`/`standalone-elf`, `--target`), `mulk run`, `mulk play` (`wasm32-wasip3`), `mulk profile`, `mulk test`, `mulk bench`, `mulk selfhost`, `mulk clean`, `mulk uninstall`, `mulk version` | Full self-hosted replacement of bootstrap `stage0/` CLI |
| **Security & Supply Chain** | `mulk approve` (`--lock`, `--check`), `mulk add` (`MulkHub` + CycloneDX VEX `[E0503]`), `mulk audit` (`--diag=json`, Extended Multi-BOM + VEX), `mulk keygen`, `mulk verify`, `mulk bundle`, `--release --sign-key`, ChaCha20 AEAD + ML-KEM/ML-DSA PQ crypto, `ctSelect` + `CMOV`/`CSEL` audit | Remote `MulkHub` mirror daemon |
| **Code Quality & Diagnostics** | `mulk fmt`, `mulk lint`, `mulk ci`, `mulk mcp`, `mulk debug` / `dap` (`MulkDbg`), `mulk otel`, `mulk bindgen`, `mulk doc`, `mulk doctor`, `mulk probe`, `toOpenApiSchema`, `from: form`/`env`, `@wire`, `@abi(stable)` | IDE DAP breakpoints UI polish |
| **AI & Accelerators** | `--emit-mlir`, `--emit-ptx`, `--emit-spirv`, `--emit-wasm`, `mulk quant`, `on: npu0` fused inference kernel, `mulk.agent` | `mulk kernel`, `mulk serve` |
| **Robotics, Cloud & IoT** | C ABI / SocketCAN-FD + EtherCAT (`canfd_ecat_rt.h`), `std.core.env` (`.env`), `mulk.http`/`auth`, `std.data` (Redis/Valkey, SQLite, PostgreSQL, BullMQ, ADBC, Kafka, RESP3, MQTT 5), `mulk flash`, `mulk monitor`, `mulk sim`, `mulk ota` | Hardware Jetson CAN-FD / ROS 2 run |

---

## 12. Feature Release Matrix (Aligned to `ROADMAP.md`)

| Feature Group | Shipped (`v0.1-alpha` .. `v0.1-alpha-6`) | Post-`v0.1-alpha-6` |
| :--- | :--- | :--- |
| **Syntax & Types** | **Done:** 29 keywords, `<T>` generics, `trait`/`impl` (`[E0318]`), `throws`/`or fail` (`[E0319]`), `if let`/`?.`, exhaustive `match` (`[E0314]`), `@abi(stable)`, `edition = "2026"`/`"2027"`, `mulk fmt`, `mulk-lsp`, `mulk.schema` (`OpenAPI 3.1`, `form`, `env`, `@wire`) | Full region inference |
| **Memory & Ownership** | **Done:** `read`/`edit`/`take` (`[E0301]`–`[E0304]`), linear moves, `StaticArena<N>`, static bounds (`[E0316]`), `memory: noHeap` | Incremental lifetime elision extensions |
| **Zero-Trust Security** | **Done:** `allow` (`[E0501]`), `secret` taint (`[E0510]`), `ctSelect` + `CMOV`/`CSEL` audit, ChaCha20 AEAD + ML-KEM/ML-DSA PQ crypto, `[E0315]` contracts, `mulk approve`, `mulk add` + CycloneDX VEX, Ed25519, CycloneDX 1.6 Multi-BOM, `mulk play`, `MulkDbg` secret redaction | Remote hosted `MulkHub` registry |
| **Concurrency** | **Done:** `latest ... or ...`, SPSC rings, `parallel`, `race`, `within`, `supervise`, `Channel<T, limit: N>`, RT `[E0404]` guard, `io_uring` HTTP/3 ring | MCU ISR state machines |
| **Robotics & Real-Time** | **Done:** 6D SI units, spatial frames, 7-rule verifier + calibrated target WCET tables, SocketCAN-FD + EtherCAT (`fieldbus.mlk`), `mulk profile`/`probe`/`flash`/`monitor`/`sim`/`ota` | Physical Jetson Orin CAN-FD lab bench |
| **AI & Infra** | **Done:** Fixed `Tensor` shapes (`[E0312]`), MLIR/PTX/SPIR-V/WASM, `mulk quant`, `mulk bindgen`, `mulk.http`/`auth`/`agent`, `std.core.env`, `std.data` (Redis/Valkey/SQLite/PostgreSQL/BullMQ/ADBC/Kafka/MQTT5), `mulk otel` | Distributed cluster scheduler |
| **Compiler Backend** | **Done:** `--debug` DWARF, C23, LLVM IR, ARM64/x86_64/RISC-V Mach-O/ELF `.o` + standalone `ET_EXEC`, `wasm32-wasip3`, Stage-1 `compiler/main.mlk`, Stage-2 `mulk selfhost` (`Stage-2 == Stage-3`), `MulkDbg` DAP | Retire `stage0/` CLI wrapper completely |
