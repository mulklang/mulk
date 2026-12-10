# Mulk Streamlined Development Roadmap (`v0.1-alpha` → `v0.1-alpha-1`..`v0.1-alpha-6`)

* **Language:** Mulk (`.mlk`)
* **Ecosystem Brand:** Mulk (`mulklang.org`, `github.com/mulklang`)
* **Compiler & Toolchain:** `mulkc` (compiler) · `mulk` (unified CLI)
* **Core Mission:** An end-to-end independent, bare-metal programming language built for **Human + AI parallel engineering** across AI, Infrastructure, Machines/Robotics, IoT, Cybersecurity, and Cryptography.
* **Primary Launch Spearhead:** **Autonomous Robotics & Physical AI** (solving the "Two-Brain" latency, serialization, and safety gap).
* **First Defense Pillar:** **Zero-Trust Compilation** (eliminating AI supply-chain attacks, memory corruption, credential leaks, and timing side-channels at compile time).

---

## 1. Constitutional Design Laws (Frozen Before Line 1)

Every compiler and syntax decision must obey these six permanent laws so Mulk remains fast to learn, effortless to audit at one sight, and durable for decades:

1. **One-Sight Legibility:** Any engineer—human or AI—must be able to glance at a `.mlk` block and immediately see what it does, what hardware/network capabilities it can touch, and what timing/memory bounds the compiler guarantees.
2. **Everyday English Vocabulary (Under 30 Core Keywords):** Reject punctuation soup (`'a`, `::<>`, `&mut`, `*const`). Use clear English words (`read`, `edit`, `take`, `task`, `record`, `every`, `allow`, `secret`, `limit`) inside explicit `{ }` blocks with dot-path notation (`.`).
3. **Zero Macros & Zero Hidden Control Flow:** No text or token macros, no hidden operator overloading, no implicit type coercions, and no deep OOP inheritance trees. What is visible on screen is literally what executes.
4. **Zero Ambient Authority (Pure by Default):** No function or imported dependency has access to the network, filesystem, environment variables, clock, or hardware unless explicitly granted via `allow` capabilities.
5. **Zero Garbage Collection & Zero Hidden Heap:** Deterministic compile-time ownership (`read`, `edit`, `take`) and explicit arena/stack allocation guarantee flat P99 tail latency from cloud gateways down to 2 kHz motor controllers.
6. **Complexity Lives in the Compiler, Never in the Syntax:** `mulkc` carries the heavy lifting—ownership inference, SIMD/NPU kernel lowering, constant-time assembly verification, and static WCET cycle counting—keeping surface code clean and stress-free.

---

## 2. Core Technical & Security Pillars

| Pillar | What Mulk Enforces at Compile Time | Problem Eliminated |
| :--- | :--- | :--- |
| **Zero-Trust Supply Chain** | Pure-by-default dependencies (`allow = []`), zero install/build scripts, publisher-scoped SHA-256 hashes, explicit `mulk approve` gate. | AI slopsquatting, poisoned package updates, CI/developer credential theft. |
| **Information-Flow & Crypto Safety** | `secret` taint propagation blocks secrets from entering `log`, disk, or unencrypted sockets; forbids branches/indexing on `secret` values; auto-zeroes memory on scope exit. | Accidental API key leaks and CPU cache/timing side-channel attacks. |
| **Capability Attenuation** | Narrowed permissions (`net.only(host: ...)`, `files.only(path: ...)`) that can only shrink across calls, never widen. | Lateral movement and high blast radius after logic bugs. |
| **Hard Real-Time Determinism** | `every: 500.us` and `memory: noHeap` activate a 7-rule static verifier (no heap, no unbounded loops, no recursion, no blocking locks, static $\text{WCET}_{\text{est}} \le \text{deadline}$). | Jitter spikes, missed servo deadlines, and ROS 2/C++ runtime stalls. |
| **Physical Units & Spatial Frames** | Built-in SI dimensional exponents (`Radians`, `NewtonMeters`, `Microseconds`) and zero-cost coordinate frames (`BodyFrame`, `LidarFrame`, `JointSpace`). | Unit mismatch disasters and untransformed sensor-frame math bugs. |
| **Native Tensors & AI Lowering** | Fixed-shape `Tensor<[M, N], f16>` with compile-time shape checks and `on: npu0` / `@accelerator` zero-copy lowering to GPUs/NPUs. | Fragile Python + C++ + CUDA glue and hidden host-device memory copies. |
| **AI-Native Verification & Compliance** | Modular `requires`/`ensures` contracts, structured `--diag=json` proof hints for AI agents, and automatic signed CycloneDX/SPDX SBOM + Capability Audit reports on release builds. | Slow human review of AI-generated code and months of EU CRA / CISA / ISO compliance paperwork. |

---

## 3. Day-1 Repository Blueprint

Initialize the `mulklang` monorepo with clean separation between the temporary Stage-0 bootstrap seed, the permanent self-hosted compiler, the unified CLI, the core standard library, and real-world robotics benchmarks.

```text
mulklang/
├── ROADMAP.md                    # This master plan
├── LICENSE-APACHE / LICENSE-MIT  # Permissive dual license (Apache-2.0 OR MIT)
├── spec/
│   ├── 00-constitutional-laws.md # Frozen language rules & keyword table
│   ├── 01-lexical-and-syntax.md  # UTF-8 lexer, EBNF grammar, One-Sight syntax
│   ├── 02-ownership-and-mem.md   # read / edit / take semantics & StaticArena
│   ├── 03-zero-trust-security.md # allow capabilities, secret taint, pure deps
│   └── 04-robotics-and-ai.md     # SI units, frames, Tensor, WCET & NPU rules
├── stage0/                       # Temporary bootstrap seed compiler (deleted at Stage 2)
│   ├── lexer/                    # UTF-8 tokenizer with exact source spans
│   ├── ast/                      # Typed AST + diagnostic span metadata
│   ├── parser/                   # Hand-written recursive-descent + Pratt parser
│   ├── sema/                     # Types, ownership, capabilities, secret, units, WCET
│   ├── codegen/                  # Bootstrap backend (C23 / LLVM IR + MLIR)
│   └── cli/                      # `mulk` CLI (init, check, build, clean, doctor, approve)
├── compiler/                     # Permanent self-hosted `mulkc` written in pure `.mlk` (Phase 4)
│   ├── mulkir/                   # Mulk's own SSA IR (preserves units, secrets, WCET)
│   └── backends/                 # Native ARM64 / x86_64 / RISC-V + PTX / SPIR-V emitters
├── std/                          # Minimal core standard library in `.mlk`
│   ├── core/                     # Primitives, Optional, Result, Slice, StaticArena
│   ├── units/                    # SI dimensional types & spatial frames
│   ├── tensor/                   # Fixed-shape Tensor & fused ops
│   ├── sync/                     # Wait-free SPSC/MPMC ring buffers & Atomics
│   ├── crypto/                   # Constant-time ChaCha20-Poly1305, SHA-256, Ed25519
│   └── robot/                    # Zero-copy robot bus, SocketCAN/CAN-FD, supervision trees
├── benchmarks/
│   └── ros2-vs-mulk/             # 2 kHz motor control + NPU latency/jitter harness
└── examples/
    ├── hello.mlk                 # Minimal sanity test
    └── first_loop.mlk            # Target Day-1 robotics + zero-trust integration test
```

---

## 4. The First 14 Days: Kickstarting the First Lines of Code

Do not boil the ocean. Your sole objective in the first two weeks is to go from an empty repository to a working `mulk` CLI that lexes, parses, and validates your first real `.mlk` program.

### Target Day-1 Source File (`examples/first_loop.mlk`)
Everything you write in Weeks 1–4 exists to parse, verify, and compile this exact file cleanly:

```swift
// examples/first_loop.mlk
module robot.actuator

import std.units.{Radians, NewtonMeters, NmPerRad, Microseconds}
import hal.{canBus, npu0, radio}

task balanceRobot
    every: 500.us
    memory: noHeap
    allow: [canBus, npu0, radio]
{
    let measured  = read canBus.jointAngles()
    let target    = latest aiPolicy.predict(on: npu0) or defaultPose

    let torque    = (target - measured) * 42.0.NmPerRad
    let safeForce = torque.limit(between: -40.0.Nm, and: 40.0.Nm)

    send safeForce to canBus

    let sealed = encrypt(safeForce, using: secret deviceKey)
    send sealed to radio
}
```

### Target Day-1 Manifest (`Mulk.toml`)

```toml
[package]
name = "quadruped_edge"
version = "0.1.0"
edition = "2027"

[security]
allowBuildScripts = false
requireSignedPackages = true
emitSbom = "cyclonedx"

[realtime]
strictWcet = true
forbidHeapAlloc = true

[dependencies]
json_fast = { from = "org.mulk/json_fast", version = "1.0.0", allow = [] }
```

### 14-Day Execution Sprint

* **Days 1–2: Repo & Toolchain Skeleton**
  * Create the `mulklang` repository and commit `ROADMAP.md` plus `spec/00-constitutional-laws.md`.
  * Build the runnable `mulk` CLI shell implementing `mulk init`, `mulk clean`, and `mulk doctor` (host OS/CPU, LLVM/C compiler, GPU/NPU, and SocketCAN/JTAG checks).
* **Days 3–5: Lexer (`stage0/lexer`)**
  * Implement a UTF-8 tokenizer supporting nested `/* ... */` comments, the sub-30 core keywords, dot-paths, and unit-suffixed numeric literals (`500.us`, `42.0.NmPerRad`).
  * Attach exact byte-offset spans (`file, line, col, len`) to every token for both human-readable errors and `--diag=json`.
  * Write 50+ unit tests covering valid tokens, malformed literals, and nested comments.
* **Days 6–10: Recursive-Descent + Pratt Parser (`stage0/parser`)**
  * Define clean AST node definitions for `Module`, `Import`, `TaskDecl` (`every`, `memory`, `allow` headers), `FuncDecl`, `RecordDecl`, `LetStmt`, `SendStmt`, and expressions.
  * Implement expression precedence via Pratt parsing and add syntax error recovery so the parser reports multiple helpful diagnostics in one pass.
  * Wire `mulk check examples/first_loop.mlk --dump-ast` so you can see the parsed AST in your terminal.
* **Days 11–14: First Two Semantic Safety Passes (`stage0/sema`)**
  * **Pass 1 — Capability Checker (`allow`):** Verify every hardware/IO reference inside a `task` or `func` is explicitly listed in its `allow: [...]` header. Reject undeclared access with `[E0501]`.
  * **Pass 2 — Secret Taint Checker (`secret`):** Propagate `secret` taint through expressions and reject passing tainted values to unencrypted sinks (`log`, `print`, raw `send`) or branching on `secret` conditions (`[E0510]`).

---

## 5. Streamlined Alpha Release Train (`v0.1-alpha` → `v0.1-alpha-6`)

All development follows a single linear release progression (`v0.1-alpha`, then `v0.1-alpha-1`, `v0.1-alpha-2`, `v0.1-alpha-3`, `v0.1-alpha-4`, `v0.1-alpha-5`, `v0.1-alpha-6`):

| Release | Focus & Core Deliverables | Status |
| :--- | :--- | :--- |
| **`v0.1-alpha`** | Frozen 29-keyword spec (`spec/00`–`04`), Stage-0 frontend/sema (`read`/`edit`/`take`, `[E0310]`–`[E0510]`, 7-rule WCET), C23/LLVM/MLIR/PTX/SPIR-V + direct ARM64/x86_64/RISC-V backends, Ed25519 signing, CycloneDX 1.5 SBOM, Stage-1 `compiler/main.mlk` (`MULK_STAGE1_DIAG=json`, `MULK_STAGE1_ELF_EXEC`). | **Shipped** |
| **`v0.1-alpha-1`** | `mulk lint` (`[L0101]`–`[L0104]`), `mulk ci`, `mulk mcp` server, `mulk.schema` core (`secret` redaction, `limit`, `ensure`, `check`/`parse`/`toJsonSchema`), `editors/tree-sitter-mulk`, `editors/vscode-mulk`, and 15 real-world examples. | **Shipped** |
| **`v0.1-alpha-2`** | Extended `mulk.schema` (`Hostname`, `Slug`, `MacAddress`, `IsoDate`, `SemVer`, `Port`, `allowUnknownFields`, `schemaAgentHint()`), `mulk build --debug` (`-g` DWARF), `mulk profile`, `mulk bindgen` (`.h`/`.py`/`.d.ts`), and CycloneDX 1.6 Multi-BOM (SBOM + CBOM + ML-BOM + HBOM). | **Shipped** |
| **`v0.1-alpha-3`** | **Language & Structured Concurrency:** Generics `<T>`, `trait` + `impl` (`[E0318]`), scoped errors (`throws(E)` / `or fail`, `[E0319]`), `if let` / `?.`, `parallel`, `race`, `within`, bounded `Channel<T, limit: N>`, `supervise`, and deductive `requires`/`ensures` verification (`[E0315]`). | **Shipped** |
| **`v0.1-alpha-4`** | **Physical AI Hardware & Targets:** `std.robot` SocketCAN-FD / EtherCAT fieldbus (`canfd_ecat_rt.h`), live NPU kernel dispatch (`on: npu0`), `mulk quant`/`flash`/`monitor`/`probe`, target-calibrated WCET tables, `wasm32-wasip3` emitter, and `mulk play` (`MulkPlay`). | **Shipped** |
| **`v0.1-alpha-5`** | **Data, Networking, Cloud Security & Schema v2:** `io_uring` HTTP/3 (`http3_uring_rt.h`), `mulk.http`/`auth`/`agent`, `mulk.data` (ADBC, Kafka, RESP3, MQTT 5, Postgres v3), ChaCha20 AEAD + ML-KEM/ML-DSA PQ crypto, `ctSelect` + `CMOV`/`CSEL` branch audit, `OpenAPI 3.1`, `form`/`env`/`@wire` `mulk.schema`. | **Shipped** |
| **`v0.1-alpha-6`** | **Stage-2 Self-Hosting & Ecosystem Scale:** Two-pass `Stage-1 -> Stage-2 -> Stage-3` byte-for-byte self-hosting (`mulk selfhost`), `MulkDbg` DAP server (`mulk debug`), `mulk new`/`mulk add` + `MulkHub` VEX registry, `mulk sim`, `mulk ota`, `mulk otel`, `@abi(stable)`, Multi-Edition LTS (`2027`/`2028`), `.env` + Redis/Valkey/SQLite/PostgreSQL/BullMQ, and *The Mulk Book*. | **Shipped** |

---

## 6. Workstream Track Breakdown (`v0.1-alpha` → `v0.1-alpha-6`)

### Track A (`v0.1-alpha`): Specification Freeze & Stage-0 Frontend — `[Shipped]`
**Goal:** Lock down the One-Sight `v0.1-alpha` grammar and deliver an ultra-fast frontend with AI-native diagnostics.

* [x] Freeze `spec/01` through `spec/04` covering syntax, `read`/`edit`/`take` ownership, `allow`/`secret` zero-trust rules, SI units, fixed tensors, and `@realtime`/`every` constraints.
* [x] Complete `stage0/lexer` and `stage0/parser` with 100% coverage of the core grammar.
* [x] Implement `mulk fmt` (zero-config canonical formatter) and `--diag=json` structured error output so AI coding agents can self-correct compiler errors in a single pass.
* [x] Build the baseline **ROS 2 vs. Raw Shared-Memory** benchmark harness *(C/pthread proxy harness in `benchmarks/ros2-vs-mulk/`; live Jetson `PREEMPT_RT` + ROS 2 node comparison tracked in `v0.1-alpha-4`)*.

### Track B (`v0.1-alpha` / `v0.1-alpha-1` / `v0.1-alpha-2`): Verification Engine, Tooling & Multi-BOM — `[Shipped]`
**Goal:** Turn `.mlk` files into zero-GC native binaries with compile-time proofs, schema boundary validation, profiling, bindings, and compliance BOMs.

* [x] **Ownership, SI Units, Tensors & 7-Rule WCET:** Static `read`/`edit`/`take`, 6D SI unit + spatial frame solver (`[E0310]`–`[E0313]`), fixed `Tensor<[M, N], T>`, and `[E0401]`–`[E0407]`.
* [x] **Backends & C Interop:** C23 (`import c`), LLVM IR, MLIR `linalg`/`tensor`, NVIDIA PTX 8.0, SPIR-V 1.5, and direct ARM64/x86_64/RISC-V Mach-O/ELF `.o` + standalone `ET_EXEC`.
* [x] **Ecosystem Tooling (`v0.1-alpha-1` & `v0.1-alpha-2`):** `mulk lint`, `mulk ci`, `mulk mcp`, `mulk build --debug`, `mulk profile`, `mulk bindgen` (`.h`/`.py`/`.d.ts`), and `mulk.schema` (`Email`/`Uuid`/`Url`/`Ipv4`/`Hostname`/`Slug`/`MacAddress`/`IsoDate`/`SemVer`/`Port`, `allowUnknownFields`, `[REDACTED]`, `schemaAgentHint()`).
* [x] **Supply-Chain & Multi-BOM (`v0.1-alpha-2`):** `mulk approve`, Ed25519 signing/verification (`mulk keygen`/`verify`), air-gapped `mulk bundle`, and CycloneDX 1.6 Multi-BOM (SBOM + CBOM + ML-BOM + HBOM).

### Track C (`v0.1-alpha-3` → `v0.1-alpha-4`): Concurrency & Physical AI Spearhead
**Goal:** Deliver colorless structured concurrency, generics/traits, live hardware fieldbus drivers, and live Edge GPU/NPU execution.

* [x] **Generics, Traits & Concurrency (`v0.1-alpha-3`):** Parametric generics `<T>`, `trait`/`impl` (`[E0318]`), `throws(E)`/`or fail` (`[E0319]`), `if let`/`?.`, `parallel`/`race`/`within`/`supervise`, bounded `Channel<T, limit: N>`, and deductive call-site/return `requires`/`ensures` verification (`[E0315]`).
* [x] **Zero-Copy Robot Runtime (`v0.1-alpha-4`):** `std/robot/bus.mlk`, `supervisor.mlk`, `fieldbus.mlk`, `canfd_ecat_rt.h` (64B BRS CAN-FD + EtherCAT PDO), POSIX `shm_ring.h`, `mulk flash`, `mulk monitor`, and `mulk probe` verified.
* [x] **Edge Accelerator & Target Tooling (`v0.1-alpha-4`):** Host `on: npu0` fused inference kernel alongside MLIR/PTX/SPIR-V, `mulk quant`, calibrated per-target WCET tables (`analyze_module_for_target`), `--emit-wasm` / `wasm32-wasip3`, and `mulk play` (`MulkPlay`).
* [ ] **Hardware Jetson CAN-FD / ROS 2 Lab Run:** *(Postponed — hardware-blocked pending physical Jetson Orin board attach; C/pthread proxy & Dockerfile ready in `benchmarks/ros2-vs-mulk/`)*.

### Track D (`v0.1-alpha-5` → `v0.1-alpha-6`): Cloud Data, Cryptography & Stage-2 Independence
**Goal:** Complete high-throughput cloud/data services, retire `stage0/`, and ship full self-hosted tooling.

* [x] **Stage-1 Self-Hosting (`v0.1-alpha`):** `compiler/main.mlk` + 8 `.mlk` modules compile cleanly via `stage0`, emit JSON diagnostics, C23, Mach-O/ELF64 `.o`, and standalone `ET_EXEC` ELF64.
* [x] **Cloud, Data & Security (`v0.1-alpha-5`):** `io_uring` HTTP/3 (`std/net/http3_uring_rt.h`), `mulk.http`/`auth`/`agent`, `mulk.data` (ADBC, Kafka, RESP3, MQTT 5, Postgres v3), ChaCha20 AEAD + ML-KEM/ML-DSA PQ crypto (`std/crypto/pq.mlk`), `ctSelect` + `CMOV`/`CSEL` hardware audit, `toOpenApiSchema`, `from: form`/`env`, and `@wire` binary `mulk.schema`.
* [x] **Stage-2 Bootstrap & Ecosystem Scale (`v0.1-alpha-6`):** Two-pass self-hosted `mulk selfhost` (`Stage-2 == Stage-3` byte-for-byte), `MulkDbg` DAP server (`mulk debug`), `mulk new`/`add` (`MulkHub` + CycloneDX VEX), `mulk sim`/`ota`/`otel`, `@abi(stable)`, Multi-Edition LTS (`2027`/`2028`), and *The Mulk Book* (`book/README.md`) shipped (`stage0/` kept in repo as bootstrap CLI wrapper).

---

## 7. Stage-0 Scope Discipline (`v0.1-alpha`..`v0.1-alpha-5` vs. `v0.1-alpha-6`)

Language projects die from premature scope creep. Keep the baseline razor-thin so every alpha ships verifiable end-to-end capability:

| Shipped Foundation (`v0.1-alpha` .. `v0.1-alpha-5`) | Final Independence (`v0.1-alpha-6`) |
| :--- | :--- |
| Primitives, fixed arrays, `Slice`, `record`, `enum`, `T?`, `StaticArena<N>`, `<T>` generics, `trait`/`impl` | Stage-2 two-pass self-hosted `mulkc` retiring `stage0/` (`v0.1-alpha-6`) |
| `task`, `func`, `throws`/`or fail`, `if let`/`?.`, `parallel`/`race`/`within`/`supervise`, `Channel`, `mulk.schema` (`OpenAPI 3.1`/`form`/`env`/`@wire`) | `MulkDbg` DAP server, `mulk new`/`add` (`MulkHub`), `mulk sim`/`ota`/`otel` (`v0.1-alpha-6`) |
| SocketCAN-FD/EtherCAT `std.robot`, `mulk.http`/`auth`/`agent`, `mulk.data`, AEAD + PQ crypto, `CMOV`/`CSEL` audit, `wasm32-wasip3` | Multi-Edition LTS & *The Mulk Book* (`v0.1-alpha-6`) |

---

## 8. Definition of Done: `v0.1-alpha` – `v0.1-alpha-5` Baseline Checklist

- [x] `mulk doctor` runs cleanly on Linux and macOS with zero manual config.
- [x] `mulk build` compiles `examples/first_loop.mlk` to a standalone native binary with **zero heap allocations** verified inside the `every: 500.us` loop.
- [x] Attempting to log a `secret` value or access an undeclared `net` capability fails compilation with an exact, plain-English error and `--diag=json` output.
- [x] Adding `Meters` to `Radians` or multiplying incompatible `Tensor` shapes fails compilation at the exact source span.
- [x] A third-party dependency declared with `allow = []` cannot access the network, filesystem, or environment variables.
- [x] `mulk build --release` outputs a CycloneDX SBOM, Extended CycloneDX 1.6 Multi-BOM (`sbom`/`cbom`/`mlbom`/`hbom`), capability audit, and Ed25519 provenance.
- [x] Workspace tests, `12` Principal Architect probes (`PR-01`–`PR-12`), `39` example files + `5` multi-module demo projects (`examples/README.md`), `9` native `tests/*.mlk` suites (`stdlib_test.mlk`, `crypto_sync_test.mlk`, `net_auth_data_test.mlk`, `db_web_test.mlk`, `db_orm_test.mlk`, `id_muid_test.mlk`, `ws_sse_test.mlk`, `nosql_vector_db_test.mlk`, `formats_test.mlk`), `std.fmt` (`text`/`bin`/`columnar`), `std.id` `MUID` + `MUID-128s`, `mulk.db` ORM + wire harnesses (`std.data.mongo`, `std.data.dynamo`) & VectorDB (`std.db.vector`) + `std.net.websearch` (HTTP/1.0/1.1/h2c/h2 + `libcurl` HTTPS fetch, HTML/link parser, Okapi BM25) + `mulk.web` (`1.0`/`1.1`/`h2c`/`h2`/`h3` framing + custom ALPN/WebSocket/SSE + TLS ALPN policy helper) + `mulk web`/`serve`, Stage-1 parity (`table record`, `Muid<T>`, `route`, `test`), `std.net.reactor`, `std.robot.supervisor`, `std.tensor` `bf16`/`int8`/`int4`, `book/01`–`book/05`, `mulk selfhost`, `mulk debug`, `mulk sim`, `mulk ota`, `mulk otel`, `mulk lint`, `mulk ci`, `mulk mcp`, `mulk profile`, `mulk bindgen`, and `editors/vscode-mulk/mulk-lang-0.2.0.vsix` pass cleanly.
- [ ] Hardware ROS 2 C++/Jetson `PREEMPT_RT` benchmark comparison *(postponed pending target board attach; C/pthread proxy baseline verified locally)*.