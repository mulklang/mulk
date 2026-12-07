<p align="center">
  <img src="icon.png" alt="Mulk Programming Language Logo" width="128" height="128" />
</p>

<h1 align="center">Mulk Programming Language (<code>.mlk</code>)</h1>

<p align="center">
  <strong>One-Sight Bare-Metal Language for Human + AI Engineering</strong><br/>
  Robotics · Physical AI · Hard Real-Time Systems · Zero-Trust Security · Cryptography · Compile-Time ORM &amp; MUID-256 PQ
</p>

---

## Why Mulk?

Modern robotics, Physical AI, and secure cloud backends are forced across fragmented stacks—unsafe manual C/C++, garbage-collected Python/TypeScript validation layers, and bolted-on supply-chain scanners.

**Mulk (`.mlk`) unifies performance, safety, and clarity in one 29-keyword language:**
- **Zero Garbage Collection & Hard Real-Time:** Compile-time `read` / `edit` / `take` ownership, `memory: noHeap`, bounded loops, and static WCET deadline verification (`every: 500.us`).
- **Zero Ambient Authority (`allow: [...]`):** Functions and dependencies are pure by default (`allow = []`). Every hardware bus, filesystem, env, database table (`db.only(tables: [...])`), or network capability is explicit at one sight.
- **Physical Units, Spatial Frames & Fixed Tensors:** Dimensional SI math (`Meters`, `Radians`, `NewtonMeters` — `[E0310]`), robotics frame safety (`LidarFrame` → `BodyFrame` — `[E0313]`), and `Tensor<[M, N], f16>` matmul shape verification (`[E0312]`).
- **Hardware Secret & Post-Quantum Crypto Hygiene:** `secret` taint flow blocks unencrypted sinks and secret-dependent branches (`[E0510]`), while allowing hardware branchless `ctSelect` (`CMOV`/`CSEL`) alongside ChaCha20 AEAD + `ML-KEM` / `ML-DSA`.
- **Zero-Heap Schemas, ORM, NoSQL, VectorDB & `MUID-256 PQ`:** Compiled `mulk.schema` validation (JSON, Form, `.env`, `@wire`, OpenAPI 3.1), native `std.id` Post-Quantum **`MUID-256 PQ`** & **`MUID-128s`** (`Muid<T>` phantom safety), compile-time **`mulk.db`** ORM (`libsqlite3` via `dlopen`, PG Wire v3, Arrow, C11 pool, `[E0601]`–`[E0605]`), **`std.data.mongo`** (`OP_MSG`/BSON), **`std.data.dynamo`** (PK/SK, AWS SigV4, Streams), **`std.db.vector`** (Cosine/L2/Dot, Int8 quant, `MVEC1` snapshots), **`mulk.web`** HTTP/3 + RFC 6455 WebSocket + SSE + MOQT + durable actors, and **Redis / Valkey / BullMQ** drivers.
- **Built for Human + AI Co-Engineering:** Zero macros, canonical formatting (`mulk fmt`), `--diag=json` diagnostics, `mulk mcp` server, and Stage-2 verified self-hosting (`mulk selfhost`).

---

## Official IDE Features (`mulk-lang` `v0.3.0`)

| Feature | Powered By | What You Get Inside Antigravity / VS Code / Cursor |
| :--- | :--- | :--- |
| **Live Diagnostics** | `mulk-lsp` | Instant red/yellow squiggles for ownership (`E0301`–`E0304`), SI units (`E0310`), tensors (`E0312`), frames (`E0313`), WCET (`E0401`–`E0407`), capabilities (`E0501`), secret leaks (`E0510`), ORM SQL/BOLA/N+1 (`E0601`–`E0605`), and routes (`E0701`–`E0702`). |
| **IntelliSense Completion** | `mulk-lsp` | Context-aware suggestions for `import std.*`/`mulk.*`, `@` attributes, `allow: [...]` HAL caps, `500.us` SI units, `Channel.tryRecv`, checked arithmetic, BullMQ/Redis/MongoDB/DynamoDB/VectorDB/WebSocket/SSE APIs, and domain snippets. |
| **Signature Help** | `mulk-lsp` | Live parameter hints & active-argument tracking (`(`, `,`) across local/imported functions and stdlib/crypto/ORM/queue/cloud APIs. |
| **Inlay Type & Unit Hints** | `mulk-lsp` | Automatic inline `: Radians`, `: NewtonMeters`, `: StaticArena`, `: Channel`, `: Muid<T>`, `: Text`, and scalar hints on untyped `let`/`var` bindings (`mulk.lsp.inlayHints`). |
| **Inline CodeLens Actions** | `mulk-lsp` | One-click `Run Task`, `Check`, `Run Test`, `OpenAPI 3.1`, `Serve`, and `Verify Schema` actions directly above declarations (`mulk.lsp.codeLens`). |
| **Rich Markdown Hover** | `mulk-lsp` | Inspect signatures, `memory:` / `allow:` policies, `@abi(stable)` / `@tenantScoped` / `@systemAdmin` tags, `Muid` PQ identity notes, SI units, and **Zero-Trust Secret** taint warnings. |
| **Definition, References & Rename** | `mulk-lsp` | Jump to local & cross-module declarations, find all word-boundary token references (`Shift+F12`), and safely rename symbols across `.mlk` files (`F2`). |
| **Outline & Formatting** | `mulk-lsp` / `mulk fmt` | Hierarchical document symbols (`record`, `enum`, `trait`, `impl` methods, `route`, `test`, `task`) + zero-config canonical formatting. |
| **Zero-Trust Quick Fixes** | `mulk-lsp` | Targeted Quick Fixes adding missing capabilities to the enclosing `allow: [...]` (`[E0501]`) or annotating `@systemAdmin` (`[E0602]`). |
| **`MulkDbg` Debugger** | `mulk dap` | Security-aware DAP debugging with breakpoints, stack inspection, and automatic **`<REDACTED: secret>`** masking. |
| **Command Palette Actions** | `mulk` CLI | `Run`, `Check`, `Lint`, `Test File`, `Format Check`, `Security & WCET Audit`, `Toolchain Doctor`, `Run CI Gate`, `Verify/Diff/Migrate DB`, `OpenAPI 3.1`, `Serve`, `Restart Language Server`, and `Verify Stage-2 Self-Hosting`. |
| **Code Snippets** | `snippets/` | Templates: `task`, `rt`, `func`, `abi`, `record`, `table`, `muid`, `orm`, `sql`, `mongo`, `dynamo`, `vectordb`, `route`, `ws`, `sse`, `test`, `dotenv`, `redis`, `bullmq`, `enum`, `aead`, `iot`, `tensor`, `infra`, `sigv4`. |

---

## Quick Example: Safe Real-Time + Edge AI + Crypto in 15 Lines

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
    let torque = angle * stiffness          // checked: NewtonMeters (14.7 Nm)
    send torque to canBus
    let sealed = encrypt(torque, using: secret deviceKey)
    send sealed to radio
}
```

---

## Measured Benchmarks & Verification

- **2 kHz Hard Real-Time Control Loop (`mulk bench`):** `0 ns` P50 · `42 ns` P99 · `19.9 ns` jitter vs C/pthread ROS 2 baseline (`83 ns` P50 · `166 ns` P99).
- **Zero-Heap `mulk.schema` Throughput (`--release`):** ~5.3M JSON Schema validations/sec · ~12.9M dual Form+`@wire` pairs/sec · ~285M constant-time `ctSelect`+AEAD ops/sec.
- **Verification Coverage:** Stage-0 workspace & adversarial tests (`architect_probes` 29/29, `dod_v01` 48/48, `mulk_lsp` 6/6) · `70/70` example files (4-tier curriculum, 7 domain blueprints & 6 multi-module projects) passing `mulk ci examples` · `9/9` native `tests/*.mlk` suites · `42/42` `guarantee_rover/verify.sh` proofs.

---

## Requirements & Setup

1. Install the **`mulk`** CLI and **`mulk-lsp`** server from source (automatically links Antigravity IDE, VS Code & Cursor):
   ```bash
   ./scripts/install.sh --from-source
   ```
2. Reload your IDE window (`Cmd+Shift+P` → `Developer: Reload Window`) and open any `.mlk` file.
3. Optional custom binary paths in IDE `settings.json`:
   ```json
   {
     "mulk.lsp.path": "mulk-lsp",
     "mulk.cli.path": "mulk"
   }
   ```

---

## Learning Resources & Documentation

- **[Project README](../../README.md)** — Overview, architecture, benchmarks, and install guide
- **[Zero-to-Hero Handbook](../../docs.md)** — Complete learning path with C++20/ROS2, Rust, Zig, Go, Python & TypeScript comparisons
- **[The Mulk Book](../../book/README.md)** — Edition `2027` LTS chapters & migration guides
- **[70 Workspace Examples & 6 Demo Projects](../../examples/README.md)** — Progressive 4-tier curriculum (`01_basics`..`04_enterprise`), 7 dedicated domain blueprints (`05_domains/` covering Web Framework, Databases, Queues/BullMQ, IoT, AI, Infra & Cloud), FinTech Clearing Hub, Autonomous Drone Fleet, AI RAG Gateway, Hybrid NoSQL+VectorDB App, Web Search & Fetch Engine, and `guarantee_rover`

---

**Founder:** Tayyab Mughal (Pakistan) · **Dedicated To:** Issa Mughal · **Sponsors:** [SadaSend](https://www.sadasend.com) & [DataDaur](https://www.datadaur.com)
