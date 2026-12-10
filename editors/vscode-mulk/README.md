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

## Official IDE Features (`mulk-lang` `v0.4.0`)

| Feature | Powered By | What You Get Inside Antigravity / VS Code / Cursor |
| :--- | :--- | :--- |
| **Live Diagnostics** | `mulk-lsp` | Instant red/yellow squiggles for ownership & heap lifetimes (`E0301`–`E0304`), SI & affine temperature units (`E0310`–`E0311`), tensors (`E0312`), frames (`E0313`), WCET (`E0401`–`E0408`), capabilities (`E0501`), secret/closure/container taint (`E0510`), ORM SQL/BOLA/N+1 (`E0601`–`E0605`), and routes (`E0701`–`E0702`). |
| **Super-Intelligent Completion** | `mulk-lsp` | Context-aware suggestions for `import std.*`/`mulk.*`, `@` attributes, `memory:` (`noHeap`/`arena`/`heap`), `allow: [...]` HAL caps (`gpu0`, etc.), unit suffixes (`.degC`, `.degF`, `.DeltaC`, `.K`, `.us`, `.rad`), `Own.`/`List.`/`Map.`/`Set.`/`Lock.`/`ReadWrite.`/`Atomic.` constructors, receiver-type-narrowed `.` methods & record fields, checked arithmetic, and TLS 1.3 data URIs. |
| **Signature Help & Inlay Hints** | `mulk-lsp` | Live parameter hints `(`, `,` plus automatic inline `: TempC`, `: Own<T>`, `: List<T>`, `: Lock<T>`, `: fn(...) -> ...`, `: Radians`, `: StaticArena`, `: Channel`, `: Muid<T>`, and `: Text` hints (`mulk.lsp.inlayHints`). |
| **Inline CodeLens Actions** | `mulk-lsp` | One-click `Run Task`, `Check`, `Audit`, `Run Test`, `OpenAPI 3.1`, `Serve`, `Serve TLS 1.3`, and `Verify Schema` actions directly above declarations (`mulk.lsp.codeLens`). |
| **Semantic Highlighting, Folding & Symbols** | `mulk-lsp` | Semantic token highlighting (`secret` variables, unit literals, `@attributes`, types, functions), structural code folding (`always`/`onFail`/blocks & nested `/* ... */` comments), breadcrumbs, and `Cmd+T` workspace symbols (`mulk.lsp.semanticTokens`). |
| **Rich Markdown Hover & Navigation** | `mulk-lsp` | Local inferred types on `let`/`var`, generic `<T>` + `where` constraints, `Own<T>`/`always`/`onFail`/`Lock<T>`/`TempC` docs, cross-module Go-to-Definition, Find All References (`Shift+F12`), and safe Symbol Rename (`F2`). |
| **Canonical Formatting & Quick Fixes** | `mulk-lsp` / `mulk fmt` | Zero-config canonical formatting + instant Quick Fixes adding missing capabilities (`[E0501]`), `@systemAdmin` (`[E0602]`), or switching non-realtime `memory: noHeap` -> `memory: heap` (`[E0401]`/`[E0404]`). |
| **`MulkDbg` Debugger** | `mulk dap` | Security-aware DAP debugging with breakpoints, stack inspection, and automatic **`<REDACTED: secret>`** masking. |
| **Command Palette Actions** | `mulk` CLI | `Run`, `Check`, `Lint`, `Test File`, `Format Check`, `Security & WCET Audit`, `Build & Emit LLVM IR`, `Generate Dockerfile & Compose`, `Toolchain Doctor`, `Run CI Gate`, `Verify/Diff/Migrate DB`, `OpenAPI 3.1`, `Serve (Keep-Alive / Workers / JSON Logs)`, `Serve TLS 1.3 (HTTPS)`, `Restart LSP`, and `Verify Stage-2 Self-Hosting`. |
| **Code Snippets** | `snippets/` | Templates: `task`, `rt`, `func`, `abi`, `record`, `table`, `muid`, `orm`, `sql`, `mongo`, `dynamo`, `vectordb`, `route`, `ws`, `sse`, `tls`, `own`, `always`, `onfail`, `list`, `map`, `lock`, `atomic`, `where`, `fn`, `temp`, `test`, `dotenv`, `redis`, `bullmq`, `enum`, `aead`, `iot`, `tensor`, `infra`, `sigv4`. |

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
- **Verification Coverage:** Stage-0 workspace & adversarial tests (`architect_probes`, `dod_v01`, `mulk_lsp` workspace tests) · every example passing `mulk ci examples` · native `tests/*.mlk` suites · `guarantee_rover/verify.sh` proofs & LLVM differential parity. Per-release results are in [CHANGELOG.md](../../CHANGELOG.md).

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
- **[The Mulk Book](../../book/README.md)** — Edition `2027` chapters & migration guides
- **[Workspace Examples & Demo Projects](../../examples/README.md)** — Progressive 4-tier curriculum (`01_basics`..`04_enterprise`), 7 dedicated domain blueprints (`05_domains/` covering Web Framework, Databases, Queues/BullMQ, IoT, AI, Infra & Cloud), FinTech Clearing Hub, Autonomous Drone Fleet, AI RAG Gateway, Hybrid NoSQL+VectorDB App, Web Search & Fetch Engine, and `guarantee_rover`

---

**Founder:** Tayyab Mughal (Pakistan) · **Dedicated To:** Issa Mughal · **Sponsors:** [SadaSend](https://www.sadasend.com) & [DataDaur](https://www.datadaur.com)
