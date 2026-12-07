# Mulk Core Services & Ecosystem Architecture (`mulk-core-services.md`)

* **Language:** Mulk (`.mlk`)
* **Ecosystem Brand:** Mulk (`mulklang.org`, `github.com/mulklang`)
* **Core Philosophy:** **Zero Tooling Fragmentation.** Older languages forced communities to invent third-party tools like Biome (unified linting/formatting) and Pyrefly (high-speed type checking and LSP) years later to fix slow, scattered ecosystems. Mulk builds its entire developer experience on **one shared compiler query engine**, shipping every core tool natively inside the single `mulk` binary from day one.

---

## 1. Core Developer Toolchain (Built Into the Single `mulk` Binary)

All eight tools share the exact same incremental AST, semantic graph, and capability verifier inside `mulkc`—meaning your editor, formatter, linter, compiler, and AI coding agents never disagree.

### 1.1 `MulkLS` — High-Speed Native Language Server (LSP)
* **Purpose:** Delivers sub-50ms IDE intelligence modeled on the multi-threaded incremental performance of modern checkers like Pyrefly and `rust-analyzer`.
* **Key Capabilities:**
  * Live inline hints for inferred SI physical units (`Nm`, `us`, `rad`), spatial frames (`BodyFrame`), and `Tensor` shapes.
  * Instant red squiggles for ownership violations (`read`/`edit`/`take`), missing `allow` capabilities, and `secret` taint leaks as you type.
  * Go-to-definition, safe cross-workspace refactoring, and hover previews showing computed worst-case execution time ($\text{WCET}_{\text{est}}$) for `every:` real-time tasks.

### 1.2 `MulkFmt` — Zero-Config Canonical Formatter (`mulk fmt`)
* **Purpose:** Eliminates bikeshedding and style diffs across Human + AI pull requests with one universal formatting standard.
* **Key Capabilities:**
  * Inspired by Biome's fault-tolerant CST (Concrete Syntax Tree) architecture—formats even incomplete or partially malformed `.mlk` files cleanly on save.
  * Automatically sorts and groups dot-path `import` blocks and aligns `task` capability headers (`every:`, `memory:`, `allow:`) for instant one-sight readability.
  * Runs in milliseconds across thousands of files with zero configuration flags.

### 1.3 `MulkLint` — AI-Era Static Analyzer (`mulk lint`)
* **Purpose:** Catches subtle logic bugs, security regressions, and common AI-generated antipatterns before human code review begins.
* **Key Capabilities:**
  * Separates **safe auto-fixes** (semantically identical cleanups applied automatically via `mulk check --write`) from **unsafe fixes** (behavioral suggestions requiring human confirmation).
  * Enforces Mulk-specific rules: overly broad capabilities (suggesting `net.only(...)`), redundant heap allocations, unused `secret` variables, and AI "type-widening" shortcuts.
  * Includes a dedicated `mulk ci` read-only mode that runs formatting, linting, type checking, and security verification in one fast pass with clean CI logs.

### 1.4 `MulkPkg` — Zero-Trust Package Manager (`mulk add` / `mulk approve`)
* **Purpose:** Deterministic dependency resolution engineered specifically to eliminate supply-chain poisoning and AI slopsquatting.
* **Key Capabilities:**
  * Enforces pure-by-default dependencies (`allow = []`)—imported libraries cannot touch the network, filesystem, environment, or hardware unless explicitly authorized in the root `Mulk.toml`.
  * **Zero install-time or build-time scripts** (`allowBuildScripts = false`).
  * Binds every dependency in `Mulk.lock` to a verified publisher identity and content-addressed SHA-256 hash.
  * Requires explicit human cryptographic approval (`mulk approve`) when an AI agent proposes a brand-new external package.

### 1.5 `MulkTest` & `MulkBench` — Deterministic Test & WCET Runner (`mulk test` / `mulk bench`)
* **Purpose:** Unified verification for unit tests, property-based fuzzing, and real-time latency regression checks.
* **Key Capabilities:**
  * Runs parallel isolated unit tests with mockable capabilities (injecting fake clocks, simulated CAN buses, or in-memory sockets without touching OS state).
  * Built-in property/fuzz testing for parsers and cryptographic boundaries.
  * `mulk bench` measures throughput (ops/sec), memory high-water marks, P99/P99.9 tail latency, and real-time jitter against hard $\text{WCET}_{\text{est}} \le \text{deadline}$ budgets.

### 1.6 `MulkDoc` — Living Contract & API Documentation (`mulk doc`)
* **Purpose:** Generates fast, searchable HTML/Markdown documentation directly from `///` comments and compiler metadata.
* **Key Capabilities:**
  * Automatically renders each function's required `allow` capabilities, `secret` boundaries, SI unit signatures, fixed `Tensor` dimensions, and `requires`/`ensures` formal contracts.
  * Generates clean, compact LLM-optimized reference summaries (`mulk doc --llm`) so AI teammates stay accurate on internal private APIs.

### 1.7 `MulkBindgen` — Zero-Friction Polyglot Interop (`mulk bindgen`)
* **Purpose:** Enables incremental enterprise adoption without rewriting existing systems from scratch.
* **Key Capabilities:**
  * **Inbound:** Ingests C headers directly (`import c "cuda_runtime.h"`) and maps unsafe C boundaries behind safe, capability-wrapped Mulk interfaces.
  * **Outbound:** Exports compiled Mulk `.a`/`.so`/`.dylib` libraries with auto-generated C/C++ headers, Python wheels, and TypeScript/Node.js N-API bindings.

### 1.8 `MulkMCP` — Native Compiler MCP Server (`mulk mcp`)
* **Purpose:** Bridges Mulk directly to autonomous AI coding agents via the Model Context Protocol (MCP).
* **Key Capabilities:**
  * Exposes live compiler tools to AI teammates: `check_file`, `inspect_ast`, `explain_capability_error`, `query_wcet_budget`, and `list_approved_packages`.
  * Feeds structured `--diag=json` proof obligations directly to agents so they self-correct ownership, unit, tensor-shape, or real-time violations in a single loop—and prevents agents from hallucinating non-existent libraries.

---

## 2. Ecosystem & Cloud Services

Infrastructure services hosted or distributed by Mulk to power global adoption, security compliance, and instant onboarding.

### 2.1 `MulkHub` (`pkg.mulklang.org`) — Signed Package Registry
* **Role:** The official, zero-trust repository for public and private Mulk packages.
* **Core Features:**
  * Mandatory publisher namespace verification (`org.mulk/*`, `corp.acme/*`) and cryptographic package signing.
  * Automated capability-summary badges displayed on every package page (e.g., `Capabilities: NONE [Pure Math]` vs. `Capabilities: [net]`).
  * Supports self-hosted private mirrors for air-gapped defense, automotive, and enterprise networks.

### 2.2 `MulkUp` (`get.mulklang.org`) — Toolchain Manager & Air-Gapped Distributor
* **Role:** Single-command installation and reproducible version management across Linux, macOS, Windows, and ARM64 edge boards.
* **Core Features:**
  * Switches cleanly between `stable`, `lts` (5–10 year enterprise security branches), and `nightly` editions.
  * Ships **100% offline, air-gapped enterprise tarballs** containing `mulkc`, standard libraries, and cross-compilation sysroots with zero telemetry or license-server phone-home.

### 2.3 `MulkPlay` (`play.mulklang.org`) — Interactive Browser Playground
* **Role:** Instant zero-install onboarding for developers, students, CTOs, and technical docs.
* **Core Features:**
  * Compiles and runs Mulk in the browser via WebAssembly.
  * Side-by-side live inspector tabs showing: **AST**, **MulkIR**, **Capability Graph**, **Estimated WCET Cycles**, and generated **ARM64/x86_64 Assembly**.

### 2.4 `MulkAudit` — Compliance, Multi-BOM & Advisory Service (`mulk audit`)
* **Role:** Turns months of enterprise regulatory paperwork (EU CRA, CISA, FDA, UN R155 / ISO 21434) into a single build command.
* **Core Features:**
  * Auto-generates signed **OWASP CycloneDX 1.6 (ECMA-424)** and **SPDX** artifacts on every `mulk build --release`, covering:
    * **SBOM** (Software Bill of Materials & pinned dependency tree)
    * **CBOM** (Cryptography Bill of Materials — exact algorithms, key lengths, and `secret` boundaries)
    * **ML-BOM** (AI/ML model weights, quantization formats, and accelerator targets)
    * **HBOM** (Target hardware silicon, MCU/NPU triples, and HAL drivers)
  * Emits a machine-readable **Zero-Unsafe & Capability Audit Report** detailing every line of code touching FFI or hardware I/O.
  * Syncs against an open, signed vulnerability advisory feed (VEX-compatible) for rapid 24-hour incident reporting.

---

## 3. Official Core Packages (`org.mulk/*`)

Maintained alongside the compiler with strict capability ceilings, zero hidden heap allocations, and colorless structured concurrency.

| Package | Primary Domain | Brief & Technical Capabilities |
| :--- | :--- | :--- |
| **`mulk.hal`** | Bare-Metal IoT & Machines | Type-safe `@mmio` register maps, ownership-tracked DMA buffers, and native drivers for **CAN-FD**, **EtherCAT**, **SPI**, **I2C**, **UART**, **PWM**, and **GPIO** across ARM64, Cortex-M (`thumbv8m`), and RISC-V. |
| **`mulk.bus`** | Robotics & Physical AI | Lock-free, wait-free SPSC/MPMC pinned shared-memory rings, hardware-timestamped `SensorFrame` synchronization, deterministic **supervision trees** (`supervise`), and a zero-copy **ROS 2 / Zenoh** bridge. |
| **`mulk.tensor`** | Edge AI & Accelerators | Compile-time fixed-shape `Tensor<[M, N], f16>` operations, fused MLIR / PTX / SPIR-V kernel lowering (`on: npu0`), weight quantization (`f16`/`bf16`/`int8`/`int4`), and zero-copy **ONNX** & **Safetensors** loaders. |
| **`mulk.crypto`** | Cybersecurity & Crypto | Audited, constant-time `secret`-tainted primitives: **ChaCha20-Poly1305**, **AES-GCM**, **SHA-256 / SHA-3 / BLAKE3**, **Ed25519**, **X25519**, **TLS 1.3**, and NIST post-quantum **ML-KEM** & **ML-DSA**. Zero branches on secret data + guaranteed memory scrubbing. |
| **`mulk.net`** | Cloud & Edge Infra | `io_uring` / `kqueue` thread-per-core networking for **TCP**, **UDP**, **QUIC**, **HTTP/3**, **gRPC**, and **WebSockets** paired with `@wire` zero-serialization packet layouts and narrowed `net.only(...)` capabilities. |
| **`mulk.data`** | Databases & Queues | **3-Tier Connectivity Stack** (detailed in Section 4 below): ADBC v1.1.0 universal SQL bridge, `librdkafka` wrapper, pure-Mulk **RESP3** (Redis/Valkey/BullMQ), **PostgreSQL v3 binary**, **MQTT 5 / NATS**, and embedded edge storage. |
| **`mulk.sim`** | Robotics Testing & CI | Deterministic headless hardware, sensor-noise, CAN-bus, and physics simulation runtime allowing CI pipelines to replay real robot edge cases identically on every commit (`mulk sim`). |
| **`mulk.otel`** | Production Observability | Zero-overhead **OpenTelemetry** distributed tracing, structured metrics, and ring-buffered **flight-recorder crash dumps** that capture the last milliseconds before a hardware or network fault. |

---

## 4. Deep-Dive: `mulk.data` 3-Tier Database & Queue Strategy

Rather than writing dozens of fragmented drivers from scratch, `mulk.data` delivers immediate enterprise compatibility through three tiers—all enforcing compile-time parameterized queries (no SQL injection), `secret` storage protection, and colorless concurrency (`parallel` / `within`):

### Tier 1: Day-1 Universal Bridges (via Native C ABI)
* **Apache Arrow ADBC (`mulk.data.adbc`):** Implements the ADBC v1.1.0 C driver interface once to unlock PostgreSQL, MySQL/MariaDB, ClickHouse, DuckDB, SQLite, SQL Server, and Arrow Flight SQL (InfluxDB, Dremio, StarRocks). Streams columnar Arrow batches directly into Mulk `Tensor` memory with zero row-by-row serialization.
* **Kafka & Redpanda (`mulk.data.kafka`):** Clean, capability-checked Mulk wrapper around battle-tested `librdkafka`, providing immediate production support for Exactly-Once Semantics (EOS), SASL/OIDC, consumer rebalancing, and multi-million msg/sec throughput.

### Tier 2: Pure-Mulk Zero-Dependency "Super-Protocols"
* **RESP3 (`mulk.data.resp`):** Native `io_uring` wire client unlocking **Redis**, **Valkey**, **Dragonfly**, **Garnet**, and **KeyDB** with zero heap churn.
* **PostgreSQL v3 Binary (`mulk.data.pg`):** Native binary wire driver unlocking **PostgreSQL**, **pgvector**, **TimescaleDB**, **CockroachDB**, **Supabase**, **Neon**, and **YugabyteDB** in a single standalone binary.
* **MQTT 5 & NATS (`mulk.data.mqtt`, `mulk.data.nats`):** Ultra-lightweight telemetry and messaging protocols running identically on bare-metal robots/MCUs and cloud fleet brokers.
* **Embedded Edge KV (`mulk.data.local`):** Zero-network local persistence for offline robots and IoT gateways (bootstrapped via SQLite C import, followed by a pure-Mulk WAL engine).

### Tier 3: Polyglot Queues & Unified Interface
* **BullMQ Client (`mulk.data.bullmq`):** Built directly on Mulk's pure RESP3 client so bare-metal Mulk workers can pull and process `bull:<queue>:` jobs pushed by existing Node.js/TypeScript or Python services—an immediate drop-in enterprise adoption wedge.
* **Unified `std.queue` Abstraction:** One clean, backpressure-aware queue API backed by pluggable adapters (`BullMQ/Redis`, `Kafka`, `Postgres`, `NATS`) so teams switch infrastructure without rewriting business logic.

---

## 5. Editor, IDE & CI/CD Integrations

### 5.1 `Mulk Tree-sitter`
* Official incremental syntax-highlighting and structural-editing grammar (`tree-sitter-mulk`) powering GitHub syntax highlighting, Neovim, Zed, Helix, Emacs, and documentation sites.

### 5.2 Official IDE Extensions
* Thin, zero-bloat official extensions for **VS Code**, **Cursor**, **Zed**, and **JetBrains IDEs** that delegate 100% of parsing, formatting, linting, and diagnostics to `MulkLS`—guaranteeing identical behavior across every editor.

### 5.3 `Mulk CI` (GitHub Actions & GitLab CI)
* Official pre-built CI templates (`mulklang/setup-mulk`, `mulklang/ci-verify`) that automate:
  * `mulk ci` (format + lint + type/capability/secret check).
  * `mulk test` + `mulk sim` deterministic simulation suites.
  * `mulk bench --fail-on-wcet-regression` real-time timing gates.
  * `mulk build --release` with signed CycloneDX 1.6 SBOM/CBOM/ML-BOM attestation upload.

---

## 6. Parallel Ecosystem Build Schedule (Aligned to `ROADMAP.md`)

Do not build all services simultaneously. Ship them strictly in sync with compiler milestones:

| Milestone | Core Toolchain | Cloud & Compliance Services | Official Packages (`org.mulk/*`) | Editor & CI |
| :--- | :--- | :--- | :--- | :--- |
| **`v0.1-alpha` – `v0.1-alpha-5` (Shipped)** | `MulkFmt`, `MulkTest`, `MulkLS`, `MulkLint`, `MulkPkg`, `MulkMCP`, `MulkProf`, `MulkBindgen`, `mulk quant`/`probe`/`flash`/`monitor`, `--emit-wasm`, generics/`trait`/`impl`/`throws`/`parallel`/`Channel`, `ctSelect` `CMOV`/`CSEL` audit | `MulkAudit` (CycloneDX 1.6 Multi-BOM), `MulkPlay` (`wasm32-wasip3`), `MulkUp` (`install.sh`/`uninstall.sh`) | `std.robot` (CAN-FD/EtherCAT/`shm_ring`), `std.net` (`io_uring` HTTP/3, `http`/`auth`/`agent`), `std.data` (ADBC/Kafka/RESP3/MQTT5/PG3), `std.crypto` (AEAD + ML-KEM/ML-DSA), `mulk.schema` (OpenAPI 3.1, `form`, `env`, `@wire`) | `tree-sitter-mulk`, `vscode-mulk`, `mulk ci` |
| **`v0.1-alpha-6` (Stage-2 Self-Hosted Scale)** | `MulkDbg` (DAP), `mulk new`/`mulk add`, Stage-2 `mulkc` (retiring `stage0/`) | `MulkHub` (public + private mirrors, VEX), `mulk ota`, `mulk otel` | Full fleet `mulk.sim`, `mulk.bus` ROS 2 bridge, PQ registry extensions | JetBrains plugin, enterprise compliance runners |