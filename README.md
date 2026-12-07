<p align="center">
  <img src="editors/vscode-mulk/icon.png" alt="Mulk Programming Language Logo" width="128" height="128" />
</p>

<h1 align="center">Mulk Programming Language (<code>.mlk</code>)</h1>

<p align="center">
  <strong>One-Sight Bare-Metal Programming Language for Human + AI Engineering</strong><br/>
  Robotics · Physical AI · Hard Real-Time Systems · Zero-Trust Security · Cryptography
</p>

<p align="center">
  <a href="#quick-start">Quick Start</a> ·
  <a href="#why-mulk">Why Mulk?</a> ·
  <a href="docs.md">Zero-to-Hero Handbook</a> ·
  <a href="book/README.md">The Mulk Book</a> ·
  <a href="examples/">20 Examples</a> ·
  <a href="editors/vscode-mulk/README.md">IDE Extension</a>
</p>

---

**Mulk** eliminates the "Two-Brain" latency, serialization, and safety split between Edge AI inference, hard real-time machine control, and zero-trust backend infrastructure—with **zero garbage collection**, **zero ambient authority**, **compile-time SI units & tensor shapes**, **branchless secret safety**, and **human + AI readable syntax** inside a unified toolchain (`mulk`, `mulkc`, `mulk-lsp`).

---

## Why Mulk?

Modern intelligent products are trapped across fragmented stacks:
- **Unsafe / Complex Low-Level Stacks (C / C++ / ROS 2):** Fast enough for real-time loops, yet vulnerable to memory bugs, mutex jitter, unit mix-ups (`Meters` + `Radians`, `LidarFrame` vs `BodyFrame`), and unverified worst-case execution time (WCET).
- **Dynamic API & Data Stacks (Python / TypeScript / Go):** Ergonomic for JSON schemas, `.env` configs, queues, and AI tools, yet unusable inside 500 µs motor loops or bare-metal targets because of garbage collection and runtime overhead.
- **Bolt-On Security & Compliance:** Timing side-channels (`secret` values inside branches), dependency build-script attacks, CycloneDX SBOM/VEX checks, and signed releases are usually bolted on externally instead of enforced by the compiler.

**Mulk unifies all three worlds in one 29-keyword language:**
1. **Audit Any Module at One Sight:** Before reading a single body line, every `task` and `func` explicitly declares its timing budget (`every: 500.us`), heap guarantee (`memory: noHeap`), and exact permissions (`allow: [canBus, npu0]`).
2. **One Compiler, Zero GC, Zero Guesswork:** `mulk` replaces CMake, Cargo, ROS `colcon`, Pydantic/Zod generators, SBOM scripts, and PlatformIO wrappers cleanly.
3. **Human + AI Native Co-Engineering:** Zero macros, canonical formatting (`mulk fmt`), structured `--diag=json` diagnostics, an embedded stdio `mulk mcp` server, and full IntelliSense/Quick-Fix LSP support (`mulk-lsp`).

---

## Core Capabilities (`v0.1-alpha` – `v0.1-alpha-6`)

### 1. Memory, Ownership & Language Ergonomics
- **29 Core Keywords + Clean Extensions:** Plain-English `{ }` syntax (`read`, `edit`, `take`, `let`, `var`, `task`, `func`, `record`, `enum`, `trait`, `impl`, `@abi(stable)`) with zero macros or hidden inheritance.
- **Zero-GC Ownership & Bounds:** Compile-time borrow/move checking (`[E0301]`–`[E0304]`), `StaticArena<N>` scratchpads, `memory: noHeap` enforcement (`[E0401]`), and static array bounds (`[E0316]`).
- **Colorless Structured Concurrency & Errors:** `throws(E)` / `or fail` stack result structs (`[E0319]`), `T?` / `??` / `if let` / `?.`, exhaustive `match` (`[E0314]`), `parallel` / `race` / `within` / `supervise`, bounded `Channel<T, limit: N>`, and RT `[E0404]` guards.

### 2. Physical AI, Robotics & Multi-Target Compute
- **6D SI Units & Spatial Frame Safety:** Native unit literals (`500.us`, `42.0.NmPerRad`) and coordinate frame checks (`LidarFrame` → `BodyFrame` — `[E0310]`–`[E0313]`).
- **7-Rule Hard Real-Time Verifier:** Statically enforces zero heap, bounded loops, zero recursion, zero blocking locks, and calibrated target WCET deadlines (`[E0401]`–`[E0407]`).
- **Tensors & Hardware Backends:** `Tensor<[M, N], f16>` matmul shape verification (`[E0312]`), `on: npu0` inference, `mulk quant` (`int8`/`fp16`), SocketCAN-FD / EtherCAT PDO (`std.robot.fieldbus`), plus codegen to **C23**, **LLVM IR**, **MLIR**, **NVIDIA PTX**, **SPIR-V**, **`wasm32-wasip3`** (`mulk play`), direct Mach-O/ELF64 `.o`, and standalone `ET_EXEC` ELFs (`ARM64`, `x86_64`, `RISC-V 64`).

### 3. Zero-Trust Cloud, Data, Security & Supply Chain
- **Capability & Information-Flow Security:** Pure-by-default functions/dependencies (`allow: []`, `[E0501]`–`[E0504]`), `secret` taint tracking (`[E0510]`), scope-exit zeroization, and branchless hardware **`ctSelect`** (`CSEL`/`CMOVNE`) alongside ChaCha20 AEAD + **ML-KEM / ML-DSA** post-quantum crypto (`std.crypto.pq`).
- **`.env`, `mulk.schema` v2 & Full-Stack Data (`std/core`, `std/data`, `std/net`):**
  - `std.core.env` (`.env` loader requiring `allow: [fs, env]`) + zero-heap `mulk.schema` validation (`json`, `form`, `env`, `MWIR:` `@wire`, `toJsonSchema`, `toOpenApiSchema` OpenAPI 3.1, `[REDACTED]` secrets, `schemaAgentHint()`).
  - Native zero-heap drivers for **Redis & Valkey** (RESP3), **SQLite3** (embedded persistence), **PostgreSQL** (Wire v3), **BullMQ** (distributed queues on Redis/Valkey), **Arrow ADBC**, **Kafka/Redpanda**, **MQTT 5**, `io_uring` **HTTP/3**, **OIDC/JWT**, and **AI Agents**.
- **Enterprise Supply Chain & Operations:** `Mulk.toml` LTS editions (`2026`/`2027`), `Mulk.lock` (`mulk approve`), `MulkHub` (`mulk new` / `mulk add`) with **CycloneDX 1.6 VEX** & **Multi-BOM** (SBOM/CBOM/ML-BOM/HBOM), Ed25519 signing (`mulk keygen`/`verify`), air-gapped `mulk bundle`, `MulkDbg` DAP (`mulk debug`), `mulk sim`, `mulk ota`, `mulk otel`, and **Stage-2 Byte-for-Byte Self-Hosting** (`mulk selfhost`).

---

## Verified Benchmarks & Test Coverage

All numbers below were directly measured on `macos-aarch64` (`--release`):
- **2 kHz Control Loop Harness (`mulk bench`):** **`0 ns` P50 · `42 ns` P99 · `19.9 ns` jitter** vs C/pthread ROS 2 baseline (`83 ns` P50 · `166 ns` P99 · `23.6 ns` jitter).
- **Zero-Heap Boundary Schemas:** **~5.3M JSON validations/sec** (`Uuid` + `Port`) and **~12.9M dual Form + `@wire` pairs/sec** (`~32–34 KB` native binaries).
- **Constant-Time Crypto Loop:** **~285M `ctSelect` + AEAD ops/sec** (`3.5 ns/op`).
- **Full Suite:** **`166` passing Rust workspace tests** · **`27/27` examples passing `mulk ci`** · **`7` native `test "..."` suites (`stdlib_test.mlk`, `crypto_sync_test.mlk`, `net_auth_data_test.mlk`, `db_web_test.mlk`, `db_orm_test.mlk`, `id_muid_test.mlk`, `ws_sse_test.mlk`)** · **`Stage-2 == Stage-3` byte-for-byte self-hosting verified** (`mulk selfhost`) · **`std.id` `MUID-256 PQ` + `mulk.db` ORM + `mulk.web` (HTTP, RFC 6455 WebSocket & SSE)** · ***The Mulk Book* (`book/01`–`book/05`)**.

---

## Code in One Sight

### Hard Real-Time Robotics (`examples/first_loop.mlk`)
```mlk
module robot.actuator

import std.units.{Radians, NmPerRad}
import hal.{canBus, npu0, radio}

task balanceRobot
    every: 500.us
    memory: noHeap
    allow: [canBus, npu0, radio]
{
    let angle: Radians = 0.35.rad
    let stiffness: NmPerRad = 42.0.NmPerRad
    let torque = angle * stiffness
    send torque to canBus
    let sealed = encrypt torque with secret deviceKey
    send sealed to radio
}
```

### Zero-Heap Backend Config, Database & Queue (`examples/commerce_order_hub.mlk`)
```mlk
import std.core.env.{loadDotEnv}
import std.data.redis.{redisConnect, redisSet, redisGet, redisClose}
import std.data.sqlite.{sqliteOpen, sqliteInsert, sqliteClose}
import std.data.postgres.{pgConnect, pgInsertLedger, pgClose}
import std.data.bullmq.{queueOpen, queueAdd, queueTakeNext, queueComplete}
import mulk.schema.{Slug, Port, check, parse}
```

---

## Quick Start

### 1. Install `mulk`, `mulk-lsp` & IDE Extension (macOS / Linux)

Requires `rustc`/`cargo` and `clang` (or `gcc`):

```bash
./scripts/install.sh --from-source
source ~/.zshrc   # or restart your shell
```

This builds release binaries into `~/.mulk/bin/` (`mulk`, `mulk-lsp`), copies `std/`, and automatically links the official **`mulk-lang`** extension into **Antigravity IDE**, **VS Code**, and **Cursor**.

To uninstall cleanly anytime:

```bash
mulk uninstall --dry-run
mulk uninstall
```

### 2. Build, Verify & Run Without Global Install

```bash
# Build workspace & run all 159 verification tests
cargo build --manifest-path stage0/Cargo.toml --workspace
cargo test --manifest-path stage0/Cargo.toml --workspace

# Verify host toolchain, zero-trust manifest, and Stage-2 self-hosting
./stage0/target/debug/mulk doctor
./stage0/target/debug/mulk approve --check
./stage0/target/debug/mulk selfhost --diag=json

# Run all 20 real-world examples & CI gate
./stage0/target/debug/mulk ci --diag=json examples
./stage0/target/debug/mulk run examples/commerce_order_hub.mlk
./stage0/target/debug/mulk run examples/alpha6_stage2_ecosystem.mlk
```

### 3. Start a New Edition `2026` LTS Project

```bash
mulk new my_robot --edition=2026
cd my_robot
mulk add org.mulk/json_fast
mulk check src/main.mlk
mulk run src/main.mlk
```

---

## Learning Path & Documentation

| Resource | Audience & Purpose |
| :--- | :--- |
| **[Zero-to-Hero Handbook](docs.md)** | Complete progressive guide (Why Mulk -> Basics -> Ownership/SI/Frames -> RT/NPU/WASM/.env/Data -> Enterprise Compliance -> Side-by-Side C++/ROS2, Rust, Zig, Go, Python, TS comparisons) |
| **[The Mulk Book](book/README.md)** | Edition `2026` LTS chapters & migration guides for C++/ROS 2, Rust, and Python/TypeScript teams |
| **[20 Workspace Examples](examples/)** | Runnable real-world apps across robotics, ADAS, medical, fintech, grid, space, Edge NPU, HTTP/3/PQ crypto, `.env`/Redis/Valkey/SQLite/PostgreSQL/BullMQ, and `@abi(stable)` |
| **[IDE Extension Docs](editors/vscode-mulk/README.md)** | Official Antigravity / VS Code / Cursor extension with `mulk-lsp` IntelliSense, Hover, Quick Fixes, Formatter, Snippets & `MulkDbg` DAP |
| **[Feature Spec](mulklang_complete_feature_specification.md)** | Complete feature matrix & `v0.1-alpha` → `v0.1-alpha-6` checklist |
| **[Roadmap](ROADMAP.md)** · **[Changelog](CHANGELOGS.md)** | Streamlined release train & detailed version release notes |

---

## Story, Purpose & Sponsors

**The Vision Behind Mulk:**  
The next era of critical engineering will be built by **humans and AI systems working side-by-side**—spanning autonomous robotics, edge AI silicon, and zero-trust cloud infrastructure. Today's toolchains fragment that work across fragile low-level C/C++, garbage-collected API layers, and bolt-on security checks.

**Mulk** was architected from first principles by **Tayyab Mughal** (**Computer & AI Systems Architect**, Pakistan) in collaboration with his AI engineering partner—created as a lasting gift for his son **Issa Mughal** and future generations of engineers building resilient, high-integrity technology that empowers humanity and intelligent machines alike.

**Founder & Dedication:**  
* **Founder & Chief Architect:** **Tayyab Mughal** — Computer & AI Systems Architect (Pakistan)  
* **Dedicated To:** **Issa Mughal** and the next decades of engineers building enduring systems for mankind and machines  

**Project Sponsors:**  
Supported by **[SadaSend](https://www.sadasend.com)** and **[DataDaur](https://www.datadaur.com)**.

---

## Repository Layout

| Path | Purpose |
| :--- | :--- |
| [stage0/](stage0/) | Bootstrap Rust workspace (`ast`, `lexer`, `parser`, `sema`, `codegen`, `cli`, `lsp`) |
| [compiler/](compiler/) | Stage-1 & Stage-2 self-hosted `.mlk` compiler (`compiler/main.mlk`, `mulkir`, native emitters) |
| [std/](std/) | Zero-GC `.mlk` stdlib & C interop (`core/env`, `data/{redis,sqlite,postgres,bullmq,drivers}`, `net`, `crypto`, `robot`, `schema`, `sync`, `tensor`, `units`) |
| [examples/](examples/) | `20` runnable real-world `.mlk` examples |
| [editors/](editors/) | Official `vscode-mulk` extension + `tree-sitter-mulk` grammar |
| [book/](book/) · [spec/](spec/) | *The Mulk Book* (`2026` LTS) & frozen language specifications |
| [benchmarks/](benchmarks/) | 2 kHz control loop benchmark (`ros2-vs-mulk`) |
| [scripts/](scripts/) · [packaging/](packaging/) | Release tarball builder, installer (`install.sh`), uninstaller, Homebrew formula |

---

## License

Dual-licensed under Apache-2.0 or MIT ([LICENSE](LICENSE)).
