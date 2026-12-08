<p align="center">
  <img src="editors/vscode-mulk/icon.png" alt="Mulk Programming Language Logo" width="120" height="120" />
</p>

<h1 align="center">Mulk Programming Language (<code>.mlk</code>)</h1>

<p align="center">
  <strong>One-Sight Bare-Metal Language for Robotics, Physical AI &amp; Zero-Trust Systems</strong><br/>
  Zero GC · Zero Ambient Authority · Compile-Time SI Units &amp; Tensor Shapes · Checked Overflow · Constant-Time Crypto
</p>

<p align="center">
  <code>v0.1.0-alpha-4</code> ·
  <a href="#60-second-kickstart">Quick Start</a> ·
  <a href="#learn-mulk-step-by-step-basic--enterprise">Learn Step-by-Step</a> ·
  <a href="#code-in-one-sight">Examples</a> ·
  <a href="docs.md">Handbook</a> ·
  <a href="book/README.md">The Mulk Book</a> ·
  <a href="spec/">Language Spec</a> ·
  <a href="examples/README.md">70 Examples</a> ·
  <a href="editors/vscode-mulk/README.md">IDE Extension</a>
</p>

---

**Mulk** eliminates the split between hard real-time hardware control, edge AI inference, and zero-trust backend services. Every `task` and `func` states its timing budget (`every: 500.us`), memory policy (`memory: noHeap`), and exact hardware/OS authorities (`allow: [...]`) right in its signature—enforced statically by a single unified toolchain (`mulk`, `mulk-lsp`).

---

## 60-Second Kickstart

### Prerequisites
- **Rust toolchain** (`rustc` and `cargo`) to build the Stage-0 compiler (`stage0/`)
- **C17/C23 compiler** (`clang` or `gcc`) on `PATH` for native host binaries

### Option A — Global Install (macOS / Linux)

```bash
git clone https://github.com/sadasend/mulk.git && cd mulk   # or inside your local clone
./scripts/install.sh --from-source
source ~/.zshrc   # or source ~/.mulk/env
mulk --version    # mulk 0.1.0-alpha-4
mulk doctor
```

This builds release binaries (`mulk`, `mulk-lsp`) into `~/.mulk/bin/`, installs the verified `std/` sysroot into `~/.mulk/share/mulk/std/`, and links the **`mulk-lang`** extension into Antigravity, VS Code, and Cursor. Uninstall cleanly anytime with `mulk uninstall`.

### Option B — Build & Run Directly from Source

```bash
cargo build --manifest-path stage0/Cargo.toml --workspace --release
./stage0/target/release/mulk doctor
./stage0/target/release/mulk run examples/hello.mlk
./stage0/target/release/mulk run examples/first_loop.mlk
```

### Scaffold & Run Your Own Project

```bash
mulk new my_robot --edition=2027
cd my_robot
mulk fmt --check src/main.mlk
mulk check src/main.mlk
mulk run src/main.mlk
```

> **Tip:** To emit machine-readable JSON diagnostics for AI agents and CI pipelines, pass `--diag=json` to `check`, `test`, `lint`, `ci`, `audit`, or `profile`.

---

## Learn Mulk Step-by-Step (Basic → Enterprise)

New to Mulk? Start with small, pure functions first and layer on ownership, physical units, secrets, hard real-time loops, and enterprise architecture one step at a time.

### Step 1: Your First Variables, Pure Functions & Tasks ([examples/01_basics/](examples/01_basics/))

```mlk
module examples.basics.step1

import hal.{console}

// Functions are pure by default (`allow: []`) — no hidden I/O or global state.
func addTax(cents: i64, fee: i64) -> i64
    memory: noHeap
    allow: []
{
    return cents + fee
}

// Tasks declare explicit authorities (`allow: [console]`) right in their signature.
task main
    memory: noHeap
    allow: [console]
{
    let price = 1000         // immutable by default
    var total = addTax(price, 150)
    send total to console    // -> [console] 1150
}
```

### Progressive 4-Tier Learning Track

| Stage | What You Master | Runnable Folder | Quick Verify |
| :--- | :--- | :--- | :--- |
| **1. Basics** | `let`/`var`, pure `func`, `for`/`while`, `record` + `impl`, `enum`/`T?`/`match` | [examples/01_basics/](examples/01_basics/) (5 lessons) | `mulk test examples/01_basics` |
| **2. Intermediate** | `read`/`edit`/`take` ownership, `requires:`/`ensures:`, SI units & frames, `<T>` & `trait`, `secret` + AEAD | [examples/02_intermediate/](examples/02_intermediate/) (5 lessons) | `mulk test examples/02_intermediate` |
| **3. Advanced** | `every: 500.us` + `StaticArena`, `Channel` + `parallel`/`race`/`within`, `Tensor<[R,C]>`, zero-heap `mulk.schema` | [examples/03_advanced/](examples/03_advanced/) (4 lessons) | `mulk test examples/03_advanced` |
| **4. Enterprise** | `.env` + JWT + `Muid<T>` gateway, `@tenantScoped` `mulk.db` ORM + `SAVEPOINT`/`@outbox`, 2 kHz Physical AI + WAL | [examples/04_enterprise/](examples/04_enterprise/) (3 lessons) | `mulk test examples/04_enterprise` |
| **5. Domain Blueprints** | **Mulk Web Framework**, **Databases** (SQL/PG/Mongo/Vector), **Queues/BullMQ**, **IoT**, **AI**, **Infra**, **Cloud** | [examples/05_domains/](examples/05_domains/) (7 guides) | `mulk test examples/05_domains` |

> For full architecture tables and API walkthroughs of Web, Databases, Queues, IoT, AI, Infra & Cloud, see [docs.md §10](docs.md#10-domain-architecture-guides-web-framework-databases-queuesbullmq-iot-ai-infra--cloud).

---

## Code in One Sight

### 1. Hard Real-Time Control + SI Units + XChaCha20-Poly1305 AEAD ([examples/first_loop.mlk](examples/first_loop.mlk))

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

### 2. Checked Overflow, Exhaustive Enum State Machines & Channels ([examples/checked_arithmetic_safety.mlk](examples/checked_arithmetic_safety.mlk), [examples/robotics_state_machine.mlk](examples/robotics_state_machine.mlk))

```mlk
module app.safety

import hal.{console}

enum Mode { Idle, Step(delta: i64) }

task main
    memory: noHeap
    allow: [console]
{
    // Wait-free C11 atomic SPSC channel + non-blocking fallback
    let ch = channel(4)
    send 512 to ch
    let packet = latest ch.tryRecv() or -1

    // `+ - * /` trap on signed overflow; opt in explicitly for wrapping/saturating/checked math
    let wrapped  = wrappingAdd(9223372036854775807, 1)
    let clamped  = saturatingAdd(9223372036854775807, 1)
    let maybeSum = latest checkedAdd(9223372036854775807, 1) or 0
    send wrapped to console
    send clamped to console
    send maybeSum to console

    let m = Mode.Step(42)
    match m {
        .Idle => { send 0 to console }
        .Step(v) => { send (packet + v) to console }
    }
}
```

---

## Why Mulk?

| Need | C++ / ROS 2 | Rust | Python / TypeScript | **Mulk (`.mlk`)** |
| :--- | :--- | :--- | :--- | :--- |
| **Hard Real-Time Determinism** | Manual discipline; mutex/heap spikes | `#![no_std]` + manual discipline | Unsuitable (GC / GIL / dynamic runtime) | **`every:` + `memory: noHeap` verified (`[E0401]`–`[E0407]`)** |
| **Ambient OS Authority** | Full process privileges | Full process privileges + `build.rs` | Full process privileges | **Zero ambient authority (`allow: [...]`, deps `allow = []`)** |
| **Secret Side-Channel Flow** | Manual (`explicit_bzero`) | Manual crates; branches allowed | Not statically tracked | **Compile-time `secret` taint (`[E0510]`) + `ctSelect` + `declassify`** |
| **Physical Units & Frames** | Heavy template libraries | Verbose wrapper crates | Runtime cost or none | **Built-in 6D SI units & coordinate frames (`[E0310]`–`[E0313]`)** |
| **Integer Overflow** | Signed overflow = UB | Debug trap / release wrap | Arbitrary-precision or JS float | **Checked trap by default + explicit `wrapping*`/`saturating*`/`checked*`** |
| **Human + AI Legibility** | Macros, templates, header sprawl | Lifetimes `'a`, macros, turbofish | Clean syntax, loose static proofs | **Compact keyword surface, no macros, canonical `mulk fmt`, `mulk mcp`** |

**Honest Fit Check:** Use Python or TypeScript for rapid exploratory notebooks or rich browser UIs. Choose Mulk when deterministic timing, explicit capability boundaries, physical/mathematical static guarantees, zero-GC schemas, or zero-trust builds matter.

---

## Language & Compiler Guarantees

| Guarantee | What the Compiler Enforces | Diagnostics | Spec / RFC |
| :--- | :--- | :--- | :--- |
| **Capabilities & Supply Chain** | Functions pure by default (`allow: []`); transitive permission attenuation; C FFI gated on `ffi`; `allowBuildScripts = false`, `requireSignedPackages = true` in `Mulk.toml`; fail-closed `std.*`/`mulk.*` & brace imports | `E0290`, `E0306`, `E0501`–`E0504` | [spec/03](spec/03-zero-trust-security.md) |
| **Canonical `std/` Trust & AEAD Crypto** | `@declassifies` restricted exclusively to toolchain `std/` root; `encrypt`/`decrypt` use 24-byte-nonce XChaCha20-Poly1305 (`_Atomic` seq + OS CSPRNG) & RFC 5869 HKDF-SHA256; integer keys & raw `secret` sinks/branches rejected | `E0308`, `E0510` | [spec/05 §4](spec/05-arithmetic-and-overflow.md) |
| **Checked Arithmetic & Literal Bounds** | Strict `bool` for `if`/`while`/`&&`/`\|\|`/`!`; compile-time literal range checking (`i8`..`u64`, `Port`, record fields, enums, arrays); runtime signed/narrowing/division traps; explicit `wrapping*`/`saturating*`/`checked*` | `E0308`, `runtime panic` | [spec/05](spec/05-arithmetic-and-overflow.md) |
| **Ownership, Exhaustiveness & Cleanup** | Linear `take`, exclusive `edit`, shared `read`; `Own<T>` recursive heap handles (**lifetimes not yet checked**, P0-24); LIFO `always` / `onFail` scope cleanup; `Option<T>`, `Result<T, E>` & generic `enum Name<T>`; capturing `fn(A) -> B` callbacks; exhaustive `match` | `E0301`–`E0304`, `E0314`–`E0316` | [spec/02](spec/02-ownership-and-mem.md), [RFC 0001](spec/rfcs/0001-match-and-enum-syntax.md) |
| **Real-Time & Memory Policies** | Explicit header `memory: noHeap \| arena \| heap` (`[E0408]`); `noHeap`/`every:` rejects `Own.new`/heap ops, unbounded loops, recursion, blocking locks/syscalls; `@wcet(ns: N)` on C FFI imports (`-Werror` default) | `E0401`–`E0408`, `E9000` | [spec/04](spec/04-robotics-and-ai.md), [RFC 0003](spec/rfcs/0003-ffi-wcet-and-channels.md) |
| **SI Units, Frames & Tensors** | Dimensional `[L,M,T,I,Θ,A]` algebra with scale normalization (`km` -> `Meters`), spatial frames (`LidarFrame` -> `BodyFrame`), and static `Tensor<[R, C], T>` shapes *(affine unit RFC in `0002`)* | `E0310`–`E0313` | [spec/04](spec/04-robotics-and-ai.md), [RFC 0002](spec/rfcs/0002-affine-units.md) |
| **Zero-Heap Boundary Schemas, ORM & Web** | Static JSON/Form/Env/`@wire` validation + Draft 2020-12 OpenAPI/JSON Schema; tenant-scoped compile-time `mulk.db` ORM (`libsqlite3`, PG Wire v3); `mulk.web` HTTP/WS/SSE | `E0317`, `E0601`–`E0605`, `E0701`–`E0702` | [docs.md §4.7 & §9](docs.md) |

---

## Essential Commands & Verification

```bash
# 1. Check, format, lint, run, or compile natively (C17/C23 with -Wall -Wextra -Werror)
mulk check examples/first_loop.mlk
mulk fmt --check examples/first_loop.mlk
mulk lint examples/aead_secret_gateway.mlk
mulk build --release --sign-key=release.key examples/hello.mlk -o /tmp/hello_rel

# 2. Emit accelerator & cross-target outputs
mulk build std/tensor/tensor.mlk --emit-llvm --emit-mlir --emit-ptx --emit-spirv -o /tmp/t
mulk build examples/hello.mlk --emit-standalone-elf --target=aarch64-linux -o /tmp/hello_a64

# 3. AI-agent MCP server, capability/Multi-BOM audit, FFI bindings, ORM & Docker containers
mulk audit --diag=json examples/first_loop.mlk
mulk bindgen std/units/units.mlk -o /tmp/bindings
mulk db verify examples/orm_fullstack_app.mlk
mulk docker examples/orm_web_fullstack.mlk --port=8080 --compose -o /tmp/docker_app
mulk serve examples/05_domains/01_mulk_web_framework.mlk --host=0.0.0.0 --port=8080
mulk mcp

# 4. Run full verification suites in this repository
cargo test --manifest-path stage0/Cargo.toml --lib
cargo test --manifest-path stage0/Cargo.toml -p mulk_lsp
cargo test --manifest-path stage0/Cargo.toml --test architect_probes -- --test-threads=1
cargo test --manifest-path stage0/Cargo.toml --test dod_v01
./stage0/target/release/mulk test tests
./stage0/target/release/mulk ci examples
bash examples/guarantee_rover/verify.sh
```

### Verification Snapshot (`0.1.0-alpha-4`)
*Independently re-run by the Principal Architect on 2026-12-08 (Round 6).*
- **Stage-0 crates:** all `cargo test --workspace --release` suites pass (`mulk_lexer` 54, `mulk_sema` 43, `mulk_codegen` 13, `mulk_parser` 7, `mulk_lsp` 6).
- **Team suites:**
  - `architect_probes` **55/55** (includes Docker container generator/bind, Phase F1 `Own<T>`/`always`/`onFail`/generic `enum`/capturing `fn()`, Phase F2 containers/`where T: Trait`/`Lock`/`ReadWrite`/`Atomic`/`for x in`, and Phase F3 `.o`+`.meta.json` build cache, `#line` DWARF + crash backtraces, and an LLVM IR smoke test). LLVM parity is **partial**: see the acceptance gate below
  - parallel `dod_v01` **48/48**
  - native `tests/*.mlk` **9/9**
  - `examples/` CI gate **74/74**
  - course labs self-check **11/11**
  - docs snippet gate: **0 failed**
  - Ubuntu 24.04 Docker images (`mulk-toolchain:latest`, `mulk-runtime:latest`): verified live container build, `mulk test tests` **9/9**, and non-root `mulk serve` (`bind=0.0.0.0`, `SIGTERM`) on `linux/aarch64`
- **Acceptance gate:** `examples/guarantee_rover/verify.sh` is **79 passed, 35 failed**. Round 6 extended it with a Phase F module (`fleet.mlk`), an ASan + UBSan run, two more LLVM differentials and 38 new negative cases.
  - **Passing:** the Phase F positive program, the ASan + UBSan run, and the 13 Phase F regression locks.
  - **Still failing:** the 8 Round 5 findings (`n52`–`n59`, none fixed yet) and 25 Round 6 findings: memory lifetimes (P0-24), collection data races (P0-25), taint lost through containers and closures (P0-20), and `E9000` backend failures (P0-26). Two LLVM differentials also fail.
  - See [feedback.md](feedback.md) §2. The release is **not** sound until this gate is green.
- **Transparent Maturity Notes:**
  - Simulated host fallbacks (`mulk_canbus_joint_angles`, `mulk_aipolicy_predict`) emit explicit `simulated` runtime notices on `stderr`.
  - Developer/target commands `mulk debug`, `mulk sim`, `mulk flash`, and `mulk play` are **`[preview]`** features.
  - `mulk selfhost` runs a template bootstrap driver (`template_bootstrap: true`); `stage0/` (Rust) is the primary compiler.
  - `mulk bench` executes a synthetic loop C micro-harness (`benchmarks/ros2-vs-mulk/harness.c`), not a full ROS 2 deployment benchmark.

---

## Curated Examples & Multi-Module Projects

Browse all **70 checked `.mlk` examples** in [examples/README.md](examples/README.md):

- **Learn Step-by-Step:** [01_basics/](examples/01_basics/) · [02_intermediate/](examples/02_intermediate/) · [03_advanced/](examples/03_advanced/) · [04_enterprise/](examples/04_enterprise/)
- **Domain Blueprints:** [01_mulk_web_framework.mlk](examples/05_domains/01_mulk_web_framework.mlk) · [02_databases_sql_nosql_vector.mlk](examples/05_domains/02_databases_sql_nosql_vector.mlk) · [03_queues_bullmq_and_streams.mlk](examples/05_domains/03_queues_bullmq_and_streams.mlk) · [04_iot_mqtt_quic_edge.mlk](examples/05_domains/04_iot_mqtt_quic_edge.mlk) · [05_ai_npu_rag_and_agents.mlk](examples/05_domains/05_ai_npu_rag_and_agents.mlk) · [06_infra_reactor_supervisor_env.mlk](examples/05_domains/06_infra_reactor_supervisor_env.mlk) · [07_cloud_sigv4_http3_pq.mlk](examples/05_domains/07_cloud_sigv4_http3_pq.mlk)
- **Start Here:** [hello.mlk](examples/hello.mlk) · [modern_systems_showcase.mlk](examples/modern_systems_showcase.mlk) · [checked_arithmetic_safety.mlk](examples/checked_arithmetic_safety.mlk)
- **Robotics & Hard Real-Time:** [first_loop.mlk](examples/first_loop.mlk) · [robotics_state_machine.mlk](examples/robotics_state_machine.mlk) · [drone_flight_controller.mlk](examples/drone_flight_controller.mlk) · [autonomous_braking_adas.mlk](examples/autonomous_braking_adas.mlk) · [alpha4_fieldbus_npu.mlk](examples/alpha4_fieldbus_npu.mlk)
- **Edge AI, Safety & Medical:** [edge_npu_inference.mlk](examples/edge_npu_inference.mlk) · [medical_infusion_pump.mlk](examples/medical_infusion_pump.mlk) · [industrial_plc_safety.mlk](examples/industrial_plc_safety.mlk) · [smart_grid_inverter.mlk](examples/smart_grid_inverter.mlk)
- **Cryptography, Security & Boundary Schemas:** [aead_secret_gateway.mlk](examples/aead_secret_gateway.mlk) · [zero_trust_vault.mlk](examples/zero_trust_vault.mlk) · [schema_api_gateway.mlk](examples/schema_api_gateway.mlk) · [muid_pq_identity.mlk](examples/muid_pq_identity.mlk)
- **Full-Stack ORM, Web, NoSQL & Formats:** [orm_fullstack_app.mlk](examples/orm_fullstack_app.mlk) · [commerce_order_hub.mlk](examples/commerce_order_hub.mlk) · [ws_sse_realtime_stream.mlk](examples/ws_sse_realtime_stream.mlk) · [formats_polyglot_pipeline.mlk](examples/formats_polyglot_pipeline.mlk)
- **Multi-Module Showcase Apps:** [fintech_payment_clearing/](examples/fintech_payment_clearing/) · [autonomous_drone_fleet/](examples/autonomous_drone_fleet/) · [ai_gateway_rag_service/](examples/ai_gateway_rag_service/) · [nosql_vector_hybrid_app/](examples/nosql_vector_hybrid_app/) · [web_search_fetch_engine/](examples/web_search_fetch_engine/) · [guarantee_rover/](examples/guarantee_rover/verify.sh)

---

## Documentation & Learning Path

| Document | Purpose |
| :--- | :--- |
| **[Zero-to-Hero Handbook](docs.md)** | Complete walkthrough from basics, ownership, SI units, real-time WCET, and AEAD security to `mulk.db`, `mulk.web`, and C++/Rust/Go/Python/TS comparisons |
| **[SKILLS.md](SKILLS.md)** | Verified operating manual for AI code agents: agent loop, hard rules, reference program, diagnostic → fix playbook |
| **[Mulk Professional Engineer Course](course/README.md)** | Outcome-based curriculum (Associate → Engineer → Professional → Enterprise Architect) aligned to SWEBOK, NIST SSDF and safety-critical engineering patterns |
| **[The Mulk Book](book/README.md)** | Structured Edition `2027` LTS chapters & migration guides |
| **[Language Specifications & RFCs](spec/)** | Constitutional laws, lexical/ownership/security/RT/arithmetic specs (`spec/00`–`05`) and accepted/draft RFCs (`spec/rfcs/0001`–`0003`) |
| **[IDE Extension & LSP](editors/vscode-mulk/README.md)** | VS Code, Cursor & Antigravity extension (`mulk-lsp` + Tree-sitter grammar) |
| **[Architect Review Log](feedback.md)** | Living security & soundness review ledger and verification status |
| **[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOGS.md)** | Contributor workflow, vulnerability reporting, and version history |

---

## Repository Layout

| Path | Description |
| :--- | :--- |
| [stage0/](stage0/) | Primary Rust compiler workspace (`ast`, `lexer`, `parser`, `sema`, `codegen`, `cli`, `lsp`) |
| [std/](std/) | Canonical zero-GC `.mlk` stdlib & C headers (`core`, `crypto`, `data`, `db`, `fmt`, `fs`, `id`, `math`, `net`, `robot`, `schema`, `sync`, `tensor`, `time`, `units`, `web`) |
| [examples/](examples/) | 70 checked `.mlk` example files across the 4-tier curriculum, 7 domain blueprints, showcases, 6 multi-module projects, and `guarantee_rover/` |
| [tests/](tests/) | 9 native `test "..."` suites covering stdlib, crypto, ORM, web/WS/SSE, NoSQL/VectorDB, formats, and MUID |
| [compiler/](compiler/) | Experimental Stage-1 template bootstrap driver (`compiler/main.mlk`, `mulkir`, backends) |
| [editors/](editors/) | `vscode-mulk` extension and `tree-sitter-mulk` grammar |
| [Dockerfile](Dockerfile) · [docker/](docker/) | Multi-stage Ubuntu 24.04 container images (`toolchain` & non-root `runtime`), Compose stack (`postgres`/`redis`), and cloud deployment guide |
| [benchmarks/](benchmarks/) · [scripts/](scripts/) · [packaging/](packaging/) | 2 kHz loop harness, release archiver, installer/uninstaller, and Homebrew packaging |

---

## Vision, Dedication & Sponsors

**Mulk** was architected from first principles by **Tayyab Mughal** (**Computer & AI Systems Architect**, Pakistan) in collaboration with his AI engineering partner—created as a lasting gift for his son **Issa Mughal** and future generations of engineers building resilient, high-integrity technology that empowers humanity and intelligent machines alike.

- **Founder & Chief Architect:** **Tayyab Mughal**
- **Dedicated To:** **Issa Mughal**
- **Project Sponsors:** Supported by **[SadaSend](https://www.sadasend.com)** and **[DataDaur](https://www.datadaur.com)**

---

## License

Dual-licensed under Apache-2.0 or MIT ([LICENSE](LICENSE), [LICENSE-APACHE](LICENSE-APACHE), [LICENSE-MIT](LICENSE-MIT)).
