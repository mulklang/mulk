# Mulk (`mulk` / `mulkc`) Zero-to-Hero Guide for Humans, AI Agents & Enterprise Standards (`0.1.0-alpha-4` · Edition `2027` preview)

> **One-Sight Bare-Metal Language for Human + AI Engineering**  
> Robotics · Physical AI · Hard Real-Time Systems · Zero-Trust Security · Cryptography

This handbook takes **both human engineers and AI coding agents** from first principles (**Zero**) to production multi-target robotics, Physical AI, Edge NPU/WASM, zero-trust cloud/data security, `mulk.db` compile-time ORM, Non-SQL (`std.data.mongo`, `std.data.dynamo`) & VectorDB (`std.db.vector`), queues (`std.data.bullmq`), IoT, infra, cloud, `mulk.web` 7-layer HTTP/WebSocket/SSE engine, and compliance automation (**Hero**). It explains **why Mulk exists and who it serves**, provides runnable workflows across every checked example file (including the 4-tier step-by-step curriculum, domain blueprints, multi-module projects & the `guarantee_rover` soundness suite in [examples/README.md](examples/README.md)) and the native `tests/*.mlk` suites, includes **side-by-side code comparisons** against **C++20 / ROS 2**, **Rust**, **Zig**, **Go**, **Python (Pydantic)**, and **TypeScript (Zod)**, and documents **Industry Standards & Compliance**. For structured chapter-by-chapter learning, see ***The Mulk Book*** ([book/README.md](book/README.md)).

---

## Table of Contents

0. [Why Mulk? Who Is It For & Real-World Use Cases](#0-why-mulk-who-is-it-for--real-world-use-cases)
1. [Quick Start: Build, Test & Run All Examples & Guarantee Rover](#1-quick-start-how-to-build-run-and-test-mulk)
2. [Part 0 — Human + AI Parallel Engineering Guide](#2-part-0--human--ai-parallel-engineering-guide)
3. [Part I — Basics: Constitutional Laws, Syntax & First Programs](#3-part-i--basics-constitutional-laws-syntax--first-programs)
4. [Part II — Intermediate: Ownership, Physical Units, Spatial Frames & Zero-Trust](#4-part-ii--intermediate-ownership-physical-units-spatial-frames--zero-trust)
5. [Part III — Advanced: Hard Real-Time, Structured Concurrency, Fieldbus, NPU, WASM & Stage-1](#5-part-iii--advanced-hard-real-time-structured-concurrency-fieldbus-npu-wasm--stage-1)
6. [Part IV — Enterprise: Zero-Trust Supply Chain, Multi-BOMs, Ed25519 Signing & Industry Standards](#6-part-iv--enterprise-zero-trust-supply-chain-multi-boms-ed25519-signing--industry-standards)
7. [Part V — Side-by-Side Famous Programming Language Code Comparisons](#7-part-v--side-by-side-famous-programming-language-code-comparisons)
8. [Appendix — Complete CLI Flags & Diagnostic Code Reference](#8-appendix--complete-cli-flags--diagnostic-code-reference)
9. [`mulk.db` Compile-Time Relational ORM Guide (For Humans & AI Agents)](#9-mulkdb-compile-time-relational-orm-guide-for-humans--ai-agents)
10. [Domain Architecture Guides: Web Framework, Databases, Queues/BullMQ, IoT, AI, Infra & Cloud](#10-domain-architecture-guides-web-framework-databases-queuesbullmq-iot-ai-infra--cloud)

---

## 0. Why Mulk? Who Is It For & Real-World Use Cases

### 0.1 Why Mulk? (The Problem It Solves)

Modern physical-AI, safety-critical, and high-security systems suffer from **stack fragmentation**:

1. **C / C++ (`ROS 2` / bare-metal):** Gives low-level hardware control, but leaves teams fighting memory bugs, hidden global state, GC-free manual lifetimes, unit mix-ups (mixing `Meters` with `Radians` or `LidarFrame` with `BodyFrame`), and unverified worst-case execution time (**WCET**).
2. **Python / TypeScript / Go (`FastAPI`, `Pydantic`, `Zod`):** Great for API schemas and AI agent tooling, but rely on garbage collection and dynamic runtimes that cannot safely run in 500 µs motor loops or bare-metal firmware.
3. **Bolt-On Security & Compliance:** Timing side-channels (`secret` keys in branches), third-party supply-chain risk (`build.rs` / `npm postinstall` / ambient network access), CycloneDX SBOMs, and Ed25519 provenance signing are usually stitched together externally across CI scripts—if enforced at all.

**Mulk unifies all three layers in one 29-keyword language and single `mulk` CLI:**
* **Zero Garbage Collection & Hard Real-Time by Construction:** Static ownership (`read` / `edit` / `take`) + `memory: noHeap` + bounded loops + compiler-checked WCET budgets (`every: 500.us`).
* **Physical & Mathematical Safety in the Type System:** Dimensional SI units (`Meters`, `Seconds`, `NewtonMeters`), robotics spatial coordinate frames (`BodyFrame` vs `LidarFrame`), and `Tensor<[R, C], f16>` matrix shapes are verified at compile time.
* **Zero Ambient Authority (`allow: [...]`):** Functions are pure by default (`allow: []`). Even third-party packages verified in `Mulk.lock` are statically blocked from hidden network, disk, or build-script execution.
* **Built-In Security & Zero-Heap Boundary Schemas:** `secret` taint tracking + constant-time `ctSelect` (`CMOV`/`CSEL`), FIPS 203/204 post-quantum crypto wrappers, and zero-allocation `mulk.schema` validation for JSON, URL Form, Env, `@wire` (`MWIR:`), and OpenAPI 3.1.
* **Built for Human + AI Collaboration:** No macros, deterministic canonical formatting (`mulk fmt`), structured JSON diagnostics (`--diag=json`), and an embedded Model Context Protocol server (`mulk mcp`).

---

### 0.2 Who Is Mulk For?

| Audience | What They Struggle With Today | How Mulk Helps Them Directly |
| :--- | :--- | :--- |
| **Robotics, Autonomous Systems & Drone Engineers** | ROS 2 C++ jitter spikes, frame transform mix-ups (`world` vs `body`), runtime mutex stalls | Deterministic 1–2 kHz `every:` loops (`0 ns` P50 / `42 ns` P99 in `mulk bench`), SocketCAN-FD & EtherCAT PDO, SPSC wait-free rings, compile-time `Frame` checks (`[E0313]`) |
| **Physical AI & Edge NPU / GPU Developers** | Shape mismatches crashing late on hardware, PyTorch/ONNX C++ glue, malloc overhead | Compile-time `Tensor<[R, C], f16>` matmul shape checking (`[E0312]`), `StaticArena<N>`, `on: npu0`, `mulk quant` INT8/FP16 sizing, and C23 / MLIR / PTX / SPIR-V targets |
| **Automotive, Medical & Industrial Safety Teams** | Manual unit-conversion errors, MISRA rule subsets without language enforcement, firmware audit fatigue | Native SI dimensional units (`[E0310]`), `requires:`/`ensures:` static contracts, no recursion/heap in RT (`[E0401]`–`[E0407]`), `mulk flash` & `mulk monitor` |
| **Cloud, FinTech & Security Architects** | Data parsing latency, JWT/PII leaks in logs, secret-dependent branch timing attacks, weak dependency governance | Hardware `secret` redaction & branchless `ctSelect` (`[E0510]`, audited `declassify`), canonical sysroot `std.*` resolution, real ChaCha20-Poly1305 `Sealed<T>` (`encrypt`/`decrypt`), SHA-256/X25519 + prototype PQ helpers, typed sinks with provenance labels, fail-closed `Mulk.toml`/`Mulk.lock` (`requireSignedPackages = true`), Ed25519 `--release` signing + Multi-BOMs, OpenAPI 3.1 + `@wire` validation |
| **AI Coding Agents & Developer Platform Teams** | LLMs hallucinating C++/Rust macros, slow grep-edit debug loops, bad API schema output | Tiny 29-keyword surface, `mulk mcp` (`check_file`, `inspect_ast`, `query_wcet_budget`), single-pass `--diag=json`, `schemaAgentHint()` |

#### When Mulk Is *Not* the Right Fit (Honest Trade-Off)
* Use **Python / TypeScript** if you want ad-hoc exploratory notebooks, quick browser DOM scripting, or rich GUI desktop frameworks with large dynamic ecosystems.
* Choose **Mulk** when you need **predictable sub-millisecond timing, explicit permission boundaries (`allow`), static unit/shape correctness, zero-heap validation, or hardware-near security in a compact codebase humans and AI can audit together**.

---

### 0.3 Real-World Industry Use Cases (Mapped to Runnable Examples)

| Industry / Domain | Concrete Use Case | Language Guarantees Enforced | Runnable Workspace Showcase |
| :--- | :--- | :--- | :--- |
| **Legged Robotics & Humanoids** | 2 kHz balance & joint actuator control + NPU gait inference + encrypted telemetry | `every: 500.us`, `memory: noHeap`, `NewtonMeters` SI torque limits, `encrypt ... with` radio sealing | [first_loop.mlk](examples/first_loop.mlk), [robot_supervisor.mlk](examples/robot_supervisor.mlk) |
| **Industrial Fieldbus & Actuators** | SocketCAN-FD + EtherCAT PDO cyclic frames with NPU fault classification | Deterministic cycle WCET, `std/robot/canfd_ecat_rt.h` zero-heap PDO frames, `on: npu0` dispatch | [alpha4_fieldbus_npu.mlk](examples/alpha4_fieldbus_npu.mlk), [industrial_plc_safety.mlk](examples/industrial_plc_safety.mlk) |
| **Autonomous Vehicles (ADAS / UAV)** | Emergency braking & drone flight attitude fusion across `LidarFrame` -> `BodyFrame` | Spatial frame mismatch error `[E0313]`, exhaustive unit/payload `enum` state machine matching (`[E0314]`), `every: 1.ms`–`2.ms` | [autonomous_braking_adas.mlk](examples/autonomous_braking_adas.mlk), [drone_flight_controller.mlk](examples/drone_flight_controller.mlk), [robotics_state_machine.mlk](examples/robotics_state_machine.mlk) |
| **Medical & Critical Control Devices** | 1 kHz infusion pump dosing & rate safety interlocks | `requires:` / `ensures:` contracts (`[E0315]`), `limit` range bounds, zero dynamic allocation | [medical_infusion_pump.mlk](examples/medical_infusion_pump.mlk) |
| **Energy & Aerospace Telemetry** | Smart-grid 3-phase inverter MPPT & 100 Hz CubeSat beacon downlink | Sealed secret beacons, SPSC wait-free telemetry buffering, bounded execution (`[E0402]`) | [smart_grid_inverter.mlk](examples/smart_grid_inverter.mlk), [satellite_obc_telemetry.mlk](examples/satellite_obc_telemetry.mlk) |
| **Edge AI & Embedded Inference** | Low-latency on-device policy scoring inside strict 512-byte scratchpads | `Tensor<[2, 4], f16>` * `Tensor<[4, 1], f16>` shape verification, `StaticArena<512>`, `mulk quant --dtype=int8` (4x footprint cut) | [edge_npu_inference.mlk](examples/edge_npu_inference.mlk) |
| **Zero-Trust Cloud & FinTech APIs** | High-throughput HFT FIX order / API boundary validation & OpenAPI 3.1 contracts | Zero-heap `mulk.schema` validation (~5.3M JSON docs/s, ~12.9M Form+Wire pairs/s measured in `--release`), `[REDACTED]` secrets, unknown field rejection | [schema_api_gateway.mlk](examples/schema_api_gateway.mlk), [financial_fix_validator.mlk](examples/financial_fix_validator.mlk) |
| **Post-Quantum Data & Mesh Gateways** | `io_uring` HTTP/3 + Kafka/ADBC/RESP3/MQTT5/PG3 pipelines with RFC 7519 HS256 JWT + RFC 8439 ChaCha20-Poly1305 AEAD (`Sealed<T>`) + X25519 + SHA-256 | `secret` taint flow (`[E0510]`), constant-time `ctSelect`, canonical toolchain `std.*` trust, RFC 8439/7748/7519 crypto, OpenAPI 3.1 + Form + `@wire` validation | [alpha5_cloud_data_pq.mlk](examples/alpha5_cloud_data_pq.mlk), [zero_trust_vault.mlk](examples/zero_trust_vault.mlk), [aead_secret_gateway.mlk](examples/aead_secret_gateway.mlk) |
| **Modern Systems, Overflow & Concurrency** | Checked signed/narrow integer arithmetic, `wrappingAdd`/`saturatingAdd`/`checkedAdd`, `latest ... or` Optionals/Channels, generics, `impl`, `while`/`break`/`continue` | Static monomorphization (`fn__mono`), runtime overflow traps vs explicit wrapping/saturating math, zero-GC `Channel`, C11 `_Atomic` SPSC ring, embedded `test "..."` suites | [modern_systems_showcase.mlk](examples/modern_systems_showcase.mlk), [alpha3_concurrency_traits.mlk](examples/alpha3_concurrency_traits.mlk), [checked_arithmetic_safety.mlk](examples/checked_arithmetic_safety.mlk) |
| **Compile-Time Multi-Tenant ORM (`mulk.db`)** | Embedded `libsqlite3` FK/`CHECK`/`SAVEPOINT`, fluent queries (`db.only(tables: [...])`), prepared `sql(\())`, PG Wire v3 binary & Arrow batches | `[E0601]`–`[E0605]` offline SQL/N+1/BOLA verification, `[E0510]` `@encrypted(.aead)` column tainting, `[DB01]`/`[DB02]` migration guardrails | [orm_fullstack_app.mlk](examples/orm_fullstack_app.mlk), [multi_tenant_saas_ledger.mlk](examples/multi_tenant_saas_ledger.mlk) |
| **Post-Quantum Distributed Identity (`std.id`)** | `MUID-256 PQ` (256-bit ChaCha20 + atomic ns monotonic Base32 + CRC-16) & `MUID-128s` UUIDv7 interop | Compile-time phantom entity isolation `Muid<Record>` (`[E0308]`/`[E0601]`), SHA-256 content IDs (`muidFrom`), API blinding (`muidMask`) | [muid_pq_identity.mlk](examples/muid_pq_identity.mlk) |
| **Physical AI Edge-to-Cloud Persistence** | Quadruped telemetry WAL + local SQLite `CHECK` interlocks + `@outbox` sync + vector `<=>` distance | Zero-malloc embedded SQLite3, `SAVEPOINT` abort recovery, `dbVectorCosineDist`, Arrow batch reduction | [edge_robot_sqlite_sync.mlk](examples/edge_robot_sqlite_sync.mlk), [orm_web_fullstack.mlk](examples/orm_web_fullstack.mlk) |

---

### 0.4 Story, Purpose & Sponsors

**The Vision Behind Mulk:**  
The next era of critical engineering will be built by **humans and AI systems working side-by-side**—spanning autonomous robotics, edge AI silicon, and zero-trust cloud infrastructure. Today's toolchains fragment that work across fragile low-level C/C++, garbage-collected API layers, and bolt-on security checks.

**Mulk** was architected from first principles by **Tayyab Mughal** (**Computer & AI Systems Architect**, Pakistan) in collaboration with his AI engineering partner—created as a lasting gift for his son **Issa Mughal** and future generations of engineers building resilient, high-integrity technology that empowers humanity and intelligent machines alike.

**Founder & Dedication:**  
* **Founder & Chief Architect:** **Tayyab Mughal** — Computer & AI Systems Architect (Pakistan)  
* **Dedicated To:** **Issa Mughal** and the next decades of engineers building enduring systems for mankind and machines  

**Project Sponsors:**  
Supported by **[SadaSend](https://www.sadasend.com)** and **[DataDaur](https://www.datadaur.com)**.

---

## 1. Quick Start: How to Build, Run, and Test Mulk

### 1.1 Prerequisites

* **Rust toolchain** (`rustc` / `cargo`) to build `stage0/` (`mulk` CLI and `mulk-lsp`).
* **C23 compiler** (`clang` or `gcc`) on PATH for native host compilation of C23 output.
* **Optional tools:** `llc` (LLVM IR lowering), `docker` (Linux `PREEMPT_RT` + ROS 2 benchmark comparison), `probe-rs` / `openocd` (embedded JTAG/SWD), Linux `SocketCAN` kernel interface (macOS runs simulation mode).

### 1.2 Build the Toolchain & Run Full Verification

From the repository root:

```bash
# 1. Build the unified CLI (`mulk`) and language server (`mulk-lsp`)
cargo build --manifest-path stage0/Cargo.toml --workspace

# 2. Run workspace tests (unit tests, LSP, 48 dod_v01 end-to-end suites, and 53 architect probes)
cargo test --manifest-path stage0/Cargo.toml --lib
cargo test --manifest-path stage0/Cargo.toml -p mulk_lsp
cargo test --manifest-path stage0/Cargo.toml --test architect_probes -- --test-threads=1
cargo test --manifest-path stage0/Cargo.toml --test dod_v01 -- --test-threads=1

# 3. Check your host OS, compiler, accelerator, and robotics tooling
mulk --version   # mulk 0.1.0-alpha-4
./stage0/target/debug/mulk doctor

# 4. Audit zero-trust policy and cryptographic dependency lockfile
./stage0/target/debug/mulk approve --check
```

### 1.2b Install Globally (`~/.mulk`) & Clean Uninstall

```bash
# Install `mulk`, `mulk-lsp`, and `std/` sysroot into ~/.mulk and auto-configure shell PATH
./scripts/install.sh --from-source
source ~/.zshrc   # or restart your terminal

# Or build a distributable release tarball (.tar.gz + .sha256)
./scripts/build-release-archive.sh 0.1.0-alpha-4

# Uninstall cleanly (removes ~/.mulk, cache, binaries, and shell PATH lines)
mulk uninstall --dry-run
mulk uninstall
```

### 1.2c Docker & Ubuntu 24.04 Container Workflows ([docker/README.md](docker/README.md))

```bash
# Build Ubuntu 24.04 toolchain & non-root runtime images (x86_64 or arm64 Graviton/Cobalt)
docker build --target toolchain -t mulk-toolchain:latest .
docker build --target runtime   -t mulk-runtime:latest .

# Generate a production multi-stage Dockerfile, .dockerignore, and Compose stack for any service
mulk docker examples/orm_web_fullstack.mlk --port=8080 --compose -o /tmp/my_app_container

# Run your Ubuntu dev container with PostgreSQL + Redis
docker compose -f docker/compose.yml up -d postgres redis
docker compose -f docker/compose.yml run --rm dev mulk serve examples/05_domains/01_mulk_web_framework.mlk --host=0.0.0.0 --port=8080
```

### 1.2d Continuous integration: what runs on GitHub

GitHub Actions runs a different amount of work depending on what changed, so most pushes stay short.

| Change | Jobs | Typical runner time |
| :--- | :--- | :--- |
| Only `.md`, `docs/`, `book/` or `course/` files | `static-analysis` and a docs job: formatting, docstrings, snippets, links and the labs self-check | About 5 min |
| Code, in a pull request | Full `scripts/ci-deep.sh` on Linux x86_64, plus a quick suite on macOS | About 25 min |
| Merge to `master` | Nothing extra: the PR already tested the same code, provided the ruleset's "require branches to be up to date" is on. The nightly run catches anything that slips through. Merging or closing a PR cancels its unfinished run | 0 min |
| Nightly on `master` (skipped if `master` has not changed), or a manual run | Full `scripts/ci-deep.sh` on Linux x86_64, Linux arm64 and macOS, plus the Docker job | About 60–80 min |
| Release tag `v*` | Builds and packages only. It needs a green nightly or manual full run on the tagged commit first (Actions, Mulk Deep CI, Run workflow) | About 15 min |

* **Required to merge:** `static-analysis`, `verify (ubuntu-24.04)`, the PR title check and the branch-and-commit policy.
* **A newer push to the same pull request cancels the older run,** and so does merging or closing it. Every job has a time limit, so a hung test stops after 60 minutes at most.
* **When a test job fails,** its logs are attached to the run as `ci-logs-*` for 7 days.
* **Real-time jitter limits** (`pr75`) are strict (25 µs) on real machines. On shared CI runners, where the VM gives no timing guarantee, the test only catches a broken loop. Set `MULK_RT_STRICT=1` to keep the strict limit on a dedicated runner.
* **Benchmarks do not run on push.** Start them by hand (Actions, Cross-OS Benchmarks). Numbers from shared CI runners are for trends only; README numbers come from an idle machine.
* **Before pushing,** run `bash scripts/pre-push-check.sh` (the Git hook does this). Before a compiler or runtime PR, also run `bash scripts/ci-deep.sh --ci`.

### 1.3 Run and Test All Built-In Example Files, Multi-Module Demos, Guarantee Rover & Native Test Suites

See [examples/README.md](examples/README.md) for the complete categorized index, or run directly via installed `mulk` (after running `./scripts/install.sh --from-source` and sourcing `~/.mulk/env`) or `./stage0/target/release/mulk`.

```bash
# Run all 9 native Mulk unit suites (incl. crypto_sync_test.mlk, formats_test.mlk, ws_sse_test.mlk, nosql_vector_db_test.mlk)
mulk test tests
mulk test --diag=json tests

# Run all workspace example files & multi-module projects in one command (human or JSON summary)
mulk test examples
mulk ci --diag=json examples

# Run the Guarantee Rover: positive checks, negative proofs n01..n102, ASan/UBSan & LLVM diffs (must report 0 failed)
bash examples/guarantee_rover/verify.sh

# Run individual domain showcases
./stage0/target/debug/mulk run examples/hello.mlk                   # Minimal one-sight program
./stage0/target/debug/mulk run examples/first_loop.mlk              # 2 kHz quadruped + NPU + encrypted telemetry
./stage0/target/debug/mulk run examples/modern_systems_showcase.mlk # Record literals, impl, while/break/continue, polymorphic generics, pthread parallel/race & SPSC ring
./stage0/target/debug/mulk run examples/drone_flight_controller.mlk # 1 kHz UAV attitude + frames + enum match
./stage0/target/debug/mulk run examples/edge_npu_inference.mlk      # Tensor<[M,N], f16> matmul + StaticArena<512>
mulk run examples/zero_trust_vault.mlk        # Constant-time secret vault + SHA-256 + X25519 ECDH + RFC 8439 ChaCha20-Poly1305 AEAD
mulk run examples/aead_secret_gateway.mlk     # ChaCha20-Poly1305 Sealed<T> encrypt/decrypt + X25519 ECDH + audited declassify + typed sinks
mulk run examples/checked_arithmetic_safety.mlk # Narrow integers + wrappingAdd/saturatingAdd/checkedAdd + latest..or Optionals & Channels
mulk run examples/robotics_state_machine.mlk  # Unit/payload enums + block match arms + SI units across helpers & edit borrows
./stage0/target/debug/mulk run examples/industrial_plc_safety.mlk   # 500 us PLC watchdog + bounded loop + bounds check
./stage0/target/debug/mulk run examples/iot_mesh_gateway.mlk        # SPSC ring + shm_ring.h + quic_rt.h gateway
./stage0/target/debug/mulk run examples/robot_supervisor.mlk        # Shared-memory supervisor + C ABI interop
./stage0/target/debug/mulk run examples/telemetry_quic.mlk          # Constant-time AEAD + QUIC packet framing
./stage0/target/debug/mulk run examples/schema_api_gateway.mlk      # mulk.schema validation + toJsonSchema + [REDACTED]
./stage0/target/debug/mulk run examples/autonomous_braking_adas.mlk # 2 ms Automotive ADAS AEB + LidarFrame->BodyFrame
./stage0/target/debug/mulk run examples/medical_infusion_pump.mlk   # 1 ms Infusion pump controller + DosePrescription
./stage0/target/debug/mulk run examples/financial_fix_validator.mlk # HFT FIX order schema gate + constant-time audit
./stage0/target/debug/mulk run examples/smart_grid_inverter.mlk     # 500 us 3-phase smart-grid MPPT + breaker interlock
./stage0/target/debug/mulk run examples/satellite_obc_telemetry.mlk # 100 Hz CubeSat OBC beacon + T? + SPSC + radio
./stage0/target/debug/mulk run examples/alpha3_concurrency_traits.mlk # Generics, trait/impl, throws/or fail, if let, ?. & Channel/parallel/within
./stage0/target/debug/mulk run examples/alpha4_fieldbus_npu.mlk     # SocketCAN-FD + EtherCAT PDO fieldbus + on: npu0 + mulk quant target
./stage0/target/debug/mulk run examples/alpha5_cloud_data_pq.mlk    # io_uring HTTP/3, data drivers, PQ AEAD, ctSelect, OpenAPI 3.1 & @wire
./stage0/target/debug/mulk run examples/commerce_order_hub.mlk    # End-to-end app: .env -> HS256 JWT -> Redis/Valkey -> PG -> SQLite -> BullMQ -> PQ AEAD
mulk run examples/alpha6_stage2_ecosystem.mlk     # @abi(stable), Edition 2027, MulkDbg/sim/ota/otel & Stage-2 parity
./stage0/target/debug/mulk run examples/orm_web_fullstack.mlk         # mulk.db ORM + mulk.web 7-layer HTTP engine + kqueue/epoll reactor + POSIX supervisor + bf16/int8/int4
./stage0/target/debug/mulk run examples/orm_fullstack_app.mlk         # Full end-to-end mulk.db ORM: genuine libsqlite3 FK/CHECK/SAVEPOINT, fluent builder, sql(\()), PG Wire v3, Arrow & C11 pool
./stage0/target/debug/mulk run examples/edge_robot_sqlite_sync.mlk    # Physical AI robot telemetry persisted to SQLite + @outbox + SAVEPOINT + vector cosine similarity + Arrow batch
./stage0/target/debug/mulk run examples/multi_tenant_saas_ledger.mlk  # Zero-trust multi-tenant FinTech ledger + mulk.schema + composite @primaryKey + db.only(...) + @systemAdmin
./stage0/target/debug/mulk run examples/muid_pq_identity.mlk          # Post-quantum MUID-256 PQ + Muid<T> phantom safety + muidFrom SHA-256 + muidMask blinding + MUID-128s UUIDv7
./stage0/target/debug/mulk run examples/ws_sse_realtime_stream.mlk    # Native RFC 6455 WebSocket (SHA-1 accept, masked frames, Ping/Pong, Close) + SSE (text/event-stream, Last-Event-ID)

# Run multi-module real-world demo projects
./stage0/target/debug/mulk run examples/fintech_payment_clearing/main.mlk   # FinTech Clearing Hub (.env, JWT, Muid<T>, SQLite ACID, live HTTP/WS/SSE)
./stage0/target/debug/mulk run examples/autonomous_drone_fleet/main.mlk     # Autonomous Drone Fleet (2 kHz noHeap, SI units, CAN-FD/EtherCAT, SPSC, @outbox)
./stage0/target/debug/mulk run examples/ai_gateway_rag_service/main.mlk     # AI Vector RAG Gateway (cosine <=>, Arrow, MCP/A2A, SCITT, SSE tokens)
./stage0/target/debug/mulk run examples/nosql_vector_hybrid_app/main.mlk    # Hybrid NoSQL + VectorDB (MongoDB OP_MSG/BSON + DynamoDB PK/SK/SigV4 + VectorDB)
./stage0/target/debug/mulk run examples/web_search_fetch_engine/main.mlk    # Real Web Search & Fetch (HTTP/libcurl HTTPS, HTML parser, MongoDB, BM25 + VectorDB)

# Clean temporary cache and build directories when finished
./stage0/target/debug/mulk clean
```

### 1.4 Scaffold & Run Your Own Project

```bash
./stage0/target/debug/mulk init hello_bot
cd hello_bot
../stage0/target/debug/mulk check src/main.mlk
../stage0/target/debug/mulk fmt --check src/main.mlk
../stage0/target/debug/mulk run src/main.mlk
```

---

## 2. Part 0 — Human + AI Parallel Engineering Guide

Mulk is intentionally engineered so **humans audit faster** and **AI coding agents self-correct deterministically in a single loop** without ambient risk:

### 2.1 How Human Engineers Use Mulk (Zero Cognitive Overhead)
1. **Audit Any Function at One Sight:** Before reading body logic, the header explicitly declares real-time periodicity (`every: 500.us`), heap policy (`memory: noHeap`), OS/hardware authority (`allow: [canBus, npu0]`), and contracts (`requires:` / `ensures:`).
2. **One Universal Style:** Run `mulk fmt` — zero Bikeshedding, tabs/spaces debates, or macro surprises.
3. **IDE Integration (`editors/`):** Install `editors/vscode-mulk` + `editors/tree-sitter-mulk` and run `mulk-lsp` for live in-editor spans and diagnostics.

### 2.2 How AI Coding Agents Use Mulk (Self-Correction & Tool Protocol)

> **Agents: start with [SKILLS.md](SKILLS.md).** It is the verified operating manual (agent loop, hard rules, reference program, diagnostic → fix playbook). The structured curriculum for humans and agents (Associate → Enterprise Architect) is in [course/README.md](course/README.md).

1. **Structured Machine-Readable Diagnostics (`--diag=json`):**
   Every compiler pass (`check`, `lint`, `test`, `ci`, `audit`, `quant`, `flash`, `monitor`, `play`) outputs compact JSON with exact error codes (`E03xx`/`E04xx`/`E05xx`/`L01xx`), source spans, and remediation hints.
2. **Automated AI Gate Workflow:**
   ```bash
   # Single-pass AI agent verification loop:
   mulk fmt <file.mlk>
   mulk lint --diag=json <file.mlk>
   mulk check --diag=json --target=aarch64-linux <file.mlk>
   mulk ci --diag=json examples
   ```
3. **Native Model Context Protocol (`mulk mcp`):**
   Attach your AI assistant (Claude Code, Cursor, Antigravity, Codex) over stdio JSON-RPC 2.0 (`mulk mcp`) exposing four structured tools:
   * `check_file`: Returns JSON lexer/parser/ownership/capability/secret/WCET diagnostics for a `.mlk` file.
   * `inspect_ast`: Returns the full parsed AST structure without scraping prose.
   * `query_wcet_budget`: Computes static `every:` deadline vs. estimated nanoseconds for real-time tasks.
   * `list_approved_packages`: Reads `Mulk.toml` / `Mulk.lock` zero-trust policy & capability surface.
4. **Runtime Boundary Agent Self-Correction (`schemaAgentHint()`):**
   When an AI agent generates invalid JSON payloads for `mulk.schema`, calling `schemaAgentHint()` yields a deterministic repair envelope:
   ```json
   {"tool":"mulk.schema","ok":false,"field":"port","reason":"port must be between 1 and 65535","action":"fix_field_and_retry"}
   ```

---

## 3. Part I — Basics: Constitutional Laws, Syntax & First Programs

### 3.1 The Six Constitutional Design Laws

Mulk rejects syntax bloat so both humans and AI tools can verify behavior at a glance (`spec/00-constitutional-laws.md`):

1. **One-Sight Legibility:** Every block shows what it does, what hardware/network capabilities it can touch (`allow`), and its timing/memory guarantees (`every`, `memory`).
2. **Under 30 Core Keywords:** Plain English (`read`, `edit`, `take`, `task`, `record`, `every`, `allow`, `secret`, `limit`) inside `{ }` blocks with dot-paths (`.`).
3. **Zero Macros & Zero Hidden Control Flow:** No token macros, no hidden operator overloading, no implicit coercions, no deep OOP inheritance.
4. **Zero Ambient Authority (Pure by Default):** Code cannot touch disk, network, environment, clock, or hardware without an explicit `allow` list.
5. **Zero Garbage Collection & Zero Hidden Heap:** Compile-time `read`/`edit`/`take` ownership + stack/arena memory eliminate GC pauses.
6. **Compiler Carries the Complexity:** Surface syntax stays small while `mulkc` handles borrow checking, SI units, Tensor shapes, constant-time checks, and WCET cycle bounds.

### 3.2 Frozen 29-Keyword Vocabulary

| Category | Keywords |
| :--- | :--- |
| **Modules & Declarations** | `module`, `import`, `task`, `func`, `record`, `enum` |
| **Bindings & Ownership** | `let`, `var`, `read`, `edit`, `take` |
| **Contracts & Zero-Trust** | `every`, `memory`, `allow`, `secret`, `requires`, `ensures` |
| **Dataflow & Control** | `latest`, `or`, `send`, `to`, `if`, `else`, `match`, `for`, `in`, `return` |
| **Literals** | `true`, `false` |

### 3.3 Anatomy of a `.mlk` File (`examples/hello.mlk`)

```mlk
// examples/hello.mlk
module examples.hello

import hal.console

task main
    memory: noHeap
    allow: [console]
{
    let message = "Hello World from Mulk v0.1"
    send message to console
}
```

Key elements:
* `module examples.hello`: Dot-path module namespace.
* `import hal.console` or grouped `import hal.{canBus, console}`: Explicit hardware/std imports.
* `task main`: Entry or periodic task with contract headers (`memory: noHeap`, `allow: [console]`).
* `let` vs `var`: `let` is immutable; `var` allows mutation or exclusive `edit` borrows.
* `send <expr> to <target>`: Explicit side-effect channel output (`console`, `canBus`, `radio`, `net`).

### 3.4 Functions, Records, Enums, Loops & Comments

From `std/robot/supervisor.mlk`:

```mlk
// Excerpt from the toolchain std. `std.*`/`mulk.*` module names are reserved for `std/`;
// use your own namespace (e.g. `module app.robot.supervisor`) in user code, or you get [E0510].
module std.robot.supervisor

enum RestartPolicy {
    HoldSafePose,
    RestartChild,
    EscalateFault
}

record ChildHealth {
    missedDeadlines: u32,
    maxMissed: u32,
    lastHeartbeatUs: u64
}

func decideSupervisorAction(missed: u32, maxAllowed: u32) -> u8
    memory: noHeap
    allow: []
{
    if missed == 0 {
        return 0
    }
    if missed <= maxAllowed {
        return 1
    }
    return 2
}
```

* **Explicit Bit-Width Primitives, Literal Range Checks & Overflow Traps (Why No `long`, Unsized `float`, or `num`):**
  * **Signed integers:** `i8`, `i16`, `i32`, `i64` (`Int` alias in `mulk.schema` records)
  * **Unsigned integers:** `u8`, `u16`, `u32`, `u64`
  * **IEEE-754 floats:** `f16` (Edge AI tensors), `f32`, `f64`
  * **Logic & Strings:** `bool`, `str` (`Text` alias in `mulk.schema` records); `if` and `while` conditions strictly require `bool` (`[E0308]`, no C-style implicit truthiness for integers/strings).
  * **Static Literal Bounds (`[E0308]`) & Runtime Checked Arithmetic (`spec/05-arithmetic-and-overflow.md`):** Out-of-range integer literals for `i8`/`i16`/`i32`/`u8`/`u16`/`u32`/`Port` fail at compile time. Signed `i64` `+`/`-`/`*` and narrowing arithmetic trap cleanly at runtime on overflow instead of invoking C signed-overflow UB; opt explicitly into `wrappingAdd`/`wrappingSub`/`wrappingMul`, `saturatingAdd`/`saturatingSub`/`saturatingMul`, or `checkedAdd`/`checkedSub`/`checkedMul` (`-> i64?`) when wrapping/clamping is intended (`examples/checked_arithmetic_safety.mlk`).
  * *Why no `long`, `float`, or `num`?* Bare-metal cross-compilation (`x86_64`, `aarch64`, `thumbv8m`, `riscv32`) forbids platform-ambiguous `long` (32-bit vs. 64-bit) or unsized `float`, and deterministic `noHeap` / SI-unit algebra forbids dynamically boxed `num` types. Every numeric type has an exact compile-time bit width.
* **Exhaustive Unit & Payload `enum` `match` (`[E0314]`):** Both unit variants passed as values (`ActuatorMode.Idle`, `.Coast`) and payload variants (`ActuatorMode.Track(1.0)`) are first-class values (`spec/rfcs/0001-match-and-enum-syntax.md`). Every `match` over an `enum` must handle all declared variants (or include a `_ => ...` wildcard arm), supporting both inline expression arms (`=> expr`) and multi-statement block arms (`=> { ... }`) (`examples/robotics_state_machine.mlk`):
  ```mlk
  enum FlightMode { Hover, Cruise, FailsafeLand }

  func gainForMode(m: FlightMode) -> f64
      memory: noHeap
      allow: []
  {
      return match m {
          FlightMode.Hover => 1.0,
          FlightMode.Cruise => 1.35,
          FlightMode.FailsafeLand => 0.65
      }
  }
  ```
* **Native Optionals (`T?`, `some`, `none`, `??`):** Zero-overhead optional structs unwrap deterministically with `??` (nil-coalesce) without exceptions or null pointer crashes:
  ```mlk
  let primarySlot: i64? = none()
  let backupSlot: i64? = some(7)
  let activeSlot = primarySlot ?? (backupSlot ?? 0) // resolves to 7
  ```
* **Optional Binding (`if let`) & Optional Chaining (`?.`):** Cleanly unwrap optionals or traverse optional records without sentinel checks:
  ```mlk
  record NodeConfig { nodeId: i64, port: i64 }

  let maybeCfg: NodeConfig? = some(NodeConfig(1, 777))
  let optPort = maybeCfg?.port ?? 0 // 777
  if let port = maybeCfg?.port {
      send port to console
  }
  ```
* **Generics (`<T>`) & Traits (`trait` / `impl`):** Parametric zero-GC functions/records (`<T>`) and compile-time checked `trait` conformance (`[E0318]` rejects missing methods or arity mismatches) compile to direct static C23 calls (`ImuNode_calibrationBias()`):
  ```mlk
  trait SensorReader {
      func calibrationBias() -> i64
  }
  record ImuNode { gain: i64 }
  impl SensorReader for ImuNode {
      func calibrationBias() -> i64
          memory: noHeap
          allow: []
      {
          return 7
      }
  }
  func clampGeneric<T>(x: T, lo: T, hi: T) -> T
      memory: noHeap
      allow: []
  {
      if x < lo { return lo }
      if x > hi { return hi }
      return x
  }
  ```
* **Scoped Typed Errors (`throws(E)` / `or fail`):** Zero-exception error propagation (`MulkRes_<fn>` in C23) with compile-time `[E0319]` if `or fail` is used outside a `throws(...)` function:
  ```mlk
  func validatePort(p: i64) -> i64 throws(Text)
      memory: noHeap
      allow: []
      requires: p > 0
      ensures: result >= 1
  {
      if p > 65535 { return 8080 }
      return p
  }
  func relayPort(p: i64) -> i64 throws(Text)
      memory: noHeap
      allow: []
      requires: p > 0
  {
      let checked = validatePort(p) or fail "invalid_port"
      return checked
  }
  // Callers can propagate via `or fail` or recover cleanly with `??`:
  let safePort = relayPort(8443) ?? 8080
  ```
* **Bounded Loops & General `while` Loops:** `for i in 0..<10 { ... }` (exclusive) or `for i in 1..=10 { ... }` (inclusive) are verified statically bounded inside `memory: noHeap` / `every:` real-time tasks. General `while cond { ... }` with `break` and `continue` (`[E0320]` if outside a loop) is available in standard functions/tasks (`[E0402]` rejects unbounded `while` inside hard real-time tasks).
* **Record Literals & `impl` Methods:** Construct records positionally or with named record literals (`TelemetrySample { seq: 1, value: 42 }`, validated via `[E0309]`) and invoke instance or static methods via `impl Type { func scaled(read self: Type, factor: i64) -> i64 ... }` (`[E0306]`/`[E0307]`).
* **Polymorphic Generics (`<T>`):** Generic functions (`clampGeneric<T>`) are automatically monomorphized (`clampGeneric__mono_<type>`) for every concrete call type (`i64`, `f64`, etc.) inside C23 codegen (`examples/modern_systems_showcase.mlk`).
* **Phase F1 Core Memory, Cleanup, Generic Enums & Callbacks:**
  * **Header Memory Policy (`memory: noHeap | arena | heap`):** `noHeap` keeps hard real-time strict zero-heap proofs (`[E0401]`); `memory: arena` and `memory: heap` unlock recursive owned records (`Own<T>`) and capturing closures (`[E0408]` rejects invalid policy names).
  * **Recursive Owned Handles (`Own<T>` / `Own<T>?`):** `Own.new(val)`, `Own.free(ptr)`, `.get()`, and automatic `ptr.field` dereferencing allow recursive linked structures and trees cleanly.
  * **Plain-English Scope Cleanup (`always { ... }` & `onFail { ... }`):** `always` blocks execute in LIFO order on every block exit (`return`, `break`, `continue`, normal fallthrough); `onFail` blocks execute in LIFO order on `or fail` exits inside `throws(...)` functions.
  * **Generic Enums & Built-in `Option<T>` / `Result<T, E>`:** Any `enum Name<T, ...>` specializes per concrete type argument, alongside built-in generic `Option<T>` and `Result<T, E>`.
  * **Capturing Callbacks (`fn(A) -> B`):** Closure types `fn(i64) -> i64` and capturing literals `fn(x: i64) => x + base` (captured **by value** at creation) compile to C23 and LLVM IR across `let`, `return`, expression, and `record` field positions (`[E0501]` effect-row checked, `P0-26`/`P1-27`):
  ```mlk
  module docs.f1_foundation
  import hal.{console}

  record Node { val: i64, next: Own<Node>? }
  enum Page<T> { Ready(T), Empty }

  func runStep(f: fn(i64) -> i64, x: i64) -> i64 throws(str)
      memory: heap
      allow: [console]
  {
      let n = Own.new(Node { val: x, next: none() })
      always { Own.free(n) }
      onFail { send "failed" to console }
      let p: Page<i64> = Page.Ready(f(n.val))
      match p {
          Page.Ready(v) => { return v }
          Page.Empty => { return 0 }
      }
      return 0
  }

  task main memory: heap allow: [console] {
      let base = 5
      let res = runStep(fn(k: i64) => k + base, 10) ?? -1
      send res to console
  }
  ```
* **Phase F2 Everyday Containers, Sync Primitives & `where` Trait Bounds:**
  * **Containers (`memory: heap | arena`):** `List<T>` (`add`, `pop`, `get`, `set`, `xs[i]`, `has`, `len`, `clear`, `free`), `Map<K, V>` (`set`, `get` returning `V?`, `getOr`, `has`, `remove`, `len`, `free`), `Set<T>` (`add`, `has`, `remove`, `len`, `free`), growable `Text.new()` / `TextBuf` (`add`, `addLine`, `addInt`, `asStr`, `len`, `free`), `Bytes` (`addByte`, `addStr`, `get`, `b[i]`, `slice`, `len`, `free`), and `for item in collection` iteration (rejected inside `memory: noHeap` via `[E0401]` / `[E0402]`).
  * **Plain-English Trait Bounds (`where T: Trait`):** Constrain generic functions with readable clauses like `func minOf<T>(a: T, b: T) -> T where T: Order` or custom traits (`where T: Show`), checked statically at every call site (`[E0318]`).
  * **Safe Shared State:** `Lock<T>` (`update`, `withLock`, `get`, `set`) and `ReadWrite<T>` (`withRead`, `withWrite`, `get`, `set`) for heap/concurrent tasks (blocked inside `noHeap` with `[E0404]`), alongside lock-free `Atomic<T>` (`add`, `wrappingAdd`, `swap`, `compareExchange`, `get`/`load`, `set`/`store`), which is allowed inside `memory: noHeap` real-time code (`Atomic.add` traps on overflow; use `wrappingAdd` when wrapping is explicit).

```mlk
module docs.f2_containers_sync
import hal.{console}

func pickSmaller<T>(a: T, b: T) -> T where T: Order allow: [] {
    if a < b {
        return a
    }
    return b
}

task main
    memory: heap
    allow: [console]
{
    let items: List<i64> = List.new()
    items.add(pickSmaller(12, 5))
    items.add(20)
    var sum: i64 = 0
    for x in items {
        sum = sum + x
    }
    items.free()

    let hits: Atomic<i64> = Atomic.new(0)
    let _prev = hits.add(sum)
    send hits.get() to console
}
```
* **Phase F3 Fast Builds, Real `.mlk` Debugging & LLVM Parity:**
  * **Cached Module Builds (`.mulk-cache/objects/` & `.mulk-cache/mods/`):** `mulk build` and `mulk run` cache content-hashed `.o` objects and per-module `.meta.json` build metadata, skipping C recompilation on unchanged builds (`--no-cache` bypasses the cache when needed).
  * **Real `.mlk` Line Numbers (`#line` / DWARF) & Crash Backtraces:** Generated C23 emits `#line <N> "<file.mlk>"` directives mapping DWARF debug info directly to `.mlk` lines; `--debug` / `-g` (used automatically by `mulk-dap`) compiles with `-g -DMULK_DEBUG=1` for `.mlk` source-line assertion messages and native signal backtraces.
  * **LLVM IR backend (`--emit-ir` / `--emit-llvm`):** `MulkIR` and [llvm.rs](stage0/codegen/src/llvm.rs) lower records, `edit` parameters, enums, `Own<T>`, `always` deferred cleanups, boxed generic enum payloads (`Page<T>`, `Result<T, E>`), closures, `List<T>`, `Map<K, V>`, `Set<T>`, `Atomic<T>`, `Lock<T>`, `parallel`, checked signed overflow/division traps, and `[console]` sinks. Guarantee Rover differentials (`differential/llvm_core.mlk`, `llvm_phase_f.mlk`, `llvm_traps.mlk`) match C backend output (`verify.sh` 114/114). **Coverage is partial:** constructs outside that set can silently become `0` or be dropped. See [Backend support](#52a-backend-support-read-before-shipping-a-non-c-build).
  * **Round 5/6 Soundness Closures (`0.1.0-alpha-4`, `pr56`):**
    * `P0-24` / `P0-25`: Heap lifetimes (`Own.free` UAF/double-free/loop-free `E0301`, dangling `Text.asStr()` `E0302`, parallel `List`/`Own.free` data races `E0303`).
    * `P0-20` / `P1-27`: Polymorphic callee taint, container/closure/trait `self` secret propagation (`E0510`), and pure-by-default closure capability checks (`E0501`).
    * `P0-21` / `P0-22` / `P0-23` / `P0-26`: Call-site `[T; N]` array length checks (`E0316`), SPSC single-producer checks (`E0303`), labelled argument validation/reordering (`E0318`), closure/generic diagnostics (`E0308`/`E0318`), C-keyword mangling, runtime `limit`/`Bytes.addByte`/`Atomic.add` traps (`P1-22`, `P1-26`), local `Channel` return checks (`P1-23`), enum field-name formatting (`P1-25`), and RFCs [0004](spec/rfcs/0004-heap-memory-and-own.md)–[0006](spec/rfcs/0006-containers-and-sync.md) (`P1-28`).
    * `P2-7`: Affine temperature types (`TempC`, `TempF`, `DeltaC`, `Kelvin`) display formatted units (`°C`, `°F`, `Δ°C`, `K`) on `console`.
* **Native Unit Tests (`test "..."`):** Embed verified test blocks alongside code using `assert(cond)` and `assertEq(a, b)` and run them via `mulk test`.
* **Nested comments:** `/* outer /* inner */ outer */` nest arbitrarily cleanly (unterminated comments trigger `[E0101]`).
* **UTF-8 identifiers:** Non-ASCII letters are valid in identifiers.

### 3.5 Basic Practice Labs

1. **Inspect Lexer & Parser Output:**
   ```bash
   ./stage0/target/debug/mulk check examples/hello.mlk --dump-tokens
   ./stage0/target/debug/mulk check examples/hello.mlk --dump-ast
   ```
2. **Format Canonically:**
   ```bash
   ./stage0/target/debug/mulk fmt --stdout examples/hello.mlk
   ./stage0/target/debug/mulk fmt --check examples/first_loop.mlk
   ```
3. **Exercise:** Write a pure function `clampStep(val: f64, lo: f64, hi: f64) -> f64` with `memory: noHeap` and `allow: []`, loop `for i in 0..<5`, and send the result `to console` from `task main allow: [console]`.

---

## 4. Part II — Intermediate: Ownership, Physical Units, Spatial Frames & Zero-Trust

### 4.1 Deterministic Ownership (`read`, `edit`, `take`)

Instead of a runtime GC or Rust's lifetime sigils (`'a`, `&mut`), Mulk uses three plain-English ownership modes (`spec/02-ownership-and-mem.md`):

| Mode | Meaning | Aliasing Rule | Error Code |
| :--- | :--- | :--- | :--- |
| `read` | Immutable shared borrow | Multiple concurrent `read` borrows allowed; blocks `edit`/`take` | `[E0302]` |
| `edit` | Exclusive mutable borrow | Exactly one active `edit` on a `var` binding; no coexisting `read` | `[E0303]`, `[E0304]` |
| `take` | Linear ownership transfer | Moves non-copy value; subsequent use rejected | `[E0301]` |

```mlk
func updatePose(edit pose: Pose, read sensor: LidarScan)
    memory: noHeap
    allow: []
{
    // `pose` is exclusively mutable; `sensor` is read-only
}
```

* Using a moved variable after `take x` -> **`[E0301]`** (use-after-take).
* Calling `edit` on an immutable `let` binding or reassigning `let` -> **`[E0304]`**.
* Passing overlapping `edit` aliases in a call -> **`[E0303]`**.

### 4.2 Physical SI Units & Spatial Coordinate Frames

Every unit-suffixed literal encodes a compile-time 6-element dimensional vector `[L, M, T, I, Θ, A]` (`Length, Mass, Time, Current, Temperature, Angle`) verified with **zero runtime cost** (`spec/04-robotics-and-ai.md`):

| Suffix / Type | Meaning | `[L, M, T, I, Θ, A]` |
| :--- | :--- | :--- |
| `m` / `Meters` | Length | `[1, 0, 0, 0, 0, 0]` |
| `kg` | Mass | `[0, 1, 0, 0, 0, 0]` |
| `s`, `ms`, `us`, `ns` | Time | `[0, 0, 1, 0, 0, 0]` |
| `Hz` | Frequency | `[0, 0, -1, 0, 0, 0]` |
| `rad` / `Radians` | Angle | `[0, 0, 0, 0, 0, 1]` |
| `Nm` / `NewtonMeters` | Torque (`kg·m²/s²`) | `[2, 1, -2, 0, 0, 0]` |
| `NmPerRad` | Stiffness | `[2, 1, -2, 0, 0, -1]` |
| `mPerS`, `radPerS` | Velocities | `[1, 0, -1, 0, 0, 0]`, `[0, 0, -1, 0, 0, 1]` |

Dimensional algebra is checked statically:
* `(target - measured) * 42.0.NmPerRad`: if `target` and `measured` are `Radians`, difference is `Radians` (`[0,0,0,0,0,1]`), multiplied by `NmPerRad` (`[2,1,-2,0,0,-1]`) = `NewtonMeters` (`[2,1,-2,0,0,0]`)!
* Adding `Meters + Radians` fails at compile time with **`[E0310]`**.
* **Spatial Coordinate Frames & `transform`:** Frame-tagged values (`BodyFrame`, `LidarFrame`, `WorldFrame`, `JointSpace`) prevent untransformed frame mixing across sensors and actuators (`[E0313]`):
  ```mlk
  func alignSensors(read lidarBias: LidarFrame, read bodyImu: BodyFrame) -> BodyFrame
      memory: noHeap
      allow: []
  {
      let aligned = transform(lidarBias, from: LidarFrame, to: BodyFrame)
      return aligned + bodyImu
  }
  ```

### 4.3 `StaticArena<N>`, Bounds Checking (`[E0316]`) & Deductive Contracts (`[E0315]`)

* **`StaticArena<N>`:** Deterministic zero-`malloc` bump allocator allowed inside `memory: noHeap` and `every:` hard real-time tasks:
  ```mlk
  let arena: StaticArena<512> = staticArena(512)
  let slotOffset = arena.alloc(128)
  let bytesFree = arena.remaining() // 384
  arena.reset()
  ```
* **Static Fixed-Array Bounds (`[E0316]`):** Indexing fixed local arrays or arenas with out-of-bounds integer constants (e.g., `arr[5]` on a 3-element array, or negative indices) fails at compile time.
* **Deductive Formal Contracts (`requires` / `ensures`, `[E0315]`):** Function and task contracts verify static invariants (`requires: 5 < 2` -> `[E0315]`), call-site argument preconditions against known values (`validatePort(-5)` when `requires: p > 0` -> `[E0315]`), and `return` postconditions (`return -1` when `ensures: result >= 0` -> `[E0315]`).

### 4.4 Zero Ambient Authority (`allow`) & Capability Attenuation

Every `task` and `func` has **zero ambient capabilities (`allow: []`)** by default (`spec/03-zero-trust-security.md`):
* Touching `canBus`, `npu0`, `radio`, `net`, `fs`, or `console` without listing it in `allow: [...]` triggers **`[E0501]`**.
* **Attenuation Rule:** If `caller` calls `callee` requiring `allow: [net]`, `caller` must already possess `net`. Permissions can only shrink down the call stack, never expand.
* Narrowed policies like `allow = []` in `Mulk.toml` ensure third-party dependencies cannot silently open sockets or read `~/.ssh`.

### 4.5 Secret Information-Flow, Canonical `std/` Trust & Side-Channel Prevention (`secret`)

Marking sensitive values `secret` activates compile-time taint tracking (`[E0510]`):
1. **Taint Propagation:** Any value derived from a `secret` (including `x25519SharedHex` outputs and `decrypt(...)` results from `secret`-keyed ciphers) stays `secret`.
2. **Output Sink Blocking & Provenance Labels:** Sending, logging, or printing an unsealed `secret` (`send secretKey to console`) fails with **`[E0510]`**. Sinks format typed payloads cleanly (`Str`, `Bool`, `Sealed<T>` hex, numbers) with provenance annotations (`[radio] tx sealed=...`, `declassified(...)`, or `public`).
3. **Genuine ChaCha20-Poly1305 `Sealed<T>` (`encrypt` / `decrypt`):** `encrypt(val, using: secretKey)` emits `MulkSealed` (`Sealed<T>`) protected by RFC 8439 ChaCha20-Poly1305 with SHA-256 key derivation and monotonic nonces; `decrypt(sealed, using: key)` verifies the Poly1305 tag before returning the typed plaintext. `mulk check` also lists all trusted `@declassifies` origins (`examples/aead_secret_gateway.mlk`).
4. **Canonical Toolchain `std/` & `mulk.*` Resolution:** Imports beginning with `std.*` or `mulk.*` resolve **only** to the verified toolchain `std/` root (`$MULK_HOME/share/mulk/std` or compiler sysroot). Local `std/` directories cannot shadow `std.*`, and declaring `module std.*` / `module mulk.*` in user files is rejected (`[E0510]`).
5. **Side-Channel Elimination & Zeroization:** Branching (`if secretFlag { ... }`), dynamic loop bounds, or table indexing (`sbox[secretByte]`) on `secret` data fails with **`[E0510]`**, and generated C zeroes secret stack buffers when leaving scope.

> **Verified (`P0-19` / `P0-20`, closed in `0.1.0-alpha-4`):** `secret` taint is tracked through record fields (direct, nested, via copy, whole-record, return, and branch paths), polymorphic callees (`E0510`), containers (`List`/`Map`/`Set`/`Text`/`Atomic`/`Lock`), closure captures, and trait `self` receivers (verified in Guarantee Rover `n52`, `n53`, `n72`–`n75`).

### 4.6 Intermediate Practice Labs & Guarantee Rover Proofs

You can run the permanent positive, negative, and differential proof harness directly:
```bash
bash examples/guarantee_rover/verify.sh   # Verifies positive rover, n01..n102 refusal/trap proofs, and LLVM differentials (must report 0 failed)
```

Test the compiler's compile-time proofs intentionally inside `/tmp` and inspect `--diag=json`:

```bash
# Lab A: Trigger [E0501] undeclared capability
cat << 'EOF' > /tmp/lab_cap.mlk
task main
    memory: noHeap
    allow: [console]
{
    let x = net
    send x to console
}
EOF
./stage0/target/debug/mulk check --diag=json /tmp/lab_cap.mlk

# Lab B: Trigger [E0510] raw secret leak
cat << 'EOF' > /tmp/lab_sec.mlk
task main
    memory: noHeap
    allow: [console]
{
    let secret apiKey = "sk_live_demo"
    send apiKey to console
}
EOF
./stage0/target/debug/mulk check --diag=json /tmp/lab_sec.mlk

# Lab C: Trigger [E0310] unit mismatch
cat << 'EOF' > /tmp/lab_units.mlk
task main
    memory: noHeap
    allow: [console]
{
    let bad = 1.0.Meters + 2.0.Radians
    send bad to console
}
EOF
./stage0/target/debug/mulk check /tmp/lab_units.mlk

# Lab D: Trigger [E0314] non-exhaustive match, [E0315] contract failure, and [E0316] OOB index
cat << 'EOF' > /tmp/lab_checks.mlk
enum Mode { Idle, Active }
func badChecks(m: Mode) -> i64
    requires: 5 < 2
    memory: noHeap
    allow: []
{
    let arr = [10, 20]
    let oob = arr[4]
    return match m { Mode.Idle => oob }
}
EOF
./stage0/target/debug/mulk check /tmp/lab_checks.mlk
rm -f /tmp/lab_cap.mlk /tmp/lab_sec.mlk /tmp/lab_units.mlk /tmp/lab_checks.mlk
```

### 4.7 `mulk.schema`: Zero-GC Boundary Validation, Extended Formats & Agent Hints

"Parse, don't validate" directly on Mulk `record` definitions (`examples/schema_api_gateway.mlk`, `std/schema/schema_rt.h`):

```mlk
import mulk.schema.{
    Email, Uuid, Url, Hostname, Slug, MacAddress, IsoDate, SemVer, Port,
    parse, check, toJsonSchema, schemaLastError, schemaAgentHint
}
import std.units.{NewtonMeters}

record CreateAgentRequest {
    id:        Uuid
    email:     Email
    webhook:   Url?
    host:      Hostname
    slug:      Slug
    mac:       MacAddress
    updated:   IsoDate
    version:   SemVer
    port:      Port
    maxRate:   Int          limit 1..1000
    torqueCap: NewtonMeters limit 0.0.Nm..40.0.Nm
    apiKey:    secret Text  limit 16..128

    ensure webhook != nil or maxRate <= 100
        error: "High-rate agents require a webhook URL"
}

record ExtensibleTelemetry {
    allowUnknownFields
    slug: Slug
    port: Port
}
```

* **`toJsonSchema(CreateAgentRequest)`:** Compiles to a zero-runtime-cost static JSON Schema Draft 2020-12 string literal with `"additionalProperties": false` (or `true` when `allowUnknownFields` is declared), `"format"`, `"minimum"`/`"maximum"`/`"minLength"`/`"maxLength"`, and `"writeOnly": true` for `secret` fields.
* **`check(...)` / `parse(...)` / `tryParse(...)`:** `check` returns `bool`, `parse` returns `Record` (trapping if validation fails), and `tryParse` returns `Record?` for `if let` fallback handling. Enforces DoS `maxBytes`/`maxDepth` caps, zero-ReDoS linear-time `Email`/`Uuid`/`Url`/`Ipv4`/`Hostname`/`Slug`/`MacAddress`/`IsoDate`/`SemVer` validation + `Port` (`1..=65535`), range checks (`[E0317]` if `min > max`), cross-field `ensure` invariants, automatic **`[REDACTED]`** secret masking in `schemaLastError()`, and machine-readable LLM/MCP hints via **`schemaAgentHint()`** (and `secret` record fields like `r.apiToken` remain taint-tracked with `[E0510]`).
* Run it live: `./stage0/target/debug/mulk run examples/schema_api_gateway.mlk`.

---

## 5. Part III — Advanced: Hard Real-Time, Structured Concurrency, Fieldbus, NPU, WASM & Stage-1

### 5.1 The 7-Rule Hard Real-Time Verifier (`every:` & `memory: noHeap`)

Adding `every: 500.us` or `memory: noHeap` enables strict static real-time enforcement (`spec/04-robotics-and-ai.md`):

| Rule | Guarantee | Diagnostic |
| :--- | :--- | :--- |
| 1. No Heap | Rejects `alloc`, `Box`, `Vec`, dynamic heap primitives | `[E0401]` |
| 2. Bounded Loops | All `for` loops require static `..<` or `..=` bounds | `[E0402]` |
| 3. No Recursion | Call graph must be strictly acyclic | `[E0403]` |
| 4. No Blocking Locks | Rejects `lock`, `mutex`, `sleep`, `wait` (use `latest ... or ...` / SPSC rings) | `[E0404]` |
| 5. No Unbounded Syscalls | Blocks unbounded disk/socket/DNS syscalls inside RT loops | `[E0405]` |
| 6. No Implicit Aborts | Rejects statically detectable unchecked trap/abort paths | `[E0406]` |
| 7. Static WCET Budget | Estimated cycle/us cost must satisfy `WCET_est <= every:` deadline | `[E0407]` |

All 7 RT rules transitively inspect calls into **imported modules** (`func` / `mod.func`), rejecting imported heap allocations (`[E0401]`), blocking locks (`[E0404]`), and blocking file/network I/O (`[E0405]`) inside `every:` / `noHeap` tasks.

Wait-free dataflow works uniformly across NPU inference, `T?` optionals, and bounded `Channel` receivers (`examples/first_loop.mlk`, `examples/checked_arithmetic_safety.mlk`):
```mlk
// fragment: statements inside a task body (not a complete program)
let target  = latest aiPolicy.predict(on: npu0) or defaultPose
let packet  = latest ch.tryRecv() or -1
let fallback = latest maybeVal or 0
```
If the NPU hasn't finished its latest inference frame in time for the 500 us deadline—or `ch.tryRecv()` / `maybeVal` has no value—`latest ... or` safely takes the fallback in O(1) without blocking or double-popping.

### 5.2 Fixed-Shape Tensors & Multi-Backend Accelerator Lowering

From `std/tensor/tensor.mlk`:

```mlk
func mlpForward(
    read weights: Tensor<[4, 16], f16>,
    read input: Tensor<[16, 1], f16>,
    read bias: Tensor<[4, 1], f16>
) -> Tensor<[4, 1], f16>
    memory: noHeap
    allow: []
{
    let proj = matmul(weights, input)
    return proj + bias
}
```

Shape mismatches in `matmul` or elementwise `+` fail at compile time with **`[E0312]`**.  
Emit compiler IR and GPU shaders directly from `mulk build`:

```bash
mkdir -p /tmp/mulk_ir
# LLVM IR (.ll), MLIR linalg/tensor (.mlir), NVIDIA PTX (.ptx), SPIR-V compute (.spvasm)
# LLVM IR is checked against the C backend only for the guarantee_rover differentials; see "Backend support" below.
./stage0/target/debug/mulk build std/tensor/tensor.mlk \
  --emit-llvm --emit-mlir --emit-ptx --emit-spirv \
  -o /tmp/mulk_ir/tensor_demo
ls -la /tmp/mulk_ir/
rm -rf /tmp/mulk_ir
```

The SPIR-V output is a SPIR-V 1.5 compute module for **Vulkan 1.2 or newer** (Vulkan 1.0/1.1 only load SPIR-V ≤ 1.3). Check it with `spirv-as --target-env vulkan1.2 k.spvasm -o k.spv && spirv-val --target-env vulkan1.2 k.spv`. Each kernel binds set 0: `0` = A, `1` = B, `2` = output, `3` = bias (fused `matmul + bias` only), all row-major `f32`. Dispatch GEMM kernels as `ceil(N/16) × ceil(M/16) × 1` workgroups (x = column, y = row) and elementwise kernels as `ceil(M·N/64) × 1 × 1`; invocations outside the tensor write nothing.

### 5.2a Backend support: read before shipping a non-C build

The **C backend** (`mulk build`, `mulk run`, `--release`) covers the full language. LLVM, WebAssembly and standalone ELF cover a subset. Built normally, they refuse anything else with `error[E0801]`, naming the construct and line. Most programs in `examples/` are still refused.

| Construct | C | `--emit-llvm` | `wasm32-wasip3` |
| :--- | :---: | :---: | :---: |
| `i64` arithmetic, loops, `if`, unit enums with `match` | ✅ | ✅ | ✅ |
| Trap on `i64` overflow and division by zero | ✅ | ✅ | ✅ (`unreachable`) |
| `f64` arithmetic | ✅ | ✅ | ✅ |
| `[T; N]` indexing and bounds trap | ✅ | ✅ | ✅ |
| `wrappingAdd` | ✅ | ❌ `E0801` | ❌ `E0801` |
| `send … to canBus` and other non-`console` sinks | ✅ | ❌ `E0801` | ❌ `E0801` |
| `rtTicks()` | ✅ | ❌ `E0801` | ✅ |

`--emit-standalone-elf` supports printing constant strings on Linux, such as `examples/hello.mlk`.

These builds use `stage0` by default for non-C targets, and `--compiler=stage2` also matches C semantics across `MulkIR-SSA` (`IntToF64`/`UIntToF64`, unsigned `u64` up to `UINT64_MAX`, stderr trap panics, or `E0801` refusal on unsupported constructs; [`P0-28`](feedback.md#2-p0--release-blockers)).

### 5.2b Which compiler runs your command

Mulk has two compilers: `stage0` (Rust) and `stage2` (written in Mulk). Choose one with `--compiler=stage0`, `--compiler=stage2` or `MULK_COMPILER`.

* **Default:** `stage2`, when `mulk` finds the `compiler/` folder. It looks only in `MULK_HOME`, `share/mulk` next to the `mulk` binary (`../share/mulk/compiler/`), or in the source checkout that the binary was built from, never in the current folder. The first command builds stage 2, which takes about a minute. LLVM, wasm and `selfhost` commands default to `stage0`.
* **Fallback when `compiler/` is absent:** `stage0`. Release archives, `install.sh`, Homebrew and `.deb` packages all install `share/mulk/compiler/`.

### 5.3 Colorless Structured Concurrency & Target-Calibrated WCET

Write clean lexical concurrency (`examples/alpha3_concurrency_traits.mlk`, `examples/modern_systems_showcase.mlk`) with zero `async`/`await` coloring — lowering `parallel`, `race` (with atomic winner tracking & `raceWinner()` / `raceCancelled()`), `supervise` (process-isolated `fork()`/`waitpid()` child supervision with restart tracking via `superviseRestarts()`), and `within:` (`_Atomic` deadline tracking via `withinOk()`), while `sema` statically rejects cross-branch shared-variable data races (`[E0303]`) and `MulkChannel` provides a lock-free C11 `_Atomic` SPSC ring (RFC 0003):

```mlk
// fragment: statements inside a task body (not a complete program)
let ch: Channel<i64, limit: 8> = channel(8)
ch.send(42)
if let item = ch.recv() {
    within: 50.ms {
        parallel {
            { send item to console }
            { send "worker_b" to console }
        }
    }
}
supervise {
    send "supervised_recovery_ready" to console
}
```

* **Exact semantics (verified Round 5, `0.1.0-alpha-4`):**
  * `within:` **measures** the block against its deadline and records the verdict in `withinOk()`. It does not abort the block.
  * `race` records the first finisher in `raceWinner()`. Losing branches are not pre-empted; they observe `raceCancelled()` cooperatively.
  * `Channel` is **single-producer / single-consumer**: sending from two `parallel` branches to the same channel is rejected at compile time (`E0303`), and returning a local `Channel` out of its creating function is rejected (`E0302`).
* **Real-Time Isolation Guard (`[E0404]`):** Inside `every:` or `memory: noHeap` deterministic tasks, `parallel`, `race`, and `supervise` are rejected at compile time because thread/worker fan-out introduces scheduler jitter; wait-free `latest ... or ...` and bounded `Channel<T, limit: N>` remain allowed.
* **Target-Calibrated WCET Verification (`--target=`):** Validate static `WCET_est` against hardware-specific nanosecond tables (`arm64-apple-darwin`, `aarch64-linux` Jetson Orin, `x86_64-linux`, `riscv32`, `thumbv8m`):
  ```bash
  ./stage0/target/debug/mulk check --target=aarch64-linux examples/alpha4_fieldbus_npu.mlk
  ./stage0/target/debug/mulk bench --target=aarch64-linux --diag=json examples/alpha4_fieldbus_npu.mlk
  ```

### 5.4 Hardware Fieldbus (SocketCAN-FD / EtherCAT), `wasm32-wasip3` & Edge CLI Tools

* **Zero-Heap Fieldbus (`std/robot/canfd_ecat_rt.h`, `std/hal/canbus_rt.h`, `examples/alpha4_fieldbus_npu.mlk`):** 64-byte BRS SocketCAN-FD frames (`mulk_canfd_open`, `mulk_canfd_tx_torque_mNm`) and EtherCAT PDO cyclic exchange (`mulk_ecat_pdo_exchange`), with deterministic host loopback/simulation when physical CAN hardware isn't attached (and `MULK_CANBUS_ANGLES="0.1,0.2,..."` env override for SIL sensor sweeps). Post-quantum cryptography (`std.crypto.pq`, `std/crypto/fips203_rt.h`, `std/crypto/fips204_rt.h`) provides constant-time, zero-heap ISO C17 (`-DMULK_NO_HEAP`) NIST FIPS 202 (SHA3/SHAKE + ACVP KATs), FIPS 203 `ML-KEM-768`, and branchless FIPS 204 `ML-DSA-65`. See [§5.4a](#54a-post-quantum-keys-and-signatures-stdcryptopq) for the API.
* **`wasm32-wasip3` & `MulkPlay`:** Compile verified modules into Wasm v1 binary `.wasm` (`\0asm\x01\0\0\0`) + `.wat` or run inside the sandboxed runner:
  ```bash
  ./stage0/target/debug/mulk build --target=wasm32-wasip3 examples/hello.mlk -o /tmp/hello_wasi
  ./stage0/target/debug/mulk play examples/hello.mlk --diag=json
  ./stage0/target/debug/mulk quant --dtype=int8 --diag=json examples/alpha4_fieldbus_npu.mlk
  ./stage0/target/debug/mulk probe --diag=json
  ./stage0/target/debug/mulk flash --target=thumbv8m --dry-run --diag=json examples/hello.mlk
  ./stage0/target/debug/mulk monitor --ticks=3 --diag=json examples/alpha4_fieldbus_npu.mlk
  rm -f /tmp/hello_wasi.wasm /tmp/hello_wasi.wat
  ```

* **Firmware status (`mulk flash`, `[preview]`):** `--dry-run` writes the linker script (`--board=stm32u575|stm32f4|netduinoplus2|rp2350|nrf5340|esp32c3|sifive_e` or `--memory-map=FLASH_ORIGIN,FLASH_LEN,RAM_ORIGIN,RAM_LEN`), startup C (including Cortex-M33 `CPACR` FPU unlock, weak interrupt-masked 64-bit `__atomic_*_8` shims, and naked RV32 `_start` setting `sp` + `mtvec`), and freestanding app C to `.mulk-cache/`. Without `--dry-run`, `mulk flash` links with `-lgcc`/hard-float or verified `compiler-rt`, and refuses unlinked images (`not-linked-refused`, exit 1, recommending `gcc-arm-none-eabi` / `gcc-riscv64-unknown-elf` or `--dry-run`). Both `stage0` and `stage2` emit freestanding HAL calls without `printf`. Firmware built that way boots in QEMU; it has not been tested on real hardware. Cross-linkers are not bundled in release archives.

### 5.4a Post-Quantum Keys and Signatures (`std.crypto.pq`)

ML-KEM-768 key exchange and ML-DSA-65 signatures, with keys drawn from the OS random generator. Both were checked against OpenSSL 4.1.1.

```mlk
module app.pq_demo

import hal.{console}
import std.crypto.pq.{mlkem768KeyGen, mlkem768Encaps, mlkem768Decaps, mldsa65KeyGen, mldsa65Sign, mldsa65Verify, pqBytesCtEq}

func runPqDemo() -> bool throws(str)
    memory: heap
    allow: []
{
    // Key exchange: the peer sends `kp.publicKey`, we answer with `enc.ciphertext`.
    let kp = mlkem768KeyGen() or fail "mlkem keygen failed"
    let enc = mlkem768Encaps(kp.publicKey) or fail "bad peer key"
    let shared = mlkem768Decaps(kp.secretKey, enc.ciphertext) or fail "bad ciphertext"
    let sealed = encrypt(42, using: enc.sharedSecret)
    let opened = declassify(decrypt(sealed, using: shared), "verified")
    assert(opened == 42)
    assert(pqBytesCtEq(enc.sharedSecret, shared))

    // Signature
    var msg = Bytes.new()
    let _m = msg.addStr("firmware-v2")
    let signer = mldsa65KeyGen() or fail "mldsa keygen failed"
    let sig = mldsa65Sign(signer.secretKey, msg) or fail "mldsa sign failed"
    return mldsa65Verify(signer.publicKey, msg, sig)
}

task main
    memory: heap
    allow: [console]
{
    let ok = runPqDemo() ?? false
    send ok to console
}
```

* **Explicit failure handling & `encrypt(..., using: Bytes)` (`P1-45` closed):** `mlkem768KeyGen`, `mlkem768Encaps`, `mlkem768Decaps`, `mldsa65KeyGen`, and `mldsa65Sign` return `throws(str)` on malformed input lengths, invalid keys, or CSPRNG errors; handle them with `or fail "..."` or `??`. `pqBytesCtEq(empty, empty)` returns `false`. Both `encrypt(v, using: ss)` and `decrypt(sealed, using: ss)` accept `Bytes` shared secrets directly via HKDF-SHA256 (`E0510` keeps decrypted output `secret`).
* Sizes in bytes: ML-KEM public key 1184, secret key 2400, ciphertext 1088, shared secret 32. ML-DSA public key 1952, secret key 4032, signature 3309.
* `mlkem768DeriveShared`, `sealPostQuantum`, `mldsa65SignVerify` and `mldsa65SignDigest` take 64-bit seeds and are **for tests only**.

### 5.5 Direct Machine Code & Zero-Linker Standalone Binaries (`ARM64`, `x86_64`, `RISC-V 64`)

Mulk includes deterministic zero-`clang` native object and standalone Linux `ET_EXEC` ELF64 emitters (`stage0/codegen/src/native_obj.rs` & `compiler/backends/native.mlk`):

```bash
mkdir -p /tmp/mulk_native

# Emit zero-clang native Mach-O / ELF64 relocatable object (`.o`)
./stage0/target/debug/mulk build examples/hello.mlk --emit-native-obj -o /tmp/mulk_native/hello_arm64

# Emit zero-linker standalone Linux ET_EXEC ELF64 (`.elf`) across architectures
./stage0/target/debug/mulk build examples/hello.mlk --emit-standalone-elf --target=aarch64-linux -o /tmp/mulk_native/a64
./stage0/target/debug/mulk build examples/hello.mlk --emit-standalone-elf --target=x86_64-linux  -o /tmp/mulk_native/x64
./stage0/target/debug/mulk build examples/hello.mlk --emit-standalone-elf --target=riscv64       -o /tmp/mulk_native/rv64

file /tmp/mulk_native/*.elf
rm -rf /tmp/mulk_native
```

### 5.6 C23 ABI Interop (`import c`)

Call existing C hardware/protocol headers directly (`examples/robot_supervisor.mlk`, `examples/telemetry_quic.mlk`) with zero runtime wrapper overhead:

```mlk
module app.ffi_demo

import hal.{console}
import c "std/robot/shm_ring.h"   // trusted toolchain header: carries its own `// @mulk-wcet-ns: N`

task control
    every: 1.ms
    memory: noHeap
    allow: [console, ffi]
{
    let echoed = mulk_shm_ring_self_test(0.35)
    send echoed to console         // -> [console] 0.350
}
```

* Calling C needs the `ffi` capability in `allow:` (otherwise `[E0501]`).
* Return types come from the header's prototypes, including local `#include "..."` files: C integers, floats, `bool`, `const char*`, `enum`s, and `typedef` aliases of these. Using a `void`, struct or other opaque return as a value is `[E0308]`; wrap it in a `static inline` function that returns a scalar.
* Inside an `every:` call graph, **your own** C header needs a bound on its import: `@wcet(ns: 300) import c "my.h"` (otherwise `[E0407]`: unannotated C FFI call, [RFC 0003](spec/rfcs/0003-ffi-wcet-and-channels.md)). The bound is added to the task's `WCET_est`. Trusted toolchain headers such as `std/robot/shm_ring.h` carry their own `// @mulk-wcet-ns: N`.

### 5.7 Running & Testing Self-Hosting (`compiler/main.mlk` & `compiler/cli.mlk`)

`compiler/` ([compiler/README.md](compiler/README.md)) implements the full pure-Mulk self-hosted `mulkc` compiler (`main.mlk`, `cli.mlk`, `loader.mlk`, `lexer.mlk`, `parser.mlk`, `fmt.mlk`, `ast.mlk`, `sema*.mlk`, `mulkir/ir.mlk`, `codegen.mlk`, and `backends/*.mlk`), achieving triple-stage bootstrap convergence (`stage0 -> stage1 -> stage2 == stage3`, `template_bootstrap: false`) and standalone CLI subcommands (`check`, `build`, `run`, `test`, `fmt`, `lint`, `doc`, `audit`, `approve`, `init`, `clean`, `doctor`) verified via `mulk selfhost --diag=json` and [ROADMAP.md §4a](ROADMAP.md#4a-deep-breakdown-stage-2-compiler-independence-compiler).

```bash
mkdir -p /tmp/mulk_s1

# 1. Verify and build the Stage-1 self-hosted compiler via Stage-0
./stage0/target/debug/mulk check compiler/main.mlk
./stage0/target/debug/mulk build compiler/main.mlk -o /tmp/mulk_s1/mulkc_stage1

# 2. Run Stage-1 with JSON diagnostics and emit C23, Mach-O .o, ELF64 .o, and ET_EXEC ELF64
MULK_STAGE1_IN=examples/first_loop.mlk \
MULK_STAGE1_DIAG=json \
MULK_STAGE1_OUT=/tmp/mulk_s1/out.c \
MULK_STAGE1_OBJ=/tmp/mulk_s1/out_macho.o \
MULK_STAGE1_ELF=/tmp/mulk_s1/out_elf.o \
MULK_STAGE1_ELF_EXEC=/tmp/mulk_s1/out_exec.elf \
/tmp/mulk_s1/mulkc_stage1

# 3. Inspect emitted artifacts and compile + run emitted C23 output
file /tmp/mulk_s1/out_macho.o /tmp/mulk_s1/out_elf.o /tmp/mulk_s1/out_exec.elf
clang -std=c2x /tmp/mulk_s1/out.c -o /tmp/mulk_s1/out_bin && /tmp/mulk_s1/out_bin
rm -rf /tmp/mulk_s1
```

### 5.8 Running the 2 kHz Control Loop Benchmark (`benchmarks/ros2-vs-mulk`)

Compare Mulk's zero-heap lock-free control loop against a local C/pthread mutex proxy (or benchmark any custom `.mlk` module):

```bash
# One-command CLI benchmark runner (human or --diag=json)
./stage0/target/debug/mulk bench
./stage0/target/debug/mulk bench examples/hello.mlk --diag=json
./stage0/target/debug/mulk clean
```

---

### 5.9 Reading `.env` Files & Full-Stack Data Drivers (Redis, Valkey, SQLite, PostgreSQL, BullMQ)

Mulk enforces **explicit capability security (`allow: [fs, env]`)** for configuration loading—code can never silently read filesystem secrets or OS environment variables without declaring `fs` and `env`.

#### How Mulk Reads a `.env` File
1. **Load `.env` into Process Environment (`std.core.env`):**
   `loadDotEnv(".env")` parses `KEY=VALUE` lines without heap allocation (skipping `#` comments, whitespace, optional `export `, and quotes) and populates missing OS env keys (`setenv(..., 0)` so real environment variables always override `.env`).
2. **Validate & Parse Typed Config in One Sight (`mulk.schema`):**
   `check(AppEnvConfig, env: "")` and `parse(AppEnvConfig, env: "")` automatically match camelCase record fields (like `redisUrl`, `jwtSecret`, `port`) to `UPPER_SNAKE_CASE` `.env` keys (`REDIS_URL`, `JWT_SECRET`, `PORT`) or prefixed keys (`env: "APP"` → `APP_PORT`). You can also pass inline `.env` text directly to `check(AppEnvConfig, env: rawDotEnv)` for pure in-memory config testing.

```mulk
import std.core.env.{loadDotEnv, envString}
import mulk.schema.{Slug, Port, check, parse}
import hal.{fs, env, console}

record AppEnvConfig {
    serviceSlug: Slug
    port:        Port
    redisUrl:    str
    jwtSecret:   secret str limit 16..128
}

task bootConfig
    memory: noHeap
    allow: [fs, env, console]
{
    let loaded = loadDotEnv(".env")
    if check(AppEnvConfig, env: "") {
        let cfg = parse(AppEnvConfig, env: "")
        let url = envString("REDIS_URL", cfg.redisUrl)
        send cfg.serviceSlug to console
        send cfg.port to console
    }
}
```

#### Full-Stack Data Drivers (`std/data/`) & Real-World App ([commerce_order_hub.mlk](examples/commerce_order_hub.mlk))
* **Redis / Valkey (`std.data.redis`):** `redisConnect("valkey://127.0.0.1:6379")`, `redisSet`, `redisGet`, `redisIncr`, `redisClose` — speaks real RESP3 over POSIX TCP when a server is listening and seamlessly falls back to a deterministic zero-heap local KV/list store offline.
* **PostgreSQL (`std.data.postgres`):** `pgConnect("postgres://...")`, `pgExec("BEGIN")` / `"COMMIT"`, `pgInsertLedger`, `pgCommittedTotalCents` — speaks PG Wire v3 (`StartupMessage` + `'Q'` query frames) over TCP with `recv()` reply validation and strict local fallback control.
* **SQLite (`std.data.sqlite`):** `sqliteOpen("/tmp/audit.db")`, `sqliteExec`, `sqliteUpdateVersioned`, `sqliteInsert`, `sqliteFindVal`, `sqliteCount`, `sqliteClose` — directly backed by embedded `libsqlite3` (`dlopen`) writing real `"SQLite format 3"` databases (`:memory:` or disk `.db`).
* **Auth, Networking, OS & Observability (`std.net.auth`, `std.net.http`, `std.net.socket`, `std.net.otel`, `std.os.os`, `std.fs.file`, `std.crypto`, `std.sync`):** RFC 7519 HS256 JWT + OIDC/JWKS `RS256`/`ES256` verification (`signJwtHs256`, `verifyBearerToken`, `verifyOidcFromJwksUrl`), generic HTTP/1.1 + TLS 1.3 client (`httpGet`, `httpPost`, `httpRequest`, `httpLastStatus`), non-blocking TCP & TLS 1.3 SNI sockets (`tcpConnect`, `tlsConnect`, `sockSend`, `sockRecv`, `sockClose`), vendor-neutral OTLP/HTTP JSON (`otelExportSpan`, `otelExportMetrics`), POSIX CLI args/env/process (`std.os.os`), recursive directories/rename (`fsMkdirAll`, `fsRename`, `fsListDir`), FIPS 180-4 SHA-256, ChaCha20-Poly1305 AEAD, X25519 ECDH, and C11 `_Atomic` lock-free SPSC rings (`ringOpen`, `ringPush`, `ringPop`).
* **BullMQ (`std.data.bullmq`):** `queueOpen("order-fulfillment", redisConn)`, `queueAdd` (priority), `queueTakeNext`, `queueComplete`, `queueFail(q, id, maxAttempts)` — mirrors BullMQ `bull:<queue>:{id,wait,active,completed,failed}` keys in Redis/Valkey.

Run the complete end-to-end backend application ([examples/commerce_order_hub.mlk](examples/commerce_order_hub.mlk) + [examples/commerce_order_hub.env](examples/commerce_order_hub.env)):

```bash
./stage0/target/debug/mulk run examples/commerce_order_hub.mlk
```

### 5.10 Native RFC 6455 WebSocket & Server-Sent Events (`SSE`) (`mulk.web`)

`mulk.web` includes a **zero-heap RFC 6455 WebSocket** engine and **Server-Sent Events (`text/event-stream`)** streaming runtime backed by lock-free thread-safe ring buffers and live POSIX TCP sockets (`std/web/ws_sse_rt.h`, `std/web/web.mlk`):

* **RFC 6455 WebSocket:**
  * FIPS 180-4 SHA-1 + RFC 4648 Base64 `Sec-WebSocket-Accept` computation (`webWsAcceptKey`), HTTP `101 Switching Protocols` Upgrade responder (`webWsHandshake`), and constant verification (`webWsVerifyHandshake`).
  * Binary wire frame packing & unmasking (`webWsEncodeFrameHex`, `webWsDecodeFrameHex`, `webWsBuildCloseHex`) supporting `FIN`, Text (`0x1`), Binary (`0x2`), Close (`0x8` + status code), Ping (`0x9`), Pong (`0xA`), 7-bit/16-bit lengths, and 4-byte XOR client masking keys.
  * Live POSIX TCP loopback channels (`webWsListenLocal`, `webWsBoundPort`, `webWsAcceptClient`, `webWsConnectLocal`, `webWsSendText`, `webWsRecvText` with automatic Ping->Pong auto-reply, `webWsClose`) alongside deterministic in-memory channels (`webWsChannelOpen`).
* **Server-Sent Events (`SSE`):**
  * Strict `Content-Type: text/event-stream; charset=utf-8`, `Cache-Control: no-cache`, and `X-Accel-Buffering: no` headers (`webSseHeaders`).
  * Multiline `data:` event formatting with CR/LF field injection sanitization (`webSseFormatEvent`), monotonic ring stream buffer (`webSseStreamOpen`, `webSsePublish`, `webSsePollSince`) with automatic **`Last-Event-ID` reconnect replay**, and live POSIX TCP push (`webSseServeOnce`, `webSseFetchLocal`).
* **Multi-Version HTTP Engine (`HTTP/1.0`, `HTTP/1.1`, `HTTP/2` `h2`/`h2c`, `HTTP/3` `h3` framing, & Custom ALPN Registry, `std/web/http_multi_rt.h`):**
  * **Semantic Protocol Registry & Negotiator:** Built-in zero-heap ALPN/protocol negotiation across `http/1.0`, `http/1.1`, `h2c`, `h2`, and `h3` (`webProtoNegotiate`, `webAlpnSelect`, `webHttpDetectVersion`), plus live custom protocol registration via `webProtoRegister("mulk-rpc/2", "MULK-RPC/2.0", 2, 1)`.
  * **Binary Wire Codecs & Live Upgrades:** RFC 9113 HTTP/2 9-byte binary frames (`SETTINGS`, `HEADERS`, `DATA`, `PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n` prior-knowledge + `Upgrade: h2c` -> `101 Switching Protocols`), RFC 9114/9204 HTTP/3 QUIC variable-length integers & QPACK HEADERS (`webH3EncodeHeadersHex`, `webH3DecodeFrameHex`), `Alt-Svc: h3=":443"; ma=86400` emission, and version-selected `webFetchWithProto(url, proto)`.
* **Tests & Showcase:** [examples/ws_sse_realtime_stream.mlk](examples/ws_sse_realtime_stream.mlk) and [tests/ws_sse_test.mlk](tests/ws_sse_test.mlk).

### 5.11 Zero-Heap Non-SQL Databases (`std.data.mongo`, `std.data.dynamo`) & Native VectorDB (`std.db.vector`)

Mulk provides first-class zero-heap NoSQL document/partition stores and embedded multi-dimensional VectorDB search ([nosql_rt.h](std/data/nosql_rt.h), [vector_rt.h](std/db/vector_rt.h)):

* **MongoDB (`std.data.mongo`):** Binary BSON + `OP_MSG` (`2013`) wire protocol encoder/validator (`mongoEncodeOpMsgHex`, `mongoVerifyOpMsgHex`), collection CRUD (`mongoConnect`, `mongoInsertOne`, `mongoFindOne`, `mongoUpdateOne`, `mongoDeleteOne`, `mongoCreateIndex`), `_id` deduplication (`-2`), JSON attribute filters, and `Muid<T>` primary keys.
* **DynamoDB (`std.data.dynamo`):** Composite Partition+Sort key (`PK` + `begins_with(SK)`) store (`dynamoOpen`, `dynamoPutIfAbsent`, `dynamoUpdateConditional`, `dynamoQueryPkPrefix`, `dynamoGetItem`, `dynamoDeleteItem`), `attribute_not_exists` (`-2`) guards, Change Streams (`dynamoStreamPoll`), and real cryptographic AWS Signature Version 4 (`dynamoSignSigV4`).
* **Native VectorDB (`std.db.vector`):** Variable dimensionality up to 64D with Cosine, L2 Euclidean, and Dot metrics (`vecOpen`, `vecUpsert`, `vecUpsert4`, `vecSearch`, `vecBestId`, `vecBestScore`), metadata pre-filtering (`tenant`, `category`), Scalar Int8 quantization (`vecQuantizeI8`), Qdrant-compatible JSON search (`vecHttpSearchJson`), and `"MVEC1"` binary snapshots (`vecSaveSnapshot`, `vecLoadSnapshot`).
* **Tests & Showcase:** [tests/nosql_vector_db_test.mlk](tests/nosql_vector_db_test.mlk) and [examples/nosql_vector_hybrid_app/main.mlk](examples/nosql_vector_hybrid_app/main.mlk).

### 5.12 Zero-Heap Industry Formats (`std.fmt.text`, `std.fmt.bin`, `std.fmt.columnar`)

Mulk provides zero-heap codecs across text configs, binary RPC frames, and columnar ML storage ([text_rt.h](std/fmt/text_rt.h), [bin_rt.h](std/fmt/bin_rt.h), [columnar_rt.h](std/fmt/columnar_rt.h)):

* **Group A — Text & Config (`std.fmt.text`):** RFC 8259 JSON, JSONC/JSON5 (`jsonStripComments`), NDJSON (`ndjsonAt`), TOML v1.0 (`tomlGetStr`, `tomlToJson`), indented YAML 1.2 (`yamlGetStr`, `yamlToJson`), RFC 4180 quoted CSV/TSV (`csvCellByCol`, `csvSumColF64`), XML (`xmlGetText`, `xmlGetAttr`), and INI/env (`iniGetStr`).
* **Group B — Binary Wire & Zero-Copy (`std.fmt.bin`):** MessagePack (`mpackEncodeMap2Hex`), RFC 8949 canonical CBOR (`cborEncodeMap2Hex`), Protocol Buffers ZigZag/varint wire frames (`pbEncodeMsg3Hex`, `pbReadStrHex`, `pbReadI64Hex`), and FlatBuffers-style O(1) offset frames (`zcPackHex`).
* **Group C — ML & Columnar Analytics (`std.fmt.columnar`):** HuggingFace `safetensors` F32 header+tensor packing (`stPackF32Weights4Hex`, `stDotF32Hex`) and CSV-to-Arrow IPC (`ARROW1`) columnar streams (`colOpen`, `colAppendCsv`, `colExportArrowIpcHex`).
* **Tests & Showcase:** [tests/formats_test.mlk](tests/formats_test.mlk) and [examples/formats_polyglot_pipeline.mlk](examples/formats_polyglot_pipeline.mlk).

---

## 6. Part IV — Enterprise: Zero-Trust Supply Chain, Multi-BOMs, Ed25519 Signing & Industry Standards

### 6.1 Zero-Trust Manifest (`Mulk.toml`) & Cryptographic Lockfile (`Mulk.lock`)

Every package manifest enforces strict compile-time supply-chain policy (`Mulk.toml`):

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

* Fail-closed supply-chain defaults in `0.1.0-alpha-4`: `allow_build_scripts = false`, `require_signed_packages = true`, and `mulk add <org/pkg>` rejects unknown/unverified packages unless cryptographically verified in `Mulk.lock`.
* Setting `allowBuildScripts = true` or `requireSignedPackages = false` triggers `[E0503]`/`[E0504]`.
* Granting undeclared/unapproved dependency capabilities is blocked (`[E0502]`).
* Regenerate or verify `Mulk.lock`:
  ```bash
  ./stage0/target/debug/mulk approve --lock
  ./stage0/target/debug/mulk approve --check
  ```

### 6.2 Signed Release Builds, CycloneDX SBOM, Verification & Air-Gapped Bundles

Generate an RFC 8032 Ed25519 signing keypair, produce a signed release binary + CycloneDX 1.5 SBOM + Capability Audit Report + `.provenance.json`, verify integrity, and export an air-gapped tarball:

```bash
mkdir -p /tmp/mulk_ent

# 1. Generate Ed25519 signing keypair (`.key` + `.pub`)
./stage0/target/debug/mulk keygen -o /tmp/mulk_ent/release_signer

# 2. Signed release build (creates binary, .sbom.json, .multi-bom.json, .capabilities.json, .provenance.json)
./stage0/target/debug/mulk build --release \
  --sign-key=/tmp/mulk_ent/release_signer.key \
  examples/first_loop.mlk \
  -o /tmp/mulk_ent/first_loop_rel

# 3. Verify signature, binary SHA-256, and provenance metadata
./stage0/target/debug/mulk verify \
  /tmp/mulk_ent/first_loop_rel \
  --pub-key=/tmp/mulk_ent/release_signer.pub

# 4. Package air-gapped enterprise bundle (.tar.gz + sha256)
./stage0/target/debug/mulk bundle examples/first_loop.mlk -o /tmp/mulk_ent/first_loop_bundle.tar.gz

ls -la /tmp/mulk_ent/
rm -rf /tmp/mulk_ent
```

### 6.3 AI Agent Loops, `mulk lint`, `mulk audit`, `mulk doc`, `mulk ci`, & MCP Server

* **AI-Agent Self-Correction (`--diag=json` & `schemaAgentHint()`):** Both `stage0` (`mulk check --diag=json`) and `stage1` (`MULK_STAGE1_DIAG=json`) emit machine-readable JSON diagnostics with error codes and exact source spans, while `mulk.schema` validation exposes `schemaAgentHint()` plus linear-time validators (`Email`, `Uuid`, `Url`, `Hostname`, `Slug`, `Ipv4`, `MacAddress`, `Port`, `IsoDate`, `SemVer`) and optional `allowUnknownFields` on `record`.
* **Native Debugging, Profiling & FFI Bindings:**
  ```bash
  ./stage0/target/debug/mulk build --debug examples/first_loop.mlk -o /tmp/first_loop_dbg
  ./stage0/target/debug/mulk profile examples/first_loop.mlk --diag=json
  ./stage0/target/debug/mulk bindgen std/units/units.mlk -o /tmp/mulk_bindings
  ```
* **AI-Era Linter (`mulk lint`):** Flags unused capabilities (`[L0101]`), unused `secret` bindings (`[L0102]`), missing one-sight pure headers (`[L0103]`), and formatting drift (`[L0104]`, autofixed safely with `--write`).
* **One-Command Enterprise CI (`mulk ci`) & Multi-BOM Audit (`mulk audit`):**
  ```bash
  ./stage0/target/debug/mulk ci --diag=json examples
  ./stage0/target/debug/mulk audit --diag=json examples/first_loop.mlk
  ./stage0/target/debug/mulk doc examples/first_loop.mlk -o /tmp/api.md && rm -f /tmp/api.md
  ```
  *Release builds (`--release`) and `mulk audit` emit CycloneDX 1.6 Multi-BOM reports covering SBOM, CBOM (cryptography), ML-BOM (tensors/models), and HBOM (hardware targets).*
* **Doc Comments (`//!` / `///`) & `mulk doc`:** Doc comments are Markdown with optional `# Parameters`, `# Returns`, `# Errors`, `# Traps`, `# Security` and `# Example` sections ([spec/01 §1.1](spec/01-lexical-and-syntax.md#11-doc-comment-standard)). `mulk doc --check` requires a summary on every item, `# Errors` on `throws` functions and `# Security` on functions with `secret` parameters; `mulk doc --test` type-checks every example.
  ```mulk
  //! `demo.tokens` — signs short-lived service tokens.
  module demo.tokens

  import std.net.auth

  /// Signs a session token whose JSON claims are `claimsJson`.
  ///
  /// # Parameters
  /// - `claimsJson`: the JWT payload, for example `{"sub":"node-1"}`.
  /// - `key`: the HS256 service key.
  ///
  /// # Returns
  /// A compact HS256 JWT.
  ///
  /// # Security
  /// The token stays `secret`, so it cannot be logged or printed (`E0510`).
  func sessionToken(claimsJson: str, secret key: str) -> str
      memory: noHeap
      allow: []
  {
      return signJwtHs256("{\"alg\":\"HS256\"}", claimsJson, key)
  }
  ```
* **Native MCP Server (`mulk mcp`):** Exposes `check_file`, `inspect_ast`, `query_wcet_budget`, and `list_approved_packages` over stdio JSON-RPC 2.0 to AI coding assistants:
  ```bash
  printf '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}\n' | ./stage0/target/debug/mulk mcp
  ```
* **Editor & IDE Support (`editors/` & `mulk-lsp`):**
  * [editors/tree-sitter-mulk](editors/tree-sitter-mulk/grammar.js): Incremental Tree-sitter grammar (`table record`, `@tenantScoped`, `@systemAdmin`, `route`/`endpoint`, `test`, `while`/`break`/`continue`) + `highlights.scm`.
  * [editors/vscode-mulk](editors/vscode-mulk/package.json): Official VS Code / Cursor / Antigravity extension (`v0.4.0`) + `mulk-lsp` providing IntelliSense for `std.id` (`Muid`, `muidNewFor`), `mulk.db` ORM (`dbAutoMigrate`, `sql`), `mulk.web` (`route`), `@` attribute completion, `Own<T>`/containers/temperatures, TextMate interpolation (`\(var)`), snippets (`table`, `muid`, `orm`, `sql`, `route`, `test`), and palette commands (`Lint`, `Test File`, `db verify/diff/migrate`, `OpenAPI 3.1`, `Serve`, `Serve TLS 1.3`, `Generate Docker/Compose`, `Stage-2 Self-Host`, `MulkDbg` DAP).

---

### 6.4 Industry Standards, Security Frameworks & Interoperability Matrix

Mulk bakes compliance, cryptographic inventory, and safety guardrails directly into the compiler and `--release` pipeline rather than bolting them on afterward with external scripts:

| Standard / Specification | Mulk Mechanism (`0.1.0-alpha-4` Implemented) | Practical Compliance Value |
| :--- | :--- | :--- |
| **CycloneDX 1.5 / 1.6 (SBOM, CBOM, ML-BOM, HBOM)** | `mulk build --release` emits `<bin>.cdx.json` + `<bin>.multi-bom.json`; `mulk audit --diag=json` emits `multi_bom` | Automates component (`sbom`), crypto primitives & secrets (`cbom`), `Tensor` models (`mlbom`), and peripheral target (`hbom`) inventories for **EU CRA**, **US EO 14028**, and **NTIA** readiness. |
| **RFC 8032 Ed25519 & SHA-256 Provenance** | `mulk keygen`, `--sign-key=...`, `mulk verify`, `Mulk.lock` (`mulk approve`), `mulk bundle` | Cryptographically binds binaries, SBOMs, and capability audits in `.provenance.json` with reproducible air-gapped tarballs (**SLSA**-aligned artifact integrity). |
| **NIST SP 800-207 (Zero Trust / Least Privilege)** | Pure-by-default `allow = []`, capability attenuation (`[E0501]`), banned build scripts (`[E0502]`–`[E0504]`) | Prevents slopsquatting and poisoned dependencies from accessing sockets, disk, or env vars implicitly. |
| **CWE-200 / CWE-208 Side-Channel Prevention** | Compile-time `secret` taint propagation, sink blocking, branch/index bans (`[E0510]`), C scope-exit zeroization | Eliminates accidental secret logging and key-dependent cache/timing side channels at compile time. |
| **ISO 26262 / IEC 61508 / DO-178C Engineering Patterns** | `memory: noHeap`, bounded `for`, no recursion, no blocking locks, static target WCET (`[E0401]`–`[E0407]`) | Enforces deterministic memory & worst-case timing discipline in software *(note: Mulk provides compiler-enforced static patterns and is not itself a third-party certified qualification suite)*. |
| **JSON Schema Draft 2020-12** | `toJsonSchema(Record)`, `allowUnknownFields`, linear-time validators, `writeOnly: true` | Single source of truth connecting compiled zero-`malloc` C23 boundary parsers directly to HTTP/OpenAPI/MCP schemas. |
| **Open Tooling & Binary Interop ABIs** | C17/C23 (`import c`, `mulk bindgen` `.h`/`.py`/`.d.ts`), `wasm32-wasip3` (`--emit-wasm`), LLVM IR, MLIR, PTX 8.0, SPIR-V 1.5, MCP JSON-RPC 2.0 | Zero-glue interoperability with C/ROS drivers, Python/TypeScript hosts, WebAssembly sandboxes, GPUs/NPUs, and AI IDEs. |

---

## 7. Part V — Side-by-Side Famous Programming Language Code Comparisons

### 7.1 Architectural Comparison Matrix

| Dimension | **Mulk (`0.1.0-alpha-4`)** | **C / C++20** | **Rust** | **Zig** | **Go** | **Python** |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Memory Safety & GC** | Compile-time `read`/`edit`/`take` + `noHeap`, no GC | Manual (`malloc`/`free`), UB-prone | Compile-time lifetimes & borrow checker, no GC | Manual explicit allocators + runtime safety checks in Debug | Tracing GC (millisecond tail latency) | Refcounting + cyclic GC |
| **Ambient Authority** | **Zero ambient authority** (`allow: [...]` per task/func, dep `allow = []`) | Full process authority | Full process authority | Full process authority | Full process authority | Full process authority |
| **Secret / Side-Channel Safety** | Compile-time `secret` taint, branch/index block (`[E0510]`), auto-zeroize | Manual (`explicit_bzero`, Valgrind/ctgrind) | External crates (`zeroize`, `subtle`); no language taint pass | Manual | Manual (`subtle`) | Not checked natively |
| **Hard Real-Time / WCET** | Built-in `every: 500.us` 7-rule verifier (`[E0401]`–`[E0407]`) | External analyzers / MISRA / manual discipline | Requires `#![no_std]` + manual lock/alloc discipline | No built-in WCET or loop-bound verifier | Unsuitable for hard RT (GC STW + scheduler) | Unsuitable (GIL + GC + interpreter) |
| **SI Physical Units & Frames** | Native unit literals + 6D vector + frame checks (`[E0310]`–`[E0313]`) | Libraries (`mp-units`) via templates | Crates (`uom`) via verbose generics | Manual / comptime types | Manual | External (`pint`), runtime cost |
| **Fixed Tensors & GPU/NPU** | Native `Tensor<[M, N], f16>` + `--emit-mlir`/`ptx`/`spirv` | C++ + CUDA/TensorRT glue | Separate crates / bindings | Separate C bindings | cgo wrappers | PyTorch / NumPy + CUDA C++ glue |
| **Cognitive Load / Syntax** | 29 keywords, zero macros, zero lifetimes | Preprocessor macros, SFINAE/concepts, UB rules | Lifetimes `'a`, macros, turbofish `::<>` | Clean core + `comptime` | Very small language | Very concise dynamic syntax |
| **Build & Supply-Chain Security** | Build scripts banned, `mulk approve`, SBOM + Ed25519 provenance | CMake/Make arbitrary scripts; manual SBOM | `build.rs` runs arbitrary code at compile time | `build.zig` runs arbitrary Zig code at compile time | Pure Go builds; no capability sandbox | `setup.py`/wheels can execute arbitrary install scripts |
| **Current Maturity (`0.1.0-alpha-4`)** | Stage-0 primary + Stage-1/Stage-2 bootstrap parity (`mulk selfhost`) verified (architect probes, `dod_v01` end-to-end suites, `guarantee_rover` proofs & LLVM differentials, native `tests/*.mlk` suites, checked example files incl. multi-module projects, RFCs `0001`–`0006`, canonical `std/` sysroot trust, RFC 8439 ChaCha20-Poly1305 `Sealed<T>`, checked integer overflow traps, `libsqlite3`-backed SQLite, `std.id`, `mulk.db` ORM, NoSQL + VectorDB, `std.fmt`, Web Search/Fetch, `mulk serve` + `mulk.web` `1.0`/`1.1`/`h2c`/`h2`/`h3`/WS/SSE, `kqueue`/`epoll`/`io_uring`, `book/01`–`book/05`) | Decades of global ecosystem | Mature production systems ecosystem | Growing 0.x systems ecosystem | Mature cloud/networking ecosystem | Dominant AI/scripting ecosystem |

### 7.2 Real-Time Motor Control: Mulk vs. C++/ROS 2, Rust, Zig, Go & Python

#### Example: 2 kHz Torque Loop + Encrypted Telemetry

**In Mulk (`examples/first_loop.mlk`):**  
Zero heap, bounded deadline, compile-time unit check (`Radians * NmPerRad -> Nm`), zero ambient authority, constant-time secret handling — all checked before execution:
```mlk
module robot.actuator

import std.units.{Radians, NewtonMeters, NmPerRad, Microseconds}
import hal.{canBus, npu0, radio}

task balanceRobot
    every: 500.us
    memory: noHeap
    allow: [canBus, npu0, radio]
{
    let defaultPose = 0.0.rad
    let deviceKey = "mulk-edge-root-key"
    let measured  = read canBus.jointAngles()
    let target    = latest aiPolicy.predict(on: npu0) or defaultPose
    let torque    = (target - measured) * 42.0.NmPerRad
    let safeForce = torque.limit(between: -40.0.Nm, and: 40.0.Nm)
    send safeForce to canBus
    let sealed = encrypt(safeForce, using: secret deviceKey)
    send sealed to radio
}
```

**Why C++ / ROS 2 struggles ("Two-Brain Gap"):**
* Robotics stacks split Python AI (`torch`/ROS 2 topic) from C++ control loops (`rclcpp`), incurring serialization/IPC/mutex jitter.
* C++ silently allows `double force = angle + torque;` unless heavy template libraries are added; Mulk rejects it (`[E0310]`).
* Any third-party C++ dependency linked into the binary can silently call `socket()`, `fopen()`, or `getenv()`, whereas Mulk rejects undeclared capabilities at compile time (`[E0501]`).

**Why Mulk differs from Rust:**
* Rust guarantees memory/thread safety, which is awesome for systems code — yet `cargo build` executes arbitrary `build.rs` scripts, crates have full ambient OS access (`std::net`, `std::fs`), secret leaks (`println!("{key}")`) compile fine, and hard RT WCET bounds aren't verified natively in `rustc`.
* Mulk drops lifetime annotations and macro metaprogramming in favor of 3 English borrow words (`read`/`edit`/`take`) and moves security capabilities, secrets, units, and real-time deadlines directly into the core compiler.
* *Trade-off:* Rust today has a massive crate ecosystem and full production backend support; Mulk is an early `0.1.0-alpha-4` compiler targeting Robotics/Physical-AI, Data/Networking, and Zero-Trust critical infrastructure.

**Why Mulk differs from Zig:**
* Zig excels at C interop, manual allocator control, and `comptime` genericity without hidden allocations.
* Mulk goes further on **compile-time policies**: static borrow/move safety (`[E0301]`–`[E0304]`), zero ambient authority (`allow`), secret side-channel prevention (`[E0510]`), SI dimensional checks, and static WCET checks, while prohibiting arbitrary build scripts (`allowBuildScripts = false`).

**Why Mulk differs from Go & Python:**
* **Python** is great for offline model training and prototyping, but runtime interpretation, GIL contention, dynamic typing, and GC pauses make deterministic 2 kHz bare-metal motor control impossible without C++/CUDA extensions.
* **Go** simplifies concurrent network servers via goroutines + GC, whereas Mulk eliminates GC completely, compiles directly to bare metal / MLIR / PTX / SPIR-V / WASM, and prevents ambient network/filesystem access by default.

### 7.3 Boundary Validation: Mulk (`mulk.schema`) vs. TypeScript (Zod) & Python (Pydantic)

**TypeScript (Zod) / Python (Pydantic):** Require heap allocations, regex engines (potential ReDoS), and runtime reflection; secrets in errors easily leak into HTTP/log traces unless carefully scrubbed everywhere manually.

**In Mulk (`examples/schema_api_gateway.mlk`):**
```mlk
// fragment: record + statements; see examples/03_advanced/04_zero_heap_schemas.mlk for the full program
record DeviceConfig {
    host:   Hostname
    port:   Port
    apiKey: secret Text limit 16..128
}
// Compile-time static Draft 2020-12 schema (0 runtime cost):
let schema = toJsonSchema(DeviceConfig)
// Zero-malloc deterministic validation + automatic [REDACTED] on apiKey failure:
if !check(DeviceConfig, from: rawJson, maxBytes: 4096, maxDepth: 8) {
    send schemaAgentHint() to console
}
```

### 7.4 Structured Concurrency & Errors: Mulk vs. Go & Rust

| Aspect | **Mulk (`0.1.0-alpha-4`)** | **Go (`1.2x`)** | **Rust (`tokio` / std)** |
| :--- | :--- | :--- | :--- |
| **Error Propagation** | `-> T throws(E)` + `or fail` + `??` (stack tagged struct, zero exceptions) | Tuple `(val, err)` + repetitive `if err != nil` | `Result<T, E>` + `?` |
| **Async / Function Coloring** | **Zero coloring** (`parallel`/`race`/`within:`/`Channel`) | Colorless M:N goroutines + GC | `async fn` / `.await` / `Pin` function coloring |
| **Hard Real-Time Guard** | `[E0404]` blocks `parallel`/`race` inside `every:` RT loops automatically | No compile-time guard against spawning goroutines or GC stalls in RT code | Manual discipline; `tokio` spawns/allocates unless separated into `#[no_std]` |

---

## 8. Appendix — Complete CLI Flags & Diagnostic Code Reference

### 8.1 `mulk` CLI Quick Reference

| Command | Purpose |
| :--- | :--- |
| `mulk init` / `mulk new` `[name]` | Scaffold `Mulk.toml` + `src/main.mlk` |
| `mulk add <pkg>` | Verify & install signed package tarball from `MULK_REGISTRY_DIR` (`SHA-256` + `Ed25519`) |
| `mulk check <file.mlk>` | Run lexer, parser, and all cross-module semantic/security/RT verifiers |
| `mulk fmt <file.mlk...>` | Canonical formatter (`--check`, `--stdout`) |
| `mulk build <file.mlk>` | Compile native binary (supports `--debug`/`-g`, `--release`, `--sign-key`, `--emit-*`, `--target`) |
| `mulk debug <file.mlk>` / `mulk dap` | Launch `MulkDbg` zero-trust DAP server (`evaluate`, secret `<REDACTED>` masking) |
| `mulk sim <file.mlk> [--ticks=N]` | Compile and execute deterministic SIL/HIL simulation ticks |
| `mulk selfhost [--diag=json]` | Verify triple-stage `Stage-2 == Stage-3` convergence (`template_bootstrap: false`), lexer/parser/formatter parity, and identical run output for every example and test program (see [ROADMAP.md §4a](ROADMAP.md#4a-deep-breakdown-stage-2-compiler-independence-compiler)) |
| `mulk ota <file.mlk>` / `mulk otel` | Verify signed OTA bundle or export OpenTelemetry traces |
| `mulk run <file.mlk>` | Verify, compile, and run immediately |
| `mulk profile <file.mlk> [--diag=json]` | Profile monotonic min/avg/p95/max execution latency (`MulkProf`) |
| `mulk test [path...] [--diag=json]` | Verify, compile, and run `.mlk` test targets |
| `mulk bench [file.mlk] [--diag=json]` | Run the 2 kHz latency/jitter benchmark harness (or time a target `.mlk`) |
| `mulk audit [file.mlk] [--diag=json]` | Audit `Mulk.toml`/`Mulk.lock` policies, capabilities & CycloneDX 1.6 Multi-BOM |
| `mulk bindgen <file.mlk> [-o dir]` | Generate C23 (`.h`), Python `ctypes` (`.py`), and TypeScript (`.d.ts`) bindings |
| `mulk doc <path...> [-o out.md] [--json] [--check] [--test]` | Generate Markdown/JSON API docs from `//!` & `///` doc comments, enforce doc coverage and required sections (`--check`), or type-check every `# Example` block (`--test`) |
| `mulk lint [path...] [--write] [--diag=json]` | Lint capability hygiene, unused `secret`s & fmt drift |
| `mulk ci [path...] [--diag=json]` | Run single-pass zero-trust CI gate (manifest, check, test) |
| `mulk mcp` | Start Model Context Protocol (MCP) JSON-RPC compiler server on stdio |
| `mulk doctor` | Inspect host toolchain, C/LLVM compilers, GPU/NPU, and hardware interfaces |
| `mulk approve --lock / --check` | Lock or validate `Mulk.toml` zero-trust policies and `Mulk.lock` |
| `mulk verify <bin> --pub-key=...` | Verify signed `--release` artifact + provenance + SBOM |
| `mulk bundle <file.mlk> -o <tgz>` | Create air-gapped enterprise bundle tarball |
| `mulk keygen -o <prefix>` | Generate Ed25519 `.key` / `.pub` release signing keypair |
| `mulk quant <file.mlk> [--dtype=...]` | Quantize `Tensor` shapes (`int8`/`fp16`) and compute NPU footprint reduction |
| `mulk kernel <file.mlk> [--diag=json]` | Emit & verify GPU/NPU compute kernels (`MLIR`/`PTX`/`SPIR-V`) |
| `mulk db <diff\|migrate\|rollback\|verify\|pull\|seed>` | Snapshot column/index schema diff (`ALTER TABLE ADD COLUMN`), live `--db=` SQLite migrate/rollback/pull, `[DB01]`/`[DB02]` guardrails |
| `mulk web <openapi\|mcp\|a2a> <file.mlk>` | Static OpenAPI 3.1, MCP tool schemas & A2A Agent Card projections |
| `mulk serve <file.mlk> [--port=8080] [--host=0.0.0.0] [--workers=N] [--tls-cert=...] [--log=json] [--probe]` | Build & run/probe declared `mulk.web` HTTP/TLS 1.3 server (keep-alive, `/healthz`, `/readyz`, captures string and scalar/bool route `send` results into JSON replies) |
| `mulk docker <file.mlk\|dir> [-o dir] [--port=8080] [--cuda] [--compose] [--systemd]` | Generate multi-stage Ubuntu 24.04 `Dockerfile`, `.dockerignore`, `compose.yml` & hardened `systemd` unit |
| `mulk otel <file.mlk> [--service=...] [--endpoint=URL] [--diag=json]` | Emit and optionally export vendor-neutral OTLP/HTTP traces & metrics (`OTEL_EXPORTER_OTLP_ENDPOINT`) |
| `mulk probe [--diag=json]` | Probe host GPU/NPU, SocketCAN-FD, SWD/JTAG (`probe-rs`), and RTT channels |
| `mulk flash <file.mlk> [--target=...]` | Verify target WCET and flash bare-metal firmware (`--dry-run`, `--diag=json`). `[preview]`: refuses unlinked images; see [§5.4](#54-hardware-fieldbus-socketcan-fd--ethercat-wasm32-wasip3--edge-cli-tools) |
| `mulk monitor <file.mlk> [--ticks=N]` | Stream real-time fieldbus & RTT ticks (`--diag=json`) |
| `mulk play <file.mlk> [--diag=json]` | Compile & run in `wasm32-wasip3` sandbox (`MulkPlay`) |
| `mulk clean` | Remove `target/` and `.mulk-cache/` |
| `mulk uninstall [--dry-run]` | Cleanly remove `~/.mulk`, binaries, cache & shell `PATH` entries |

### 8.2 Compiler Diagnostic Codes (`E01xx` – `E07xx`) & Migration Guardrails (`DB01`–`DB02`)

| Code | Category | Meaning |
| :--- | :--- | :--- |
| `E0100` | Lexer | Unexpected character |
| `E0101` | Lexer | Unterminated (nested) block comment `/*` |
| `E0102` | Lexer | Unterminated multiline string literal |
| `E0103` | Lexer | Unknown string escape sequence |
| `E0104` | Lexer | Malformed base-N integer literal (`0x`, `0b`, `0o`) |
| `E0105` | Lexer | Single `&` (use `&&` for logical AND) |
| `E0200`–`E0210` | Parser | Grammar errors with multi-error recovery: top-level declaration (`E0200`), expected token (`E0201`/`E0202`), import symbol (`E0203`), `task` header (`E0204`), `allow` entry (`E0205`), bounded range `..<`/`..=` (`E0206`), member after `.` (`E0207`), enum variant after `.` (`E0208`), match pattern (`E0209`), field `limit` range (`E0210`) |
| `E0290` | Imports | Imported module not found. Fails closed for `std.*`/`mulk.*` and user modules; the message names the toolchain `std/` root |
| `E0301` | Ownership | Use after `take` move |
| `E0302` | Ownership | Invalid concurrent borrow (`read` conflicts with `edit` / `take`) |
| `E0303` | Ownership | Conflicting exclusive `edit` borrows |
| `E0304` | Ownership | Mutation or `edit` borrow on immutable `let` binding |
| `E0305`–`E0309` | Types & Scope | Undefined identifier (`E0305`), undefined function/method (`E0306`), arity mismatch (`E0307`), type mismatch (`E0308`), invalid record literal (`E0309`) |
| `E0310`–`E0311` | Units | SI dimensional mismatch (`Meters + Radians`, incompatible scales/powers) |
| `E0312` | AI / Tensor | Compile-time `Tensor<[M, N], T>` shape mismatch |
| `E0313` | Robotics | Spatial coordinate frame mismatch (`BodyFrame` vs `LidarFrame` / `JointSpace`) |
| `E0314` | Exhaustiveness | Non-exhaustive `match` on `enum` or missing `_` arm / unknown variant |
| `E0315` | Contracts | Static `requires` / `ensures` contract violation |
| `E0316` | Bounds | Static fixed-array or container index out of bounds |
| `E0317` | Schema | Invalid `mulk.schema` field `limit min..max` range |
| `E0318` | Traits | Unknown trait, missing trait method, parameter arity mismatch in `impl`, or a `where T: Trait` bound not satisfied at a call site |
| `E0319` | Errors | `or fail` error propagation used outside a `throws(...)` function |
| `E0320` | Control Flow | `break` or `continue` used outside a `for`/`while` loop |
| `E0401` | Real-Time | Heap allocation inside `memory: noHeap` / `every:` |
| `E0402` | Real-Time | Unbounded loop inside hard real-time task/function |
| `E0403` | Real-Time | Direct or mutual recursion inside hard real-time call graph |
| `E0404` | Real-Time | Blocking lock/sleep inside hard real-time task/function |
| `E0405` | Real-Time | Unbounded syscall inside hard real-time task/function |
| `E0406` | Real-Time | Statically detectable implicit abort / trap |
| `E0407` | Real-Time | Estimated `WCET_est` exceeds `every:` deadline budget, or an unannotated C FFI call (no `@wcet(ns: N)`) in a real-time call graph |
| `E0408` | Memory Policy | Unknown `memory:` policy header (expected `noHeap`, `arena`, or `heap`) |
| `E0501` | Security | Undeclared capability accessed or capability widening across call (`allow`) |
| `E0502`–`E0504` | Supply Chain | Dependency policy violation (`allow != []`, build scripts enabled, unsigned packages); `E0503` also reports a missing or out-of-date `Mulk.lock` and VEX-blocked packages |
| `E0510` | Information Flow | Unencrypted `secret` sent to an output sink, or branching/indexing/`match` on a `secret`; also a user module claiming a reserved `std.*`/`mulk.*` namespace, or `@declassifies` outside the toolchain `std/` root |
| `E0601`–`E0605` | `mulk.db` ORM | Invalid/dynamic SQL (`E0601`), missing `@tenantScoped` `OwnerScope` (`E0602`), `db.only(tables: [...])`/`dbReadOnly` capability breach (`E0603`), unknown projection column (`E0604`), N+1 implicit relation without `.join()` (`E0605`) |
| `E0701`–`E0702` | `mulk.web` Router | Duplicate route (`E0701`), unsafe mutating QUIC 0-RTT route missing `@idempotent` (`E0702`) |
| `DB01`–`DB02` | `mulk db verify` | `ADD COLUMN ... NOT NULL` missing `DEFAULT` (`DB01`), blocking non-concurrent `CREATE INDEX` (`DB02`); override only with `--allow-destructive` |
| `E9000` | Internal | Internal compiler error: the C backend rejected generated code. Always a compiler bug; report it with a minimal repro and never edit `.mulk-cache/*.c` |

---

## 9. `mulk.db` Compile-Time Relational ORM Guide (For Humans & AI Agents)

`mulk.db` unifies zero-GC C23 performance with compile-time relational safety—backed natively by embedded SQLite3 (`dlopen("libsqlite3")`), PostgreSQL Wire v3 binary protocol framing (`Parse`/`Bind`), Apache Arrow C Data Interface columnar batches, and a lock-free C11 `_Atomic` pool:

### 9.1 Defining Schemas, Relations & Multi-Tenancy

```mlk
// fragment: needs a `module` line, imports and a `Customer` table (see examples/04_enterprise/02_multi_tenant_orm_service.mlk)
@tenantScoped("orgId")
@outbox
table record Invoice {
    @key id: Uuid
    orgId: Uuid
    @foreign(Customer.id, onDelete: .restrict) customerId: Uuid
    @encrypted(.aead) apiToken: Text
    status: Text = "Pending"
    cents: i64 limit 1..1000000
    @version rev: u64 = 1
}

record InvoiceSummary {
    id: Uuid
    status: Text
    cents: i64
}
```

### 9.2 Querying with Capability Scoping, Fluent Builder & Parameterized SQL

```mlk
// fragment: uses the `Invoice`/`Customer`/`InvoiceSummary` declarations from §9.1
func runTenantBilling(conn: i64, org: Uuid, filterStatus: Text) -> i64
    memory: noHeap
    allow: [db.only(tables: ["invoice", "customer"]), fs, console]
{
    if let top = conn.scoped(to: org)
        .from(Invoice)
        .join(Customer)
        .select(InvoiceSummary)
        .whereIf(filterStatus != "", "status", filterStatus)
        .orderBy("cents DESC")
        .limit(5)
        .first()
    {
        send top.cents to console
    }
    return conn.scoped(to: org).from(Invoice).count()
}

// Explicit cross-tenant audit functions opt in visibly:
@systemAdmin
func adminCountAllInvoices(conn: i64) -> i64
    memory: noHeap
    allow: [db, fs]
{
    return conn.from(Invoice).count()
}
```

Parameterized SQL templates rewrite `\(var)` holes at compile time to `?1, ?2` prepared binds (`sqlite3_prepare_v2` + `sqlite3_bind_*`):

```mlk
// fragment: a statement inside a `test` block
assert(sql(db, "SELECT id, cents FROM invoice WHERE org_id = \(org)") >= 0)
```

### 9.3 Safe Migrations (`mulk db`) & AI Agent Quick-Fix Playbook

```bash
mulk db diff schema.mlk --name=init            # Generates migrations/0001_init.sql + snapshot JSON
mulk db verify schema.mlk                       # Checks [DB01]/[DB02] zero-downtime guardrails
mulk db migrate --db=app.db --diag=json         # Executes migrations on live SQLite & records SHA-256
mulk db pull --db=app.db --out=schema_pulled.mlk
mulk db rollback --steps=1 --db=app.db
```

| Compiler Error | Meaning & Automated AI Agent Fix |
| :--- | :--- |
| **`E0601`** | Dynamic string variable or malformed SQL passed to `sql`/`dbSql` -> switch to literal SQL with `\(var)` placeholders or known `table record` columns. |
| **`E0602`** | Missing tenant scope on `@tenantScoped(...)` table -> chain `.scoped(to: orgId)` or mark admin function `@systemAdmin`. |
| **`E0603`** | Accessing a table outside `db.only(tables: [...])` or mutating under `db.readOnly(...)` -> narrow/update `allow:` explicitly. |
| **`E0604`** | `.select(Summary)` contains a field absent from the queried table -> match summary fields to table columns. |
| **`E0605`** | Accessing related table fields on a fetched row without `.join(...)`/`.include(...)` (N+1 risk) -> add `.join(RelatedTable)`. |

### 9.4 Post-Quantum `MUID-256 PQ` (`std.id`) & Phantom Type Isolation

Mulk includes native zero-heap 256-bit **Post-Quantum Universal IDs** ([std/id/id.mlk](std/id/id.mlk) + [std/id/muid_rt.h](std/id/muid_rt.h)):
- **256-Bit Binary Layout:** `48b Unix ms` + `16b C11 _Atomic sequence` + `8b version` (`0x91` PQ random / `0x81` SHA-256 content) + `32b node hash` + `16b CRC-16-CCITT` + `136b Forward-Secure ChaCha20 CSPRNG` (`128-bit` PQ Grover security; >`85-bit` BHT quantum collision resistance per nanosecond across swarms).
- **Lexicographic Crockford Base32:** Rendered as `<prefix>_<52 chars>` (`robot_node_06H4...`) for exact SQL B-tree timestamp sorting and automatic typo rejection (`muidIsValid`, `check(..., Muid)`).
- **Phantom Entity Safety (`Muid<Record>`):** Passing `Muid<Invoice>` where `Muid<Customer>` is expected is a compile-time error (`[E0308]`), and `@foreign` verifies matching phantom target tables (`[E0601]`).
- **Content-Addressed & Blinded Public IDs:** `muidFrom(ns, payload)` computes deterministic 256-bit SHA-256 v8 MUIDs (`cid_...`), `muidMask(id, secret key)` / `muidUnmask(...)` hide fleet timestamps at public endpoints, and `muidNewUuidV7()` generates RFC 9562 128-bit UUIDv7 (`MUID-128s`) for Postgres `UUID` columns.

Runnable end-to-end references: [orm_fullstack_app.mlk](examples/orm_fullstack_app.mlk), [edge_robot_sqlite_sync.mlk](examples/edge_robot_sqlite_sync.mlk), [multi_tenant_saas_ledger.mlk](examples/multi_tenant_saas_ledger.mlk), [muid_pq_identity.mlk](examples/muid_pq_identity.mlk), [db_orm_test.mlk](tests/db_orm_test.mlk), and [id_muid_test.mlk](tests/id_muid_test.mlk).

---

## 10. Domain Architecture Guides: Web Framework, Databases, Queues/BullMQ, IoT, AI, Infra & Cloud

All seven platform blueprints live under [examples/05_domains/](examples/05_domains/) and can be verified together via:

```bash
mulk test examples/05_domains
```

| Domain | Stdlib Modules | Core Guarantees & Features | Blueprint & Showcase Links |
| :--- | :--- | :--- | :--- |
| **1. Mulk Web Framework** | `mulk.web`, `std.net.http`, `std.net.auth`, `std.net.websearch` | Zero-heap HTTP scratch arena (`webArenaReset`/`webArenaAlloc`), HTTP/1.1 smuggling shield (`400`), HTTP/2 HPACK bomb bounds (`431`), deny-by-default CORS, automatic 7-header security suite, `route` / `durable endpoint`, RFC 6455 WebSocket, SSE (`Last-Event-ID` replay), MOQT, TLS 1.3 ALPN & SCITT provenance receipts | [01_mulk_web_framework.mlk](examples/05_domains/01_mulk_web_framework.mlk), [ws_sse_realtime_stream.mlk](examples/ws_sse_realtime_stream.mlk), [orm_web_fullstack.mlk](examples/orm_web_fullstack.mlk), [ws_sse_test.mlk](tests/ws_sse_test.mlk) |
| **2. Databases (SQL, NoSQL & Vector)** | `mulk.db`, `std.data.sqlite`, `std.data.postgres`, `std.data.mongo`, `std.data.dynamo`, `std.db.vector` | Embedded `libsqlite3` (`SAVEPOINT`, FK `RESTRICT`, `@version` optimistic locks, `@encrypted(.aead)`), PG Wire v3 binary protocol, MongoDB `OP_MSG` + BSON CRUD, DynamoDB PK/SK + conditional writes, native VectorDB cosine/L2/dot + metadata filtering + Int8 quantization | [02_databases_sql_nosql_vector.mlk](examples/05_domains/02_databases_sql_nosql_vector.mlk), [orm_fullstack_app.mlk](examples/orm_fullstack_app.mlk), [nosql_vector_hybrid_app/](examples/nosql_vector_hybrid_app/README.md), [nosql_vector_db_test.mlk](tests/nosql_vector_db_test.mlk) |
| **3. Queues, BullMQ & Event Streams** | `std.data.bullmq`, `std.data.redis`, `std.data.drivers`, `mulk.db` (`@outbox`) | Zero-heap BullMQ priority job lifecycle (`queueOpen`, `queueAdd`, `queueTakeNext`, `queueComplete`, `queueFail` retry/DLQ) backed by Redis/Valkey RESP3, Kafka/ADBC/PG3 stream drivers (`emitDataPipeline`), and SQLite transactional `@outbox` event relay | [03_queues_bullmq_and_streams.mlk](examples/05_domains/03_queues_bullmq_and_streams.mlk), [commerce_order_hub.mlk](examples/commerce_order_hub.mlk), [ai_gateway_rag_service/](examples/ai_gateway_rag_service/README.md) |
| **4. IoT & Edge Telemetry** | `std.data.drivers` (MQTT 5), `std.net.quic`, `mulk.schema`, `std.crypto.aead` | MQTT 5 QoS publish headers, POSIX non-blocking UDP/QUIC datagram transport (`udpBindLocal`/`udpSendLocal`/`udpRecvLocal`), zero-heap `mulk.schema` sensor range validation (`limit`), and ChaCha20-Poly1305 `Sealed<T>` encryption for wireless links | [04_iot_mqtt_quic_edge.mlk](examples/05_domains/04_iot_mqtt_quic_edge.mlk), [iot_mesh_gateway.mlk](examples/iot_mesh_gateway.mlk), [telemetry_quic.mlk](examples/telemetry_quic.mlk) |
| **5. AI, Tensors, RAG & Agents** | `std.tensor`, `std.fmt.columnar`, `std.db.vector`, `std.net.agent`, `on: npu0` | Compile-time `Tensor<[R, C], f16>` matrix multiplication (`[E0312]`), IEEE-754 <-> `bf16`, `int8`/`int4` quantized dot products, HuggingFace Safetensors dot (`stPackF32Weights4Hex`/`stDotF32Hex`), Apache Arrow IPC batches, filtered VectorDB RAG search, and structured Agent tool dispatch | [05_ai_npu_rag_and_agents.mlk](examples/05_domains/05_ai_npu_rag_and_agents.mlk), [edge_npu_inference.mlk](examples/edge_npu_inference.mlk), [ai_gateway_rag_service/](examples/ai_gateway_rag_service/README.md) |
| **6. Systems Infrastructure** | `std.net.reactor`, `std.robot.supervisor`, `std.sync`, `std.time.clock`, `std.core.env`, `std.fmt.text` | Adaptive OS reactor (`kqueue` on macOS, `epoll` on Linux), POSIX fault-isolated child worker supervision (`superviseIsolatedWorker`), lock-free C11 `_Atomic` SPSC ring buffers (`ringOpen`/`ringPush`/`ringPop`), high-resolution `monotonicNs()` timing, and `.env`/TOML configuration parsing | [06_infra_reactor_supervisor_env.mlk](examples/05_domains/06_infra_reactor_supervisor_env.mlk), [robot_supervisor.mlk](examples/robot_supervisor.mlk), [formats_polyglot_pipeline.mlk](examples/formats_polyglot_pipeline.mlk) |
| **7. Cloud Native & Post-Quantum** | `std.data.dynamo`, `std.net.http`, `std.id`, `std.net.auth`, `std.crypto.pq`, `mulk.schema` | DynamoDB PK/SK conditional optimistic writes + Streams + deterministic AWS SigV4 (`dynamoSignSigV4`), `io_uring` HTTP/3 (`submitHttp3Get`), OpenAPI 3.1 contract emission, `MUID-256 PQ` blinded external IDs (`muidMask`/`muidUnmask`), HS256 JWT bearer auth, and PQ AEAD packet sealing | [07_cloud_sigv4_http3_pq.mlk](examples/05_domains/07_cloud_sigv4_http3_pq.mlk), [alpha5_cloud_data_pq.mlk](examples/alpha5_cloud_data_pq.mlk), [fintech_payment_clearing/](examples/fintech_payment_clearing/README.md) |

### Quick Patterns Across the 7 Domains

- **Web (`mulk.web`) & Real-Time Streaming:** Declare HTTP/MCP/A2A endpoints declaratively with `route GET "/..."` or `durable endpoint POST "/..."`, validate untrusted requests with `webValidateHttp1` / `webCheckHttp2Headers`, and stream live telemetry over RFC 6455 WebSocket (`webWsChannelOpen`) or SSE (`webSseStreamOpen` + `webSsePollSince`).
- **Databases & Queues (`mulk.db`, `std.data.*`):** Keep tenant data isolated with `@tenantScoped("orgId")` + `db.only(tables: [...])`, use `@outbox` (`dbOutboxPush`) paired with Redis/Valkey (`redisConnect`) + BullMQ priority workers (`queueOpen`/`queueAdd`/`queueTakeNext`/`queueComplete`/`queueFail`) for reliable async retries and dead-letter handling.
- **IoT, Infra, AI & Cloud:** Validate inbound JSON/Form/Wire/Env payloads with zero-heap `mulk.schema` (`limit`, `ensure`), seal radio/telemetry packets with ChaCha20-Poly1305 (`encrypt`/`decrypt` `Sealed<T>`), run quantized NPU/RAG scoring (`std.tensor`, `std.fmt.columnar`, `std.db.vector`), supervise workers (`std.robot.supervisor`) on `kqueue`/`epoll` (`std.net.reactor`), and authenticate cloud storage/APIs with AWS SigV4 (`dynamoSignSigV4`), `MUID-256 PQ`, and HS256 JWT.
