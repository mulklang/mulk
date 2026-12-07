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
- **Zero-Heap Schemas, ORM, `MUID-256 PQ` & Full-Stack Data:** Compiled `mulk.schema` validation (JSON, Form, `.env`, `@wire`, OpenAPI 3.1), native `std.id` Post-Quantum **`MUID-256 PQ`** & **`MUID-128s`** (`Muid<T>` phantom safety), compile-time **`mulk.db`** ORM (`libsqlite3` via `dlopen`, PG Wire v3 binary protocol, Arrow C Data Interface, lock-free C11 pool, `[E0601]`–`[E0605]`), **`mulk.web`** HTTP/3 + RFC 6455 WebSocket + SSE (`text/event-stream`) + MOQT + durable actors, and **Redis / Valkey / BullMQ** drivers.
- **Built for Human + AI Co-Engineering:** Zero macros, canonical formatting (`mulk fmt`), `--diag=json` diagnostics, `mulk mcp` server, and Stage-2 verified self-hosting (`mulk selfhost`).

---

## Official IDE Features (`mulk-lang` `v0.2.0`)

| Feature | Powered By | What You Get Inside Antigravity / VS Code / Cursor |
| :--- | :--- | :--- |
| **Live Diagnostics** | `mulk-lsp` | Instant red/yellow squiggles for ownership (`E0301`–`E0304`), SI units (`E0310`), tensors (`E0312`), frames (`E0313`), WCET (`E0401`–`E0407`), capabilities (`E0501`), secret leaks (`E0510`), ORM SQL/BOLA/N+1 (`E0601`–`E0605`), and routes (`E0701`–`E0702`). |
| **IntelliSense Completion** | `mulk-lsp` | Context-aware suggestions for `import std.*`/`mulk.*`, `allow: [...]` HAL caps (`db`, `db.only(...)`, `clock`), `500.us` SI units, `Muid` / `muidNewFor`, `table record`, `StaticArena`/`Channel`, and snippets. |
| **Rich Markdown Hover** | `mulk-lsp` | Inspect signatures, `memory:` / `allow:` policies, `@abi(stable)` / `@tenantScoped` / `@systemAdmin` tags, `Muid` PQ identity notes, SI units, and **Zero-Trust Secret** taint warnings. |
| **Go-to-Definition & Outline** | `mulk-lsp` | Jump straight to `func`, `task`, `record`, `table record`, `enum`, `trait`, parameter, and local declarations; browse full document symbols in the Outline & Breadcrumbs bar. |
| **Canonical Formatting** | `mulk fmt` | Format `.mlk` files cleanly in-memory (`Shift+Option+F` / Format Document). |
| **Zero-Trust Quick Fixes** | `mulk-lsp` | Automatic **Quick Fix** (`Add <cap> to allow: [...]`) on `[E0501]` capability diagnostics. |
| **`MulkDbg` Debugger** | `mulk dap` | Security-aware DAP debugging with breakpoints, stack inspection, and automatic **`<REDACTED: secret>`** masking. |
| **Editor Commands & Run (`▶`)** | `mulk` CLI | Built-in `Mulk: Run Current File`, `Check Current File`, `Lint Current File`, `Run Examples Suite`, `Verify/Diff/Migrate DB`, `Generate OpenAPI 3.1`, `Verify Stage-2 Self-Hosting`, plus status bar shield indicator. |
| **Code Snippets** | `snippets/` | Ready-to-use templates: `task`, `rt`, `func`, `abi`, `record`, `table`, `muid`, `orm`, `sql`, `route`, `test`, `dotenv`, `redis`, `bullmq`. |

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
    let sealed = encrypt torque with secret deviceKey
    send sealed to radio
}
```

---

## Measured Benchmarks & Verification

- **2 kHz Hard Real-Time Control Loop (`mulk bench`):** `0 ns` P50 · `42 ns` P99 · `19.9 ns` jitter vs C/pthread ROS 2 baseline (`83 ns` P50 · `166 ns` P99).
- **Zero-Heap `mulk.schema` Throughput (`--release`):** ~5.3M JSON Schema validations/sec · ~12.9M dual Form+`@wire` pairs/sec · ~285M constant-time `ctSelect`+AEAD ops/sec.
- **Verification Coverage:** `166` passing Rust workspace tests · `27/27` real-world examples passing `mulk ci` · `7` native `tests/*.mlk` suites · `Stage-2 == Stage-3` byte-for-byte self-hosting verified (`mulk selfhost`).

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
- **[The Mulk Book](../../book/README.md)** — Edition `2026` LTS chapters & migration guides
- **[27 Workspace Examples](../../examples/README.md)** — Robotics, `mulk.db` ORM, `MUID-256 PQ` (`std.id`), `mulk.web` (HTTP, RFC 6455 WebSocket & SSE), SocketCAN-FD/EtherCAT, ADAS, Medical, FinTech, Edge NPU, HTTP/3, `.env` + Redis/Valkey/SQLite/PostgreSQL/BullMQ, `@abi(stable)`

---

**Founder:** Tayyab Mughal (Pakistan) · **Dedicated To:** Issa Mughal · **Sponsors:** [SadaSend](https://www.sadasend.com) & [DataDaur](https://www.datadaur.com)
