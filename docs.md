# Mulk (`mulk` / `mulkc`) Zero-to-Hero Guide for Humans, AI Agents & Enterprise Standards (`0.1.0-alpha.6` · Edition `2027` preview)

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
11. [Third-Party Integration Services: Deep Audit, Gaps & Native Support Roadmap](#11-third-party-integration-services-deep-audit-gaps--native-support-roadmap)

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
| **Automotive, Medical & Industrial Safety Teams** | Manual unit-conversion errors, MISRA rule subsets without language enforcement, firmware audit fatigue | Native SI dimensional units (`[E0310]`), `requires:`/`ensures:` contracts (compile-time known values only, see [§4.3](#43-staticarenan-bounds-checking-e0316--contracts-e0315)), no recursion/heap in RT (`[E0401]`–`[E0407]`), `mulk flash` & `mulk monitor` |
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
| **Medical & Critical Control Devices** | 1 kHz infusion pump dosing & rate safety interlocks | `requires:` / `ensures:` contracts (`[E0315]`, compile-time known values only), `limit` range bounds, zero dynamic allocation | [medical_infusion_pump.mlk](examples/medical_infusion_pump.mlk) |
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
| Code, in a pull request | The full suite on Linux x86_64, split into parallel jobs (below), plus a quick suite on macOS. The Docker job runs too when Docker or CI files changed | Not yet measured on GitHub |
| Merge to `master` | Nothing extra: the PR already tested the same code, provided the ruleset's "require branches to be up to date" is on. The nightly run catches anything that slips through. Merging or closing a PR cancels its unfinished run | 0 min |
| Nightly on `master` (skipped if `master` has not changed), or a manual run | The full suite on Linux x86_64, Linux arm64 and macOS, plus the Docker job | Not yet measured on GitHub |
| Release tag `v*` | Builds and packages only. It needs a green nightly or manual full run on the tagged commit first (Actions, Mulk Deep CI, Run workflow) | About 15 min |

* **Required to merge:** `static-analysis`, `verify (ubuntu-24.04)`, the PR title check and the branch-and-commit policy.
* **A newer push to the same pull request cancels the older run,** and so does merging or closing it. Every job has a time limit, and each Linux test step stops after 10 minutes and lists the processes still running, so a hang names its cause.
* **When a test job fails,** its logs are attached to the run as `ci-logs-*` for 7 days.
* **Real-time jitter limits** (`pr75`) are strict (25 µs) on real machines. On shared CI runners, where the VM gives no timing guarantee, the test only catches a broken loop. Set `MULK_RT_STRICT=1` to keep the strict limit on a dedicated runner.
* **Benchmarks do not run on push.** Start them by hand (Actions, Cross-OS Benchmarks). Numbers from shared CI runners are for trends only; README numbers come from an idle machine.
* **Before pushing,** run `bash scripts/pre-push-check.sh` (the Git hook does this). Before a compiler or runtime PR, also run `bash scripts/ci-deep.sh --ci`.

On Linux the full suite runs as parallel jobs. `build` compiles once and hands its binaries to the `test` jobs; `verify (ubuntu-24.04)` passes only when all of them pass. Each part is a command you can run yourself:

| Job | Command | What it runs |
| :--- | :--- | :--- |
| `build` | `bash scripts/ci-shard.sh build` | Release binaries, test binaries and the stage-2 compiler. Run this first |
| `unit` | `bash scripts/ci-shard.sh unit` | Crate unit tests, debug and release |
| `test (…, fast)` | `bash scripts/ci-shard.sh fast` | Every `dod_v01` and `architect_probes` test not listed as slow |
| `test (…, selfhost)` | `bash scripts/ci-shard.sh selfhost` | `mulk selfhost` once, then the tests that read its report |
| `test (…, stage2)` | `bash scripts/ci-shard.sh stage2` | Tests that compile the whole stage-2 compiler |
| `test (…, checks)` | `bash scripts/ci-shard.sh checks` | `ci-deep.sh` phases 3–6, labs, formatting, docs and links |
| `test (…, backends)` | `bash scripts/ci-shard.sh backends` | `ci-deep.sh` phases 7–9: sanitizers, emitters, packaging |

A new test runs in `fast` by default. If it takes more than about 15 seconds, add it to a slow list at the top of `scripts/ci-shard.sh`. To run only some phases of the gate, use `bash scripts/ci-deep.sh --ci --phases=7,8`.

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
    hits.add(sum)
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
* **`0.1.0-alpha.6` Clean Syntax & Ergonomics (`pr100`, `pr101`):**
  * **Value-returning `if/else` expressions:** `let label = if ok { "pass" } else if warn { "warn" } else { "fail" }` works across Stage-0 and Stage-2 (C23, LLVM, Wasm, LSP, DAP) with `[E0308]` branch/condition checking and `[E0510]` secret condition rejection.
  * **First-class `toJson(val) -> str` & `TextBuf` helpers:** `toJson(v)` serializes records, enums, `Option<T>`, `TextBuf`, `List<T>`, and primitives using dynamic TLS buffers (`[E0510]` secret taint enforced). `TextBuf` adds `addBool`, `addF64`, `addJsonStr`, and `toStrOwned() -> str` (TLS-pooled safe owned copy past `always { tb.free() }`).
  * **Ownership, SQLite Cursor & Scalar Conversions:** Diverging (`return`/`break`/`continue`) `if` branches and returning loop exits cleanly relax false `[E0301]` reports; `std.data.sqlite` exposes parameterized `SELECT` cursors (`sqlitePrepare`, `sqliteBind*`, `sqliteStep`, `sqliteCol*`, `sqliteReset`, `sqliteFinalize`, `sqliteChanges`, `sqliteLastError`) with dynamic multi-column string buffers; `std.core` adds UB-safe zero-heap `i64ToF64` / `f64ToI64`.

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

### 4.3 `StaticArena<N>`, Bounds Checking (`[E0316]`) & Contracts (`[E0315]`)

* **`StaticArena<N>`:** Deterministic zero-`malloc` bump allocator allowed inside `memory: noHeap` and `every:` hard real-time tasks:
  ```mlk
  let arena: StaticArena<512> = staticArena(512)
  let slotOffset = arena.alloc(128)
  let bytesFree = arena.remaining() // 384
  arena.reset()
  ```
* **Static Fixed-Array Bounds (`[E0316]`):** Indexing fixed local arrays or arenas with out-of-bounds integer constants (e.g., `arr[5]` on a 3-element array, or negative indices) fails at compile time.
* **Contracts (`requires` / `ensures`, `[E0315]`):** The compiler rejects a contract it can show is broken: a false constant condition (`requires: 5 < 2`), a call with a known bad argument (`validatePort(-5)` when `requires: p > 0`), or a `return` with a known bad value (`return -1` when `ensures: result >= 0`).
  > **Not enforced yet (`P0-32`):** if a contract depends on a value known only at run time, it is neither proved nor checked, and `mulk check` gives no warning. Misspelled names inside a contract are accepted too. Until this is fixed, also guard such values in the function body, with an `if` and an error or a safe return value. Do not rely on contracts alone in safety-critical code. The fix plan is in [feedback.md](feedback.md), "Open now".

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
    msg.addStr("firmware-v2")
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

> **Maturity note (static audit — see [§11](#11-third-party-integration-services-deep-audit-gaps--native-support-roadmap)):** This section mixes components of very different maturity. Real implementations exist for the embedded SQLite driver (`dlopen("libsqlite3")`), basic PostgreSQL wire startup and simple queries, and RESP3 Redis TCP access. However: Redis commands are narrowly limited and silently fall back to an in-process KV store when a server is unreachable; Redis TLS verification is off by default; PostgreSQL prepared statements, versioned updates, count/find, result hydration, and migrations are incomplete/stubbed; BullMQ jobs live in an in-process queue and only mirror keys to Redis; and `std.data.drivers` (Kafka/ADBC/MQTT5/PG3) helpers are arithmetic simulations, not network clients. Treat the examples below as local integration harnesses, not production-ready deployment recipes.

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

> **Maturity note (static audit — see [§11](#11-third-party-integration-services-deep-audit-gaps--native-support-roadmap)):** WebSocket frame/handshake codecs and loopback transport, and SSE formatting/ring-buffer replay, are real but narrow. The always-on server (`mulk_web_serve_live`) is primarily an HTTP/1.1 server with limited experimental HTTP/2 handling; it has no QUIC/HTTP/3 server, no TLS WebSocket path in the live loop, no long-lived WebSocket routing/broadcast, and no long-lived SSE push loop (`webSseServeOnce` sends a snapshot then closes). The "Multi-Version HTTP Engine" helpers provide wire encodings, negotiation/data structures, and bounded server paths, not complete RFC 9113/9114/9204 stacks. SCITT receipts, RFC 9421 verification, MOQT publish, durable steps, and actors in `std/web/web_rt.h` are deterministic in-memory/string helpers, not interoperable protocol or durable-execution implementations. The live server also lacks streaming request bodies, multipart, cookies/sessions/CSRF, static files, compression, redirects, middleware, per-request rate limiting, and built-in auth integration; see §11.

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

> **Maturity note (static audit — see [§11](#11-third-party-integration-services-deep-audit-gaps--native-support-roadmap)):** MongoDB `OP_MSG`/BSON over TCP/TLS is real but constrained: fixed connection/document limits, JSON documents (768B), a single-key/value `findOne` filter, index metadata only (not real index management), `mongodb+srv` does not perform DNS SRV discovery, and TLS peer verification defaults to off unless `verify=full` is set. DynamoDB operations, streams, and the `endpoint` field are an in-process simulation—no HTTP requests are sent, and `dynamoSignSigV4` only computes a fixed-input SigV4 digest. VectorDB supports up to 4096 dimensions and `"MVEC2"` snapshots (not 64D/`"MVEC1"`); `vecQuantizeI8` is a checksum helper, not quantized storage/search; HNSW construction/recall is experimental with brute-force fallback; metadata filtering is substring-based; snapshots are raw non-atomic files without checksums or locking.

Mulk provides first-class zero-heap NoSQL document/partition stores and embedded multi-dimensional VectorDB search ([nosql_rt.h](std/data/nosql_rt.h), [vector_rt.h](std/db/vector_rt.h)):

* **MongoDB (`std.data.mongo`):** Binary BSON + `OP_MSG` (`2013`) wire protocol encoder/validator (`mongoEncodeOpMsgHex`, `mongoVerifyOpMsgHex`), collection CRUD (`mongoConnect`, `mongoInsertOne`, `mongoFindOne`, `mongoUpdateOne`, `mongoDeleteOne`, `mongoCreateIndex`), `_id` deduplication (`-2`), JSON attribute filters, and `Muid<T>` primary keys. Supports `memory://` or local fallback when no URI is supplied; see §11 for protocol/security limits.
* **DynamoDB (`std.data.dynamo`, local-only simulation):** In-process composite Partition+Sort key (`PK` + `begins_with(SK)`) store (`dynamoOpen`, `dynamoPutIfAbsent`, `dynamoUpdateConditional`, `dynamoQueryPkPrefix`, `dynamoGetItem`, `dynamoDeleteItem`), `attribute_not_exists` (`-2`) guards, local Change Streams (`dynamoStreamPoll`), and a fixed-input SigV4 digest helper (`dynamoSignSigV4`). No HTTP request is made and `endpoint` is ignored; this is not a DynamoDB client.
* **Native VectorDB (`std.db.vector`, prototype):** Up to 4096 dimensions with Cosine, L2 Euclidean, and Dot metrics (`vecOpen`, `vecUpsert`, `vecUpsert4`, `vecSearch`, `vecBestId`, `vecBestScore`), simple metadata substring pre-filtering (`tenant`, `category`), scalar/NEON/AVX2/SSE2 dot kernels, experimental HNSW construction with brute-force fallback, checksum-only `vecQuantizeI8` (no Int8 storage/search), Qdrant-style JSON formatting (`vecHttpSearchJson`), and raw `"MVEC2"` binary snapshots (`vecSaveSnapshot`, `vecLoadSnapshot`).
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
| `mulk doc <path...> [-o out.md] [--json] [--html] [--preview] [--check] [--test]` | Generate Markdown/JSON/HTML API docs from `//!` & `///` doc comments, serve live HTML preview (`--preview`), enforce doc coverage (`--check`), or type-check every `# Example` block (`--test`) |
| `mulk md <render\|check\|preview> <file.md>` / `mulk preview` | Native `.md` to XSS-safe HTML5 rendering, relative link & ```` ```mulk ```` snippet checking, and live SSE auto-reload preview |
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
| `E0315` | Contracts | `requires` / `ensures` contract shown to be false at compile time |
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

> **Maturity note (static audit — see [§11](#11-third-party-integration-services-deep-audit-gaps--native-support-roadmap)):** Compile-time schema/tenant/foreign-key/route checks and SQLite prepared-statement lowering are implemented. The broader runtime picture in this guide is only partially implemented: PostgreSQL prepared queries, versioned updates, `count`/`find_val`, result hydration, and pool health are stubs or constrained; `mulk db migrate`/`rollback` shells out to the external `sqlite3` CLI and does not support PostgreSQL; Apache Arrow helpers are 4-element demo structs rather than the Arrow C Data Interface; `@encrypted(.aead)` is taint-checked at compile time but is not lowered into automatic column encryption/decryption; `@outbox` has no broker relay/worker and its runtime insert also touches the legacy KV path. `dbTransaction` emits `BEGIN`/`COMMIT` but does not automatically emit `ROLLBACK` on error. `MUID-256` and `@version`/PG statements should not be assumed production-ready without the gaps in §11 closed.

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

> **Maturity note (static audit — see [§11](#11-third-party-integration-services-deep-audit-gaps--native-support-roadmap)):** The table below describes intended domain capabilities, not verified production readiness. Overstated items include full HTTP/2/3/ALPN/0-RTT/SCITT/RFC 9421/MOQT/durable execution/actors (simulated or partial helpers), DynamoDB/Kafka/ADBC/MQTT/PG3 drivers (local simulations or partial facades), BullMQ (local queue with Redis mirror), VectorDB Int8 quantization (checksum-only) and HNSW maturity, PostgreSQL prepared statements, Arrow, and `@encrypted`/`@outbox` automation. OpenAPI emission is static route-derived JSON without runtime request/response validation. Use §11 as the authoritative gap register and roadmap.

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

---

## 11. Third-Party Integration Services: Deep Audit, Gaps & Native Support Roadmap

> **Audit scope:** Static review of the committed `std/`, `compiler/`, `stage0/cli/`, `tests/`, and CI configuration as of this document revision. No live external service, broker, database server, or cloud account was exercised. Uncommitted local changes, `experiments/`, and in-progress examples are intentionally out of scope. This is a review draft for prioritization; re-verify findings against live conformance tests before making release claims.

**Status labels used in this section:**

- `production-ready` — complete for the documented scope, with real protocol/service behavior and no known correctness or security blocker in this audit. **No third-party external service integration in this audit qualifies end-to-end today**; some building blocks (e.g., SQLite statement execution, RFC 6455 framing) are real but lack the surrounding production controls.
- `partial` — real implementation exists, but important methods, safety controls, or end-to-end workflow pieces are missing.
- `prototype` — functional codec/algorithm/helper exists, but behavior, durability, scale, or protocol conformance is experimental or limited.
- `local-only simulation` — API behaves deterministically against in-process state; it does not talk to the named external service (or only computes a local digest/frame).
- `missing` — no std/CLI/runtime implementation was found; only examples, comments, or roadmap claims exist.

**Bottom line:** Mulk has several genuinely useful low-level building blocks—embedded SQLite via `dlopen("libsqlite3")`, an HTTP/1.1 + TLS client, a bounded HTTP/1.1 live server, RFC 6455/SSE codecs, HMAC/RSA/ECDSA JWT verification helpers, RESP3 TCP access, and POSIX networking. However, many advertised "production" integrations are partial facades, experimental in-process simulations, or missing entirely. The main risks for teams building real products are: (1) silent local fallbacks or simulations being mistaken for live backends; (2) PostgreSQL/ORM/migrations gaps blocking serious full-stack apps; (3) BullMQ/DynamoDB/Kafka/HTTP2/HTTP3/SCITT/RFC 9421/MOQT/durable-execution claims exceeding implementation; (4) missing auth, sessions, CSRF, password hashing, OAuth2/OIDC flows, object storage, messaging, email, payments, and registry infrastructure; and (5) no live-service integration or conformance test suite.

### 11.1 Status at a Glance

| Integration area | Primary code | Status | Audited reality |
| :--- | :--- | :--- | :--- |
| Embedded SQLite driver | `std/data/sqlite_rt.h`, `std/db/sqlite_driver_rt.h` | `partial` | Real `libsqlite3` via `dlopen`, prepared statements, binds, transactions, savepoints, FKs/CHECK; fixed 16 connections/32 statements, no advanced pool/health controls, legacy KV-mapped SQL API is simplistic. |
| ORM compile-time checks & lowering | `compiler/sema_rt_db.mlk`, `compiler/backends/c_lower.mlk`, `c_types.mlk` | `partial` | `@tenantScoped`/`@foreign`, route conflict/0-RTT, fluent ORM permission/projection/N+1 checks, parameter bind lowering, tenant filters implemented. `dbTransaction` lacks automatic `ROLLBACK` on error; PG migration/lowering gaps; no auto AEAD column encryption. |
| PostgreSQL | `std/data/pg_rt.h`, `std/db/db_rt.h` | `partial` | Real TCP/TLS startup + SCRAM-SHA-256 and simple query protocol. Prepared query returns `-1`; versioned update returns `expected_rev+1` without SQL; `find_val`/`count` stubs; fixed tiny row/column/cell caps; single overwritten result hydration; pgvector uses string interpolation. |
| Migrations CLI | `stage0/cli/src/db_cli.rs` | `partial` | `diff`/`verify` guardrails and SHA-256 migration tracking exist. `migrate`/`rollback` only execute SQLite via the external `sqlite3` binary; no PostgreSQL/live-server migrations; `pull`/`seed` limited. |
| MongoDB | `std/data/nosql_rt.h` | `partial` | Real `OP_MSG` (`2013`) + BSON over TCP/TLS. Defaults to peer verification off unless `verify=full`; `mongodb+srv` does not resolve SRV records; fixed caps (8 conns, 128 docs/conn, 768B JSON docs); simple single-filter `findOne`; `createIndex` stores metadata only; local fallback when `memory://`/no URI. |
| DynamoDB | `std/data/nosql_rt.h` | `local-only simulation` | In-process PK/SK tables, conditional operations, stream ring; `endpoint` is stored but unused; no HTTP transport; `dynamoSignSigV4` is a fixed-input digest helper, not a request signer/sender. |
| Redis / Valkey | `std/data/redis_rt.h` | `partial` | Real RESP3 over TCP with PING; optional TLS but verification off by default; automatic local KV fallback when unreachable; caps 8 conns/128 KV/16 lists × 64 items × 256B; no AUTH/ACL, pub/sub, MULTI, streams, cluster, pipelining. |
| BullMQ | `std/data/bullmq_rt.h` | `local-only simulation` | Jobs live in 4 in-process queues (64 jobs, 48B name, 192B payload); Redis only receives mirrored keys/lists. No distributed fetch/ack/worker model, locks, delayed/repeat jobs, stalled recovery, events, or schedulers; fails to serve a real BullMQ worker. |
| Kafka / ADBC / MQTT5 / PG3 stream drivers | `std/data/drivers.mlk`, `std/data/data_rt.h` | `local-only simulation` | Arithmetic/frame-digest helpers only (`mulk_adbc_batch_sum`, `mulk_kafka_produce`, `mulk_mqtt5_publish`, `mulk_pg3_query_digest`); no sockets, brokers, Arrow, or wire protocols. |
| VectorDB | `std/db/vector_rt.h`, `std/db/vector.mlk` | `prototype` | In-process cosine/L2/dot kernels, up to 4096D, simple substring metadata filter, bounded HNSW with brute-force fallback, checksum-only "Int8 quantization", raw non-atomic `MVEC2` snapshots, no locking; no real quantized search or durable index guarantees. |
| HTTP/HTTPS client | `std/net/http_client_rt.h`, `std/net/http.mlk` | `partial` | Real HTTP/1.1 over POSIX/TLS 1.3 (OpenSSL dlopen or SecureTransport fallback); chunked decoding; 64 MiB response cap and SSE streaming API. `Connection: close` only, no pool, redirects, cookies, proxy, compression, retries, or request streaming; limited loopback helpers. |
| Live web framework server | `std/web/web_rt.h`, `std/web/web.mlk` | `partial` | Real threaded/event HTTP/1.1 server, route matching, CORS deny-by-default, 7 security headers, JSON access logs, TLS via env cert/key, request validation/smuggling defenses, `/health`/`/ready`. Experimental/limited HTTP/2; no HTTP/3, streaming request bodies, multipart, cookies/sessions/CSRF, static files, compression, middleware, per-request rate limits, auth integration, or OpenAPI runtime validation. |
| HTTP/2, HTTP/3, ALPN | `std/web/web_rt.h`, `std/web/http_multi_rt.h`, `std/net/http3_uring_rt.h` | `prototype` / simulated | Header/frame encode-decode helpers, QPACK-ish hex codec, minimal prior-knowledge/h2c upgrade paths, `Alt-Svc` emission; no full multiplexed stack/flow control; `submitHttp3Get` is simulated (returns 200/400 from path check, no network/io_uring QUIC). |
| WebSocket & SSE | `std/web/ws_sse_rt.h`, `std/web/web_rt.h` | `partial` | RFC 6455 handshake/frame codec, masking, close/ping/pong, loopback channels; SSE formatting + `Last-Event-ID` ring replay. Live server WS is bounded to non-TLS single-message echo per connection; no subprotocols/permessage-deflate/broadcast/persistent subscriptions; SSE live helper sends snapshot then closes, no long-lived push loop. |
| Web protocol/durability helpers | `std/web/web_rt.h` | `local-only simulation` | `webScittReceipt` = SHA-256 digest string; `webVerifyAgentRfc9421` = HMAC over `method:path`, not RFC 9421; `webMoqPublish` = formatted string in response slots; `webDurableStep` = 32-slot static in-process array; `webActorSend` = 32-slot in-memory table; `webTls13Handshake` is simulated. |
| TLS & socket/reaction foundation | `std/net/tls_rt.h`, `socket.mlk`, `reactor_rt.h` | `partial` | Real TLS via OpenSSL dlopen/SecureTransport fallback (TLS 1.3 min; TLS 1.2 only via opt-in env; SecureTransport lacks TLS 1.3 and fails closed unless opt-in), HTTP/HTTPS client support, real OS-adaptive reactor (`kqueue`/`epoll`/IOCP/poll; io_uring ABI path). Pool verified TLS not uniform across integrations (Redis defaults off); reactor helpers not a full async runtime. |
| JWT / JWKS / OIDC verification | `std/net/auth.mlk`, `std/net/jwks_rt.h` | `partial` | HS256 sign/verify constant-time HMAC; RS256/ES256 verification (inline JWK and JWKS by URL, `kid`/`alg`/`kty` matching, claim checks on asymmetric path only). HS256 bearer verification checks signature only; no key rotation/cache TTL policy, revocation/introspection, refresh, or OAuth2/OIDC authorization flows. |
| Full identity stack | none found | `missing` | Password hashing (Argon2/bcrypt/scrypt/PBKDF2), sessions/cookies/CSRF, OAuth2/OIDC auth-code+PKCE, refresh/revocation/introspection, RBAC/ABAC, API keys, TOTP/WebAuthn, SAML/SCIM, mTLS auth, JWE, EdDSA/PS256. |
| Observability (OTel) | `std/net/otel.mlk`, `std/net/otel_rt.h` | `prototype` | OTLP/HTTP JSON POST helpers for one fixed span shape and three fixed metrics, 2500ms timeout. No batching/queue/retry/sampling, no logs, no W3C trace-context propagation, no gRPC/protobuf, no span events/links. |
| Web search | `std/net/websearch.mlk`, `std/net/websearch_rt.h` | `prototype` | HTTP/HTTPS fetch (POSIX for HTTP, `dlopen` libcurl for HTTPS), basic title/text/link extraction, RFC 9309-style robots matching, bounded in-memory BM25 index (topK ≤16, fixed buffers, no persistence/distributed search). Not a production crawler/search service. |
| QUIC / UDP telemetry | `std/net/quic.mlk`, `std/net/quic_rt.h` | `prototype` | XOR "packet" helper + POSIX UDP loopback bind/send/recv helpers only; no QUIC framing, TLS handshake, streams, flow/congestion control, or interop. |
| Cloud / messaging / SaaS integrations | none found | `missing` | No S3/object storage, SMTP/email, payments/webhooks, AMQP/RabbitMQ, NATS, SQS/SNS, real Kafka, gRPC, GraphQL, Elasticsearch/OpenSearch/Meilisearch adapters. |
| Package registry & CLI tooling | `stage0/cli/src/alpha6.rs`, `web_cli.rs`, `stage0/sema/src/manifest.rs` | `partial` | `Mulk.toml`/`Mulk.lock` policy digest, local registry (`MULK_REGISTRY_DIR` tar+sha256+optional Ed25519) unpack, lock rewrite; no hosted MulkHub, no transitive dependency resolution or semver solver, no publish workflow, arbitrary spec can fall back to built-in unsigned `1.0.0` metadata. `mulk web openapi/mcp/a2a` emits minimal static route JSON; `mulk serve` execs cached binary; `mulk mcp` offers stdio/HTTP+SSE JSON-RPC with fixed tools. |
| Integration test coverage | `tests/*.mlk`, `.github/workflows/ci.yml`, `scripts/` | `partial` | Tests use `:memory:`, loopback, `local://mongodb`, `local://dynamodb`, offline Redis fallback; no live Postgres/Mongo/Redis/Kafka/cloud services in CI. Network TLS checks gated behind `MULK_NET_TESTS=1`. |

### 11.2 Data, ORM & Persistence

#### 11.2.1 SQLite, ORM, Migrations, Encryption & Outbox

- **Completed / real:** Embedded SQLite (`libsqlite3` via `dlopen`) with `sqlite3_prepare_v2`, persistent statements, typed binds (text/i64/f64/null), step/column reads, transactions and savepoints, FK/CHECK behavior; compile-time schema checks (`E0601`–`E0605`, `E0701`–`E0702`); compile-time SQL template lowering to `?1, ?2` binds; tenant filtering on fluent chains; `mulk db diff/verify` guardrails (`DB01` destructive DDL, `DB02` non-concurrent `CREATE INDEX`); SHA-256 migration recording.
- **Partial / defective:**
  - `mulk db migrate`/`rollback` require an external `sqlite3` CLI binary and do not apply migrations to PostgreSQL/other servers.
  - `dbTransaction` lowering emits `BEGIN`/`COMMIT` but no guaranteed `ROLLBACK` on error paths, risking partial commits.
  - The legacy `sqlite_rt.h` API translates a narrow subset of SQL onto the `_mulk_kv` table with a simplistic parser; it is not a general SQL engine or compatible with arbitrary SQLite databases.
  - `@version` runtime checks only a legacy SQLite `_mulk_kv` amount-column path (`mulk_sqlite_update_versioned`); the PostgreSQL branch is effectively a no-op returning `expected_rev+1`.
  - `@encrypted(.aead)` is compile-time taint tracking (`sema_flow.mlk`/`sema.mlk`), but column reads/writes are not automatically encrypted/decrypted; only explicit `dbSealEncryptedCol`/`dbVerifyEncryptedCol` wrappers around ChaCha20 sealing exist.
  - `@outbox` generates DDL and an insert helper, but `mulk_db_outbox_push` creates `_mulk_outbox` and also calls the legacy `mulk_db_exec_param2` path, creating duplicate-write semantics; no relay, publisher, retry worker, or at-least-once delivery implementation exists.
  - Driver pool is a fixed 16-slot wrapper without configurable size, health checks, reconnect/backoff, timeouts, or fairness. Arrow helpers are 4-element demo structs, not Arrow IPC/C Data Interface.
  - Migration generation/ORM logic is not PostgreSQL-aware (types, `RETURNING`, partial indexes, concurrent DDL, extensions).
- **Missing for end-to-end:**
  - Production connection pooling (health checks, reconnect, per-request acquisition, TLS settings, statement cache eviction, instrumentation).
  - Transaction error safety (automatic rollback, nested savepoint policy, isolation levels).
  - Real automatic at-rest field encryption and key management/capability policy; automatic decryption with authenticated metadata binding (tenant/table/column).
  - Working outbox relay with transactional claim/ack, backoff, dead-lettering, idempotent consumers, and observability; or a clearly documented local-only outbox queue.
  - Migration executor implemented in Mulk/Library without shelling out to `sqlite3`; PostgreSQL migration support; online/zero-downtime DDL strategy; schema drift detection.
  - Real Arrow batch hydration/export (columnar caching, null bitmaps, dictionary encoding, timestamps, decimal) or removal of claims.
- **Native support/services Mulk should offer:** a unified `DbDriver` contract (connect/ping/query/prepare/tx/savepoint/health/close + capability manifest), a production pool with metrics, migration engine in-process for SQLite + PostgreSQL, schema/type mapping layer, automatic encrypted-column codegen with key-provider capability, transactional outbox relay runtime with at-least-once semantics, and an opt-in SQLite WAL/backup/checkpoint service. Also fail closed: never silently downgrade a production connection string to local KV; allow local fallback only under an explicit dev/test option.

#### 11.2.2 PostgreSQL

- **Completed / real:** TCP/TLS connection, SCRAM-SHA-256 startup, simple Query protocol (`'Q'` frames) with bounded result parsing and reply validation.
- **Limits / defects:** Caps at 4 connections, 32 result rows/64 rows, 8 columns, 128B cells, 1024B SQL; `mulk_db_prep_query` returns `-1` (no extended query/prepared statement protocol despite docs); `mulk_db_update_versioned` returns `expected_rev+1` without executing SQL; `mulk_db_find_val` returns `""`; `mulk_db_count` returns `0`; `mulk_db_exec_param2` is a fixed ledger-schema helper; result hydration is overwritten per query; pgvector parameter handling is string interpolation after literal filtering (risk of SQL/type/encoding issues; query shape is not truly parameterized).
- **Missing for end-to-end:** Extended protocol Parse/Bind/Describe/Execute, real prepared statements, correct typed binary/text result decoding, `RETURNING`, COPY/COPY-bulk, LISTEN/NOTIFY, cancellations/timeouts, SCRAM channel binding/TLS verification defaults, statement cache, pooling/health checks, PostgreSQL migrations (@version, @encrypted), JSONB/UUID/interval/array/timestamp metadata, pgvector real parameter binds, notification/outbox relay.
- **Native support/services Mulk should offer:** treat PostgreSQL as a first-class backend with a conformance suite against real servers (Docker/podman in CI), wire-capture/replay tests, full extended protocol, typed codecs, transactional outbox + LISTEN/NOTIFY relay, pgvector bind support, and migration DDL for Postgres types/extensions. For ORM, validate generated SQL/dialect and transaction rollback semantics with fault-injection tests.

#### 11.2.3 MongoDB & DynamoDB

- **MongoDB `partial`:** Real BSON + `OP_MSG` (`2013`) encode/verify and TCP/TLS transport; `_id` dedupe, basic JSON attribute filter, `findOne`, insert/update/delete/index-metadata operations. Caps: 8 connections, 128 documents/connection, 768B JSON documents; `mongodb+srv` only forces TLS, no SRV/DNS discovery; `verify_peer=0` unless `verify=full` (security risk for production); `mongoCreateIndex` stores metadata only; `findOne` supports a single filter key/value, not full Mongo query operators; no cursor/bulk/transactions/aggregation/sessions/compression/auth (SCRAM/X.509). Missing for end-to-end includes auth, SRV, richer query/update operators, real index DDL, cursors/pagination, retryable writes, pool health, server selection/topology.
- **DynamoDB `local-only simulation`:** 8 in-process tables, 128 items, 512B attributes, 32-entry stream ring; composite PK/SK prefix query, conditional put/update, delete, local stream polling. `endpoint` is stored but ignored; no HTTP/SigV4 request path; `dynamoSignSigV4` computes a digest over hardcoded host/timestamp/headers, not a dynamic AWS SigV4 canonical request or HTTP call. Missing for end-to-end: actual AWS SDK-compatible HTTP transport, real SigV4 (method/path/query/headers/hash/date/region/credentials, clock skew), retries/backoff, credentials provider chain (env/profile/IMDS/roles), pagination/LastEvaluatedKey, real streams/DynamoDB Streams, TTL, GSI/LSI, transactions, batch operations, errors/throttling. Either implement a real client or rename and clearly mark the local simulator API; do not present `dynamoSignSigV4` as cloud-ready.
- **Native support/services Mulk should offer:** explicit `local-sim` and `live` connection modes; for Mongo full URI option handling (TLS auth, replica set, SRV) plus query/cursor/index support; for DynamoDB a real SigV4 request signer using existing SHA-256/HMAC primitives, credential capability isolation, LocalStack/DynamoDB Local integration tests, and a first-class AWS capability policy (`allow: [cloud.aws(service: "dynamodb")]` or equivalent reviewable mapping).

#### 11.2.4 Redis/Valkey, BullMQ & Event Drivers

- **Redis/Valkey `partial`:** Real RESP3 over TCP for `redis://`/`rediss://`/`valkeys://` and `memory://`; PING on connect; configurable TLS via `tls_rt` but verification is off by default unless `verify` is `full`/`1`/`true`; 80ms connect and 150ms timeouts; fixed caps 8 connections, 128 KV entries, 16 lists × 64 items × 256B values; API surface limited to connect/set/get/incr/close plus internal list operations. Offline/unreachable connections fall back to a deterministic local KV store, which can hide production outages and data loss. Missing: AUTH/ACL, pub/sub, MULTI/EXEC/Lua, streams, cluster/sentinel, pipelining, reconnection/backoff, proper TLS defaults, RESP error semantics/retries, expiration/TTL or sorted sets.
- **BullMQ `local-only simulation`:** Jobs are stored in local `MulkBullQueue` (4 queues, 64 jobs, 48B name, 192B payload); Redis only mirrors `bull:<q>:id`, `bull:<q>:<jid>`, and wait/active/completed/failed lists. `take_next` scans local priority/id jobs then LPop/RPush; complete/fail mutate local state; retries occur locally when `attempts < max_attempts`. This is not a distributed BullMQ-compatible worker: no cross-process fetch/ack, locks, delayed/repeatable jobs, stalled-job recovery, events, schedulers, backoff strategies, or job dependencies. Using it with a real BullMQ producer/consumer will not interop.
- **Kafka/ADBC/MQTT5/PG3 drivers `local-only simulation`:** `std/data/drivers.mlk` + `data_rt.h` expose arithmetic/frame-size helpers (`mulk_adbc_batch_sum`, `mulk_kafka_produce`, `mulk_resp3_ping`, `mulk_mqtt5_publish`, `mulk_pg3_query_digest`); none open sockets or speak protocols. Examples using `emitDataPipeline` exercise local computations only. `std.net.agent` `dispatchAgentTool` similarly returns `strlen(toolName)+argCount` (placeholder, not agent transport).
- **Missing for end-to-end:** real Redis AUTH/TLS-verified defaults/pubsub/streams/pipeline/transactions, real BullMQ-compatible Redis queue semantics and worker supervisor, actual Kafka/Redpanda producer/consumer, ADBC drivers + Arrow batches, MQTT 5 client (CONNECT/AUTH/publish/subscribe/QoS/retain/ session), PG3 message framing (covered by PG gap above).
- **Native support/services Mulk should offer:** capability-scoped broker clients with explicit live/dev modes; fail-closed live connections; Redis production subset (AUTH/ACL, TLS verification default, pub/sub, streams, pipeline, reconnect); a real BullMQ-compatible queue driver or a clearly separate native job queue (priority, delayed, retries/backoff, locks/visibility timeout, dead-letter, scheduler, worker supervision, metrics); real Kafka/Redpanda and MQTT 5 clients with bounded queues/backpressure; local broker harness (`mulk dev services`) for tests.

#### 11.2.5 VectorDB & Local Search Foundations

- **VectorDB `prototype`:** Real dot/cosine/L2 kernels (scalar/NEON/AVX2/SSE2), up to 4096 dimensions (docs previously said 64D—corrected in §5.11), per-collection in-memory store, initial capacity 256 with realloc to 4096, metadata JSON 256B, per-thread result slots 32×2048B. HNSW: M=16, 4 levels, simple neighbor linking without heuristic pruning; exact brute-force used for k=1 or filters or count<128; HNSW only when unfiltered and count≥128, with `calloc` visited set/128-entry queue and brute-force fallback. TopK capped at 16; metadata filter is substring matching, not structured JSON predicates. `vecQuantizeI8` computes a checksum only—there is no Int8 quantized storage or accelerated quantized search. Snapshots write/read raw `"MVEC2"` header+128B id+256B metadata+float vectors via `fopen`/`fwrite`/`fread` with no atomic rename, checksum, version check beyond magic, concurrency locking, or crash safety; loading rebuilds graphs. No thread locks.
- **Web search `prototype`:** HTTP fetch via POSIX HTTP/1.1, HTTPS via `dlopen("libcurl")`, response size/status static globals, simple HTML title/text/link extraction, RFC 9309-style robots matching, in-memory Okapi BM25 index with bounded static docs/buffers, topK ≤16, local test origin registry (2048B route bodies), no persistence, incremental indexing, tokenizer sophistication, ranking tuning, crawl scheduling, redirects/compression/cookies, or distributed search.
- **Missing for end-to-end:** durable vector persistence with checksums/atomic snapshot/recovery and locking; real quantized path and recall/latency benchmarks; structured metadata filters; external vector DB/Qdrant HTTP/JSON wire client (the helper only formats JSON, does not send HTTP); production search indexing/crawling or adapters to Elasticsearch/OpenSearch/Meilisearch; incremental BM25 persistence.
- **Native support/services Mulk should offer:** choose one clear positioning: an embedded, crash-safe local vector index (with WAL/snapshot checksums, locking, HNSW tests, quantized path) and/or official adapters for Qdrant/pgvector/Elasticsearch/OpenSearch. Add benchmark thresholds (recall@10, p95 latency, memory bounds) to CI and document nondeterminism/limits. For search, provide a bounded embedded index for local/edge RAG and optional external search service adapters rather than claiming a crawler/search engine.

### 11.3 Web, HTTP & Real-Time Protocols

#### 11.3.1 HTTP/HTTPS Client

- **Completed / real:** HTTP/1.1 over POSIX TCP and HTTPS with TLS 1.3 minimum (OpenSSL via `dlopen` or SecureTransport fallback; TLS 1.2 only via `MULK_TLS_MIN_VERSION=1.2`/`MULK_TLS_ALLOW_TLS12=1`), certificate verification default on with `MULK_TLS_CA` pinning and explicit insecure override env; URL parsing for http/https; request header/body handling; chunked transfer decoding; 64 MiB response cap with dynamic realloc; status retrieval; streaming response/SSE helper (`mulk_http_stream_sse_next`); loopback helpers `httpListenLocal`/`httpServeOnce`/`httpGetLocal` (one-shot, 2048B response cap).
- **Partial:** `Connection: close` on every request (no connection pool/keep-alive); no redirect following, cookies, proxy support, gzip/deflate/br, retries/timeouts policy tuning, client certs/mTLS, HTTP auth helpers, request streaming/chunked uploads, DNS SRV, or HTTP/2/HTTP/3. TLS behavior varies by backend (SecureTransport lacks TLS 1.3; failures fail closed unless opt-in). HTTPS by `httpGet`/`httpPost` uses this stack; `websearch` separately uses libcurl for HTTPS.
- **Missing for end-to-end:** production connection pooling/reuse, per-request cancellation/deadlines, observability hooks, proxy/TLS client auth, compression, redirects/cookie jar, multipart upload, robust retry/backoff/idempotency, HTTP/2 (or explicit HTTP/1.1-only contract), streaming request bodies.
- **Native support/services Mulk should offer:** a stable HTTP client abstraction with bounded memory, explicit timeouts/cancellation, pluggable TLS backend, pooling, instrumentation (traces/metrics), redirects/cookies/compression/multipart optional features, and integration tests against local test servers plus real HTTPS endpoints/gated network suite.

#### 11.3.2 Live Web Framework Server

- **Completed / real:** `mulk_web_serve_live(port, max_conns)` with default 4 workers (env `MULK_HTTP_WORKERS` 1–64; `max_conns==1` forces 1), default 5000ms timeout (`MULK_HTTP_TIMEOUT_MS`), queue depth 1024 then 503, binds via `mulk_ws_listen_local` (default INADDR_ANY or `MULK_HTTP_HOST`, IPv4, loopback fallback, backlog 128). Request validation rejects malformed framing/whitespace before colon, bare CR, duplicate/negative Content-Length, Content-Length with Transfer-Encoding; caps headers 8192B, query 4096B, path 1024B, body 65536B, response buffer 8192B (4 slots), request arena 65536B. Up to 64 registered static routes (512B body, table growth to 4096), handler ABI `void (*)(void)` with route captures in 64KB thread-local buffer; static and `{...}` pattern matching; builtin `/health` and `/ready`; CORS deny-all default with up to 8 allow-listed origins; 7 security headers; JSON access logs on stderr with `MULK_HTTP_LOG=json`; TLS via `MULK_TLS_CERT`/`MULK_TLS_KEY` with threaded path.
- **Partial:** HTTP/2 limited to prior-knowledge preface, minimal frame handling/HPACK heuristic, h2c 101 upgrade, and header-bound helper—not full RFC 9113 multiplexing/flow control. HTTP/3 only header/QPACK hex codec and simulated dispatch—no QUIC/HTTP/3 server. WebSocket live path only non-TLS, single echo then close 1000; no routing/broadcast/pubsub/auth. SSE server sends snapshot/batch and closes; no long-lived push/heartbeat/reconnect loop server-side. No streaming request bodies, multipart/form-data, cookies, sessions, CSRF, static file serving, response compression, redirects, route groups/middleware framework, per-request rate limiting, auth integration, OpenAPI runtime validation, GraphQL/gRPC. `webScittReceipt`, `webVerifyAgentRfc9421`, `webMoqPublish`, `webDurableStep`, `webActorSend`, `webTls13Handshake` are deterministic in-memory/string simulations, not compliant protocol implementations or durable runtime.
- **Missing for end-to-end:** a production HTTP framework feature set (middleware, extractors/validation integrated with `mulk.schema`/OpenAPI, multipart/uploads, cookies/session store, CSRF, auth middleware, static assets + range/cache headers, compression, redirects, request timeouts/cancellation, graceful shutdown, structured logging/tracing, live metrics, error handling), real long-lived WebSocket and SSE pub/sub, HTTP/2 robust stack, TLS WebSocket support, and conformance tests (h2spec/httpwg, smuggling/fuzz corpus).
- **Native support/services Mulk should offer:** define a clear web server maturity scope; implement a thread-per-connection or reactor-based production HTTP/1.1 server with the missing middleware/features, explicit route handler API usable without C-global tricks, built-in schema validation + OpenAPI generation from typed routes (runtime validation too), WebSocket session registry/pubsub, SSE stream registry with heartbeats/Last-Event-ID, and safe defaults (TLS, CORS, request limits). Treat HTTP/2/3 as separate milestones with real conformance tests or mark experimental clearly.

#### 11.3.3 HTTP/2, HTTP/3, QUIC & ALPN

- **HTTP/2 (`prototype`):** Codecs/helpers and minimal server paths exist (frame encode/decode, settings/headers/data helpers, h2c upgrade, HPACK bounds), but no full connection state machine/multiplexing, flow control, priority, CONTINUATION, full HPACK tables, GOAWAY/RST_STREAM handling, or h2spec conformance. Client only speaks HTTP/1.1.
- **HTTP/3 (`local-only simulation`):** `std/net/http3_uring_rt.h` / `submitHttp3Get` validate path and return 200 or 400 without network I/O or `io_uring`; QUIC varint/QPACK helpers are codecs only. `std/net/quic.mlk`/`quic_rt.h` provide XOR packet helper and POSIX UDP loopback helpers only—no QUIC handshake, TLS, streams, flow control, congestion control, retransmission, connection migration.
- **ALPN/handshake:** `webTls13Handshake` is simulated string checking; TLS backend has ALPN `http/1.1` in HTTP client. Do not advertise `h3`/QUIC transport availability until implemented.
- **Native support/services Mulk should offer:** either integrate a vetted QUIC/TLS implementation (not hand-rolled) with HTTP/3 and test interop, or explicitly scope web server/client to HTTP/1.1 and provide HTTP/2 as an optional experimental module behind a flag. For IoT, keep UDP transport helpers as generic datagram utilities clearly named `udp*` (not QUIC), and add DTLS/CoAP/MQTT-SN only if needed with conformance suites.

#### 11.3.4 WebSocket, SSE & Simulated Web Helpers

- **WebSocket `partial`:** RFC 6455 handshake validation and accept-key (SHA-1/Base64), frame pack/unpack including lengths/masking/close/ping/pong, handshake response builder, in-memory channels (16 channels, queue 16 × 512B), loopback TCP listener/connect/send/recv helpers. Limitations: live server echo only, no TLS WS path, no subprotocol negotiation, no permessage-deflate, no fragmentation reassembly beyond codec, no broadcast/pubsub, no auth/origin checks beyond CORS assumptions, bounded buffers. Missing production-grade session lifecycle, backpressure, heartbeats/timeouts, close handshake robustness, fuzz tests.
- **SSE `partial`:** Strict headers, multiline `data:` formatting with CR/LF sanitization, 8 streams/32-event ring, `Last-Event-ID` replay within ring, snapshot/batch send helper (`webSseServeOnce`), fetcher. Missing long-lived live subscription loop on server, heartbeats, per-client queues, reconnect policy, event IDs beyond ring, backpressure, auth.
- **Simulated helpers `local-only simulation`:** SCITT receipt = SHA-256 of formatted string (not COSE/transparency receipts); RFC 9421 "agent verify" = HMAC-SHA256 over method/path (not RFC 9421 message signatures/HTTP fields/canonicalization); MOQT publish = formatted string response slot; durable steps = 32-slot static journal in process; actors = 32-slot in-memory table with counter; TLS 1.3 handshake = string check. These can be useful local demo/domain helpers, but must not be marketed as standards implementations.
- **Native support/services Mulk should offer:** production WebSocket/SSE library with long-lived registry, auth hook, backpressure, heartbeats, broadcast, TLS; conformance/fuzz tests (Autobahn for WS); for durable execution/build a real journal-backed workflow engine (persistent log, idempotency keys, retries, timers, crash recovery) rather than static array; for SCITT/RFC 9421/MOQT either implement real specs (COSE, HTTP message signatures, MoQ transport) or rename helpers to avoid interoperability/security expectations.

### 11.4 Auth & Identity

- **Completed / real:** HS256 JWT signing and constant-time verification; RS256/ES256 verification using `dlopen("libcrypto")` EVP for inline JWK and remote JWKS (`verifyOidcFromJwksUrl` via `mulk_http_request`, matching `kid`/`alg`/`kty`, 16KB body/static single URL cache, no observed TTL). On the asymmetric path, `alg`/`iss`/`aud`/`exp` checks run when those claims are present; `nbf`/`iat`/clock-leeway enforcement is absent. `verifyBearerToken` checks the HS256 signature only (no `exp`/`nbf`/`iss`/`aud`). OIDC path includes partial claim checks but lacks full validation options.
- **Security/functional gaps:** HS256 verification accepts tokens without exp/nbf/iss/aud checks; no clock skew/leeway tuning; no required-claim enforcement; no algorithm confusion defense documentation/tests beyond matching; no key rotation/cache TTL/refresh; no `kid` miss reload; no revocation/introspection/JWKS caching policy; no refresh tokens; no OAuth2/OIDC authorization code + PKCE flows, client credentials, device flow; no sessions/cookies/CSRF; no password hashing (Argon2id/bcrypt/scrypt/PBKDF2); no RBAC/ABAC/policy engine; no API keys; no TOTP/WebAuthn/FIDO2; no SAML/SCIM; no mTLS auth; no JWE; no EdDSA/PS256.
- **Missing for end-to-end:** a complete application identity layer: registration/login, password hashing and breach/rate-limit protections, sessions (secure cookie flags, rotation, revocation), CSRF tokens, OAuth2/OIDC login flows, token refresh/revocation, MFA/WebAuthn, role/permission model, service-to-service mTLS/keys, audit logging, secret rotation.
- **Native support/services Mulk should offer:** security-first identity module with explicit capabilities around secrets/network, standardized JWT validation profile (always enforce exp/nbf/iss/aud/alg allow-list unless explicit unsafe option), JWKS rotation/cache/retry, OIDC/OAuth2 flows with PKCE/state/nonce, session + CSRF primitives, Argon2id password hashing (or bindings), WebAuthn/TOTP optional modules, RBAC/ABAC policy DSL, API key/MAC primitives, and threat-model/conformance tests. Until then, document that JWT verification is helper-level, not an auth system.

### 11.5 Observability, Search & Platform Services

- **OpenTelemetry `prototype`:** `std/net/otel_rt.h` only emits one hardcoded span shape (fixed spanId, kind, status OK, service/span/trace IDs) via POST to `OTEL_EXPORTER_OTLP_ENDPOINT` + `/v1/traces` and three fixed metrics (`mulk.rt_overruns`, `mulk.http.p99_us`, `mulk.db.pool.active`) to `/v1/metrics`, OTLP/HTTP JSON, 2500ms timeout, returns 1/0/-1. Missing: batch/export queue, retry/backoff, OTLP/gRPC + protobuf, logs/signals, trace context propagation (W3C traceparent/tracestate), span events/links/attributes API, histograms/counters/gauges SDK, resource attributes, sampling, cardinality/limits, exporter metrics/health. `mulk.serve`/web server does not automatically emit meaningful traces/metrics beyond helpers.
- **Web search `prototype`:** local in-memory BM25 + simple crawler helpers; no production search service. Missing: persistence, incremental index, scheduler/rate limits, robust HTML parsing, robots caching, ranking/security filters, distributed query, external search client adapters. Native offering: embedded search index for local/edge use plus optional Elasticsearch/OpenSearch/Meilisearch adapters via HTTP; document scope clearly.
- **Cloud/object storage & SaaS `missing`:** no S3-compatible object storage client (SigV4 object requests, multipart, presigned URLs, retries, checksum), no Google Cloud/Azure storage adapters; no SMTP/email provider (SES/Resend/SendGrid/etc., templates, bounce/webhook verification); no payments (Stripe/PayPal webhook signature verification, idempotency keys, PCI-safe tokenization boundaries, refunds); no AMQP/RabbitMQ, NATS, SQS/SNS, real Kafka/Redpanda; no gRPC transport (only protobuf framing codec) or GraphQL parser/server/client; no Elasticsearch/OpenSearch/Meilisearch; no feature-flag/config service; no secrets manager/Vault integration; no CDN/cache service; no real-time collaboration/WebRTC; no image/video processing; no push notifications.
- **Native support/services Mulk should offer:** prioritize a small set of capability-gated first-party modules based on Mulk's edge/cloud audience:
  1. **S3-compatible object storage** (`std.cloud.s3` or official package): real SigV4 for dynamic requests, multipart, retries/checksums, MinIO integration tests; presigned URLs.
  2. **Messaging/streams:** real MQTT 5 (IoT first), NATS or AMQP, Kafka/Redpanda; cloud queue adapter (SQS/SNS) using real SigV4; bounded queues/backpressure.
  3. **Email:** minimal SMTP + provider HTTP API (SES/Resend/SendGrid) with DKIM/SPF awareness, webhook signature verification, template/escaping; capability-restricted.
  4. **Payments:** webhook verification + idempotency + outbound API client (Stripe first), never store raw card data; likely official package rather than core runtime.
  5. **OTel:** production OTLP exporter (batched, retrying, bounded queue, gRPC/protobuf optional, logs/traces/metrics, W3C context propagation, web server/db instrumentation hooks).
  6. **gRPC/GraphQL:** gRPC HTTP/2 transport + protobuf integration (if HTTP/2 real) and optional GraphQL schema/server module; otherwise document missing.
  7. **Search/Vector adapters:** HTTP/JSON adapters for Qdrant, pgvector, Elasticsearch/OpenSearch; keep embedded vector/search local-first.
  8. **Service dev harness:** a `mulk dev services` command (or documented compose profiles) launching PostgreSQL, Redis, MongoDB, DynamoDB Local, MinIO, NATS/RabbitMQ, Qdrant, OTel collector against which the same tests run in CI and locally.

### 11.6 Ecosystem, Tooling & Supply-Chain Services

- **Package registry `partial`:** `Mulk.toml`/`Mulk.lock` parse/render, manifest SHA-256 policy digest, `requireSignedPackages`/`allowBuildScripts` checks (E0502–E0504); `mulk add` resolves local registry dir `MULK_REGISTRY_DIR` or `~/.mulk/registry/<spec>/package.json` + `package.tar.gz`, verifies SHA-256 and optional Ed25519, unpacks tar into `.mulk-cache/deps/<alias>`, appends dependency to `Mulk.toml`, rewrites `Mulk.lock`. Missing: hosted MulkHub (explicitly deferred post-1.0 in `ROADMAP.md:98`), real registry server/client resolution, transitive dependency resolution and conflict solving, semantic-version range solving, checksum/signature policy for transitive packages, publish/upload/yank workflow, provenance/attestation/revocation, lockfile schema stability/migration, mirror/offline cache integrity, package resource limits/zip-slip hardening (verify tar extraction safety).
- **Critical supply-chain risk:** for arbitrary specs, `mulk add` can fall back to built-in `lookup_mulkhub_package` metadata or default version `1.0.0` unsigned. That contradicts the zero-trust "require signed packages" expectation unless tightly gated; should fail closed by default and require explicit dev flag/override for placeholder metadata.
- **CLI `mulk web openapi|mcp|a2a` `prototype`:** static route-derived minimal JSON projections; no request/response schemas, no runtime validation, no full OpenAPI 3.1/GraphQL/A2A/MCP conformance; `mulk mcp` provides stdio or HTTP+SSE JSON-RPC with fixed tool list/rate limit/token budget (useful demo, not a full auth/policy-managed MCP gateway). `mulk serve` builds `<stem>_srv` into `.mulk-cache` and execs with env `MULK_HTTP_PORT/HOST/MAX_CONNS/WORKERS/TIMEOUT_MS/LOG`, `MULK_TLS_CERT/KEY/CA`; `--probe`/`--once` simply execute binary with `MULK_SERVE_PROBE=1` (no embedded readiness probing). `mulk db` as above is SQLite-only migration executor via external binary.
- **Native support/services Mulk should offer:** hosted/self-hostable registry with signed package publication, provenance (SLSA/attestation), mirroring/air-gap bundle support, deterministic dependency resolution + lockfiles, fail-closed trust policy, signed local test fixtures, and tooling that validates OpenAPI 3.1 schemas at compile time/runtime (or labels projections clearly). Provide a coherent `mulk dev` local services story matching these integrations.

### 11.7 End-to-End Solution Gap Analysis

| Intended solution | What works today (static) | Blockers before calling it production-ready |
| :--- | :--- | :--- |
| **Edge/offline telemetry service** | SQLite local persistence, local VectorDB prototype, HTTP/1.1 client, SSE/WS loopback codecs, ChaCha20 encryption, `mulk.schema` validation, reactor helpers | Live server missing TLS WS/persistent SSE push; no durable vector index; simulated Kafka/MQTT/drivers; no crash recovery/outbox relay; integration tests local-only. |
| **Multi-tenant SaaS API + database** | Compile-time tenant/foreign/route/ORM checks, SQLite prepared queries, JWT verification helpers, CORS/security headers, request validation | PostgreSQL prepared/typed queries, migrations, versioned updates, auto encrypted columns, pooling, transactions/rollback incomplete; no sessions/OAuth2/CSRF/RBAC/password hashing; no real HTTP/2/3 or streaming uploads; no audit/observability end-to-end. |
| **Async jobs / outbox / events** | Local BullMQ queue simulation, Redis RESP3 GET/SET/INCR, outbox schema/insert helper | No real distributed queue worker/locks/retries/stalled recovery/delayed jobs; no outbox relay; no Kafka/MQTT/NATS/AMQP/SQS; no idempotent at-least-once delivery. |
| **RAG / AI gateway** | In-memory BM25 search, bounded VectorDB with simple filters, HTTP client for model APIs, agent dispatch placeholder | No production vector persistence/quantization/locking; no real HTTP streaming upload/backpressure; no MCP/A2A/GraphQL/gRPC production support; observability minimal; no live-service conformance tests. |
| **Cloud-native app (AWS/GCP/Azure)** | Static route JSON, SigV4 digest helper, HTTP/1.1 client, local DynamoDB simulation | DynamoDB/S3/signing endpoints not real; no credentials provider chain, retries, streams/queues; no object storage/email/payments; no real OAuth/OIDC provider integration. |
| **Package ecosystem / community modules** | Manifest/lock parse, local registry tar add with SHA/Ed25519 optional, capability checks | No hosted registry, dependency solver, semver ranges, publishing/provenance; unsigned fallback risk; no package adapter standard for service modules. |
| **Durable workflow / actors** | Static in-memory durable-step/actor helper structures | No persistent journal, crash recovery, timers/retries/idempotency, distribution, supervision, or exactly/at-least-once semantics. |

### 11.8 Native Support & Services Mulk Should Offer

**Design principles for integrations:** every third-party connector should follow a uniform contract and be capability-declared (`allow: [...]`), zero-ambient-authority, bounded-memory, fail-closed by default, and observable. Local development simulators should be separate types/modes from live clients so examples cannot masquerade as production integrations. Each adapter needs a conformance test suite runnable against real services (containerized or remote when gated) and a clear maturity label in stdlib docs.

**A. Core service/adapter contract (cross-cutting):**

- Connection mode enum/type: `live`, `local-sim`, `replay` (explicitly selected, never silent fallback in live mode).
- Uniform lifecycle: connect/ping/health, request timeout/cancellation, bounded pool, backpressure, retries with jitter, circuit breaker (optional), graceful close.
- Observability hooks: structured logs, OTel trace/metric hooks, last-error diagnostics, exporter support.
- Capability manifest per service operation (network host/port, fs path, env, secret key), so `allow:` stays explicit and auditable.
- Secret/key handling integration for credentials and TLS verification (no default verify-off).
- Compatibility test fixtures and container recipes for CI.

**B. Native modules/adapters to build (priority order in §11.9):**

1. **PostgreSQL production driver + ORM/migrations** (extended protocol, typed decoding, real prepared binds, pgvector, migrations, `@version`, encrypted columns, transaction rollback, pool).
2. **Redis live subset + real BullMQ-compatible queue / native job queue** (AUTH/ACL, TLS verify default, pub/sub, streams, pipelining, locks, retries, delayed jobs, scheduler, stalled recovery, worker supervision, dead-letter).
3. **Web framework production middleware**: streaming request bodies, multipart, cookies/sessions, CSRF, static files, compression, redirects, auth middleware, rate limiting, graceful shutdown, live WS pub/sub + TLS, long-lived SSE, OpenAPI runtime validation, real HTTP/2 if claimed.
4. **Identity stack**: JWT profile hardening (exp/nbf/iss/aud/alg/kid/rotation), OAuth2/OIDC flows + PKCE, password hashing, sessions/CSRF, RBAC, API keys, WebAuthn/TOTP optional, mTLS, revocation/introspection.
5. **Observability exporters**: batched/retried OTLP/HTTP+protobuf/gRPC, logs/traces/metrics, W3C context propagation, server/db instrumentation, metrics for pools/queues/http.
6. **Object storage / cloud**: S3-compatible client with dynamic SigV4/multipart/presigned URLs/retries; DynamoDB real client with SigV4/credential chain; SQS/SNS adapters; LocalStack/MinIO test harness.
7. **Messaging/IoT**: real MQTT 5 client, Kafka/Redpanda, NATS/AMQP, with bounded queues/backpressure and broker conformance tests.
8. **Vector/search**: crash-safe embedded VectorDB (locking, checksums, atomic snapshots, quantized path, recall/latency gates) or clear prototype label; adapters to Qdrant/pgvector/Elasticsearch/OpenSearch; embedded vs external search guidance.
9. **Email/payments**: minimal SMTP + provider HTTP adapters with webhook signature verification/idempotency, capability-scoped; keep out of core if attack surface expands.
10. **gRPC/GraphQL**: only after HTTP/2 foundation is real; implement gRPC over HTTP/2 + protobuf and/or GraphQL adapter with tests; otherwise document missing.
11. **Registry/ecosystem**: fail-closed signed registry, dependency solver, publish/provenance/revocation, air-gapped bundles; official package template/SDK for service adapters.
12. **Simulation cleanup**: either implement or rename/demote SCITT, RFC 9421, MOQT, durable steps, actors, QUIC, HTTP/3 clients, and DynamoDB/Kafka/ADBC/MQTT/PG3 drivers; ensure API names/comments don't imply network or standards compliance.

**C. Developer service infrastructure Mulk should offer:**

- `mulk dev services` (or documented Compose profiles) bringing up PostgreSQL, Redis/Valkey, MongoDB, DynamoDB Local, MinIO/S3, Kafka/Redpanda, NATS/RabbitMQ, MQTT broker, Qdrant, OTel collector, plus health/wait helpers.
- Integration test framework with env-gated live suites, per-service conformance/latency/limits tests, fault injection (disconnect/timeout/TLS failure), and a test report artifact.
- Clear compatibility matrices and "last verified" versions for each service; protocol captures/replays for offline CI.
- Zero-trust packaging/provenance for service adapter packages (`Mulk.toml` capabilities + signed lockfile), and security review guidance for credentials.

### 11.9 Phased Roadmap & Acceptance Criteria

**Phase 0 — Truth-in-labeling & fail-closed integrity (immediate, pre-feature):**

- Update docs/examples/API comments with `partial`/`prototype`/`local-only simulation` labels (this §11 is the baseline); add compile-time/runtime warnings for demo-only helpers where practical.
- Remove silent local fallbacks from live modes for Redis/Postgres/Mongo or require explicit `local://`/`memory://`/`--dev` opt-in; default TLS verification on for Redis/Mongo.
- Gate unsigned registry fallback in `mulk add` behind an explicit unsafe flag; make default fail closed.
- Remove automatic `@encrypted`/`@outbox`/Arrow/HTTP2/3/SCITT/RFC9421/MOQT/QUIC claims from production docs until implemented; mark functions experimental in module docs.
- Acceptance: no example/README claims live cloud/broker support without a conformance test; CI test asserts local fallback cannot trigger for live URLs.

**Phase 1 — Core data/web/auth unblockers (next):**

- PostgreSQL production path: extended protocol/prepared statements/typed results/transactions+rollback/pool health, `@version`, migrations without external CLI, pgvector binds, outbox relay; live PG integration tests in CI.
- SQLite/migrations: remove `sqlite3` CLI dependency; add WAL/backup guidance; fix `dbTransaction` rollback; implement automatic AEAD columns + outbox relay.
- HTTP framework: streaming requests, multipart, cookies/sessions/CSRF, static files, compression, redirects, middleware, rate limiting, graceful shutdown, TLS WS, long-lived SSE, WS pub/sub; route OpenAPI validation.
- Auth: harden JWT validation (always enforce exp/nbf/iss/aud/alg allow-list, JWKS TTL/rotation), sessions/CSRF, password hashing, OIDC authorization code + PKCE.
- Acceptance: end-to-end local fullstack SaaS test (browser-like client + TLS + Postgres + auth + CSRF + migrations) passing in CI with real containers; security tests for token claims/TLS/FQ.

**Phase 2 — Cloud, messaging, observability, vector/search:**

- Real DynamoDB/S3/SQS/SNS clients with dynamic SigV4 and credential chain; real MQTT5/Kafka/NATS/AMQP clients; remove/rename simulated drivers.
- Redis full production subset + BullMQ-compatible distributed worker (locks/delays/retries/stalled/scheduler) or clearly named native queue.
- OTel production exporter + instrumentation hooks; web server/db/pool/queue metrics.
- VectorDB durability/locking/quantization tests + adapters (Qdrant/pgvector/search); search adapter boundary.
- Acceptance: containerized integration matrix for each service; chaos/disconnect tests; OTel data visible in collector; vector recall/latency benchmarks; queue stress tests.

**Phase 3 — Advanced/standards & ecosystem:**

- HTTP/2 real implementation (or keep experimental/removed claim); HTTP/3/QUIC only via vetted stack with interop tests (or defer explicitly).
- Real SCITT/RFC 9421/MOQT/durable workflow/actors if they remain product goals; otherwise cleanly label/remove.
- Hosted/self-hostable signed registry with dependency solver/provenance; service adapter SDK/packages (email/payments/gRPC/GraphQL).
- Acceptance: external interop/conformance suites green; registry resolves transitive deps/verifies signatures/fails closed; documented support matrix.

### 11.10 Testing & Conformance Strategy

- **Current coverage gap:** tests in `tests/` (`db_orm_test.mlk`, `db_web_test.mlk`, `net_auth_data_test.mlk`, `nosql_vector_db_test.mlk`, `ws_sse_test.mlk`) exercise local `:memory:`, loopback sockets, local fallbacks, and simulated drivers; CI does not start real Postgres/MongoDB/Redis/Kafka/cloud services. Network tests are env-gated.
- **Required additions:**
  - **Opt-in live integration job** (nightly or label-gated) using containers: PostgreSQL, Redis/Valkey with TLS/AUTH, MongoDB with auth/TLS + replica set, DynamoDB Local/LocalStack, MinIO, Kafka/Redpanda, NATS/RabbitMQ, MQTT broker, Qdrant/OpenSearch, OTel collector.
  - **Conformance suites:** SQLite/PG SQL/type tests; PostgreSQL extended protocol; Redis RESP3 commands/AUTH/TLS/ACL; Mongo OP_MSG queries/auth/SRV; S3/DynamoDB SigV4 against MinIO/LocalStack; MQTT5/Kafka/NATS protocols; h2spec/Autobahn/fuzz for web/WS/HTTP smuggling; TLS verification/mTLS/expired/self-signed tests; JWT claim/alg/kid-rotation negative tests; OTLP schema checks.
  - **Fault injection:** connection refused/timeouts/TLS failures/malformed frames/crash recovery/outbox duplicate delivery; verify fail-closed (no silent local fallback) in live mode.
  - **Resource/limit tests:** pool exhaustion, queue backpressure, memory bounds, max body/response limits, vector recall/latency, search index bounds.
  - **Compatibility matrix artifacts:** record tested service versions and protocol captures; publish per-adapter status in docs.
  - **Security checks:** supply-chain signature validation, registry tamper tests, secret leakage scans, capability enforcement (`allow:`) tests for network/fs/env.

### 11.11 Review Decisions Requested from the Team

| Decision | Options / recommendation |
| :--- | :--- |
| Which integrations are in 1.0 scope? | Recommend: SQLite + PostgreSQL + HTTP/1.1 web/auth-core + Redis/queue + OTel + S3/DynamoDB + MQTT first; defer HTTP/3/QUIC/SCITT/RFC9421/MOQT/durable-actors unless separately staffed. |
| Keep local simulations? | Keep for dev/tests only, clearly named and modeled (`local-sim://` or separate types), never silently fallback in live mode. |
| Auth ownership | Build minimal secure identity primitives + OIDC/OAuth2 flows in std/official module; avoid claiming full IdP until tested; consider explicit dependency on vetted crypto/TLS libraries. |
| VectorDB/Search scope | Decide embedded prototype vs production engine; add durability/locking/benchmarks before advertising; add external adapters for scale. |
| Registry timing | Fail-closed signed local registry now; plan hosted registry/provenance post-1.0 as `ROADMAP.md` says, but eliminate unsigned `1.0.0` fallback before any public beta. |
| Testing investment | Required: containerized live-service CI matrix plus conformance/fuzz suites; without it, labels remain `partial`/`prototype`. |

### 11.12 Evidence Index (Static Audit)

- Data/ORM: `std/data/sqlite_rt.h`, `std/db/sqlite_driver_rt.h`, `std/data/pg_rt.h`, `std/data/nosql_rt.h`, `std/db/db_rt.h`, `std/db/db.mlk`, `std/db/pool_rt.h`, `std/db/arrow_rt.h`, `std/data/redis_rt.h`, `std/data/bullmq_rt.h`, `std/data/drivers.mlk`, `std/data/data_rt.h`, `std/db/vector_rt.h`, `std/db/vector.mlk`.
- Compiler/ORM/CLI: `compiler/sema_rt_db.mlk`, `compiler/backends/c_lower.mlk`, `compiler/backends/c_types.mlk`, `stage0/cli/src/db_cli.rs`, `stage0/cli/src/alpha6.rs`, `stage0/cli/src/web_cli.rs`, `stage0/sema/src/manifest.rs`.
- Web/network: `std/net/http_client_rt.h`, `std/net/http.mlk`, `std/web/web_rt.h`, `std/web/web.mlk`, `std/web/http_multi_rt.h`, `std/web/ws_sse_rt.h`, `std/net/http3_uring_rt.h`, `std/net/quic.mlk`, `std/net/quic_rt.h`, `std/net/tls_rt.h`, `std/net/socket.mlk`, `std/net/reactor_rt.h`, `std/net/otel.mlk`, `std/net/otel_rt.h`, `std/net/websearch.mlk`, `std/net/websearch_rt.h`, `std/net/auth.mlk`, `std/net/jwks_rt.h`, `std/net/agent.mlk`.
- Tests/CI: `tests/db_orm_test.mlk`, `tests/db_web_test.mlk`, `tests/net_auth_data_test.mlk`, `tests/nosql_vector_db_test.mlk`, `tests/ws_sse_test.mlk`, `.github/workflows/ci.yml`, `scripts/ci-deep.sh`.
