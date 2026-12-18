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

## Official IDE Features (`mulk-lang` `v0.7.2`)

| Feature | Powered By | What You Get Inside Antigravity / VS Code / Cursor |
| :--- | :--- | :--- |
| **Live Diagnostics** | `mulk-lsp` | Instant red/yellow squiggles for ownership & heap lifetimes (`E0301`–`E0304`), SI & affine temperature units (`E0310`–`E0311`), tensors (`E0312`), frames (`E0313`), WCET & `@wcet` FFI bounds (`E0401`–`E0408`), capabilities (`E0501`), secret/closure/container taint (`E0510`), ORM SQL/BOLA/N+1 (`E0601`–`E0605`), and routes (`E0701`–`E0702`). |
| **Predictive Inline Completions** | `mulk-lsp` | Ghost-text predictions (`mulk/predictCompletion`, `mulk.lsp.inlinePredictions`) for `always { <var>.free() }` cleanup blocks, `encrypt(..., using: <secretKey>)`, `parse`/`check`/`tryParse(<Record>, from: payload)` & `conn.scoped(to: <tenant>).from(<Table>)` ORM chains, exhaustive enum `match` arms, `task` header scaffolds, and `@wcet`/`E0510` fixes. |
| **Super-Intelligent Completion** | `mulk-lsp` | Context-aware suggestions for `import std.*`/`mulk.*`, `@` attributes (`@wcet`, `@mmio`, `@abi`, ORM), `memory:` (`noHeap`/`arena`/`heap`), `allow: [...]` HAL caps (`ffi`, `gpu0`, etc.), unit suffixes (`.degC`, `.degF`, `.DeltaC`, `.K`, `.us`, `.rad`), `Own.`/`List.`/`Map.`/`Set.`/`Bytes.`/`Lock.`/`ReadWrite.`/`Atomic.` namespaces, receiver-type-narrowed `.` methods (`wrappingAdd`, `addInt`, `addStr`, `addByte`, ORM chains) & record fields, contextual `parse(`/`.from(` record/table candidates, RT telemetry (`rtTicks`, `rtP99JitterNs`, `lockMemory`), FIPS 202/203/204 `std.crypto.pq` `Bytes` APIs (`mlkem768KeyGen`/`Encaps`/`Decaps`, `mldsa65KeyGen`/`Sign`/`Verify`, `pqBytesCtEq`), and TLS 1.3 data URIs. |
| **Signature Help & Inlay Hints** | `mulk-lsp` | Live parameter hints `(`, `,` plus automatic inline `: TempC`, `: Kelvin`, `: Own<T>`, `: List<T>`, `: Lock<T>`, `: Bytes`, `: MlKem768KeyPair`, `: MlKem768Encapsulation`, `: MlDsa65KeyPair`, `: fn(...) -> ...`, `: Radians`, `: StaticArena`, `: Channel`, `: Muid<T>`, `: f64` (`toCelsius`), `: i64` (`rtTicks`, `rtP99JitterNs`, `rtOverruns`), `: bool` (`withinOk`, `mlkem768SelfTest`, `mldsa65Verify`), and `: Text` hints (`mulk.lsp.inlayHints`). |
| **Inline CodeLens Actions** | `mulk-lsp` | One-click `Run Task`, `Profile` (`mulk profile`), `Check`, `Audit`, `Run Test`, `Play WASI`, `Bench`, `Simulate`, `GPU Kernels`, `OpenAPI 3.1`, `Serve`, `Serve TLS 1.3`, and `Verify Schema` actions directly above declarations (`mulk.lsp.codeLens`). |
| **Semantic Highlighting, Folding & Symbols** | `mulk-lsp` | Semantic token highlighting (`//!`/`///` doc comments, `secret` variables, unit literals, `@attributes`, types, functions), structural code folding (`always`/`onFail`/blocks & nested `/* ... */` comments), breadcrumbs, and `Cmd+T` workspace symbols (`mulk.lsp.semanticTokens`). |
| **Rich Markdown Hover & Navigation** | `mulk-lsp` | `///`/`//!` docstrings with `# Parameters`/`# Security`/`# Returns`, local inferred types on `let`/`var`, generic `<T>` + `where` constraints, `rtTicks`/`mlkem768SelfTest` docs, cross-module Go-to-Definition, Type Definition, Document Highlights, Call & Type Hierarchy, Selection Range, Linked Editing, Find All References (`Shift+F12`), Organize Imports, and safe Symbol Rename (`F2`). |
| **Canonical Formatting & Quick Fixes** | `mulk-lsp` / `mulk fmt` | Zero-config canonical formatting + instant Quick Fixes for missing capabilities (`[E0501]`), `@wcet(ns: 1000)` on C imports (`[E0407]`), `@systemAdmin` (`[E0602]`), secret sink encryption (`[E0510]`), non-realtime heap switches (`[E0401]`/`[E0404]`), affine temperature conversions (`[E0311]`), `StaticArena` / real-time recovery (`[E0402]`), and tensor shape/unit hints (`[E0314]`). |
| **`MulkDbg` Debugger** | `mulk dap` | Security-aware multi-file DAP debugging (`F5` zero-config & `configurationSnippets`) with conditional, hit-count, logpoint, function & trap breakpoints, expandable `Record`/`List`/`Map` inspection, live `setVariable`/Watch expressions, inline variable values, and automatic **`<REDACTED: secret>`** masking (`allowSecrets` opt-in). |
| **Live Inspectors, Testing & Tasks** | `mulk-lsp` / CLI | Activity Bar `mulk-explorer` with 3 live TreeViews (`Project & Symbols`, `Security, Taint & Capabilities`, `Real-Time, Memory & Targets`), interactive Architecture & Security Dashboard Webview, inline security/RT decorations, native VS Code Testing Explorer (`mulkTests`), and `mulk` Build Task Provider (`$mulk` matcher). |
| **Native Markdown (`.md`) & Live Preview** | `extension.js` / `mulk md` | Live-updating native `.md` Webview preview (`mulk.mdPreview`) with TOC sidebar & clickable `▶ Run` / `✓ Check` ```` ```mulk ```` buttons, `extendMarkdownIt` built-in preview highlighting, Heading Outline, runnable snippet CodeLens, inside-fence completion, plus `mulk preview` / HTML export / check commands. |
| **Command Palette Actions** | `mulk` CLI | `Run`, `Check`, `Profile WCET & Latency`, `Lint`, `Test File`, `Format Check`, `Security & WCET Audit`, `Build --release (+ Multi-BOM)`, `Build --profile=freestanding`, `Build --emit-wasm (wasm32-wasip3)`, `Build & Emit LLVM IR / MLIR / PTX / SPIR-V / Standalone ELF`, `Inspect GPU Kernels`, `Play WASI`, `Flash Dry-Run`, `Serial Monitor`, `Quantize Model`, `Probe Hardware`, `Bindgen C Header`, `Simulate`, `Benchmark`, `Generate/Check/Test API Docs`, `Generate Dockerfile & Compose`, `Toolchain Doctor`, `Run CI Gate`, `Verify/Diff/Migrate DB`, `OpenAPI 3.1`, `Serve / Serve TLS 1.3`, `Restart LSP`, and `Verify Stage-2 Self-Hosting` (plus `mulk.compiler` & `mulk.flash.board` settings). |
| **Code Snippets** | `snippets/` | Templates: `task`, `rt`, `rttelemetry`, `wcet`, `pqc`, `pqcbytes`, `kernelgemm`, `throwsfn`, `func`, `abi`, `record`, `table`, `muid`, `orm`, `sql`, `mongo`, `dynamo`, `vectordb`, `route`, `ws`, `sse`, `tls`, `own`, `always`, `onfail`, `list`, `map`, `lock`, `atomic`, `atomicwrap`, `where`, `fn`, `temp`, `test`, `dotenv`, `redis`, `bullmq`, `enum`, `aead`, `iot`, `tensor`, `infra`, `sigv4`. |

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

- **2 kHz Hard Real-Time Control Loop (`400 × 500 µs` on Apple Silicon XNU `THREAD_TIME_CONSTRAINT_POLICY`):** `0.0 µs` `p99` jitter (`199.500 ms` median across 20 runs) vs C (`123.0 µs`), Rust (`127.8 µs`), and Go (`77.1 µs`).
- **HTTP/1.1 Keep-Alive Throughput:** `138,136.2 req/s` (`p99 = 2.097 ms`, `err = 0`, `3.09 MB` peak RSS) across open-loop concurrency `10,000`.
- **Cryptography & Zero-Heap Formats (`--release`):** `1,765,466.6 ops/s` (`400k` HS256 JWT sign/verify + `400k` SHA-256) and `12,153,267.3 ops/s` JSON extraction.
- **Verification Coverage:** `stage0` workspace test suites (`architect_probes`, `dod_v01`, `mulk_lsp`), every example passing `mulk ci examples`, native `tests/*.mlk` suites, `guarantee_rover/verify.sh` (114 checks), and byte-for-byte Stage-2/Stage-3 self-hosting parity (`mulk selfhost`). Extension history lives in `editors/vscode-mulk/changelogs.md`; compiler/toolchain history is in [CHANGELOG.md](https://github.com/mulklang/mulk/blob/master/CHANGELOG.md).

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

- **[Project README](https://github.com/mulklang/mulk/blob/master/README.md)** — Overview, architecture, benchmarks, and install guide
- **[Zero-to-Hero Handbook](https://github.com/mulklang/mulk/blob/master/docs.md)** — Complete learning path with C++20/ROS2, Rust, Zig, Go, Python & TypeScript comparisons
- **[The Mulk Book](https://github.com/mulklang/mulk/blob/master/book/README.md)** — Edition `2027` chapters & migration guides
- **[Workspace Examples & Demo Projects](https://github.com/mulklang/mulk/blob/master/examples/README.md)** — Progressive curriculum (`01_basics`..`04_enterprise`), domain blueprints (`05_domains/`), FinTech Clearing Hub, Autonomous Drone Fleet, AI RAG Gateway, Hybrid NoSQL+VectorDB App, Web Search & Fetch Engine, and `guarantee_rover`

---

**Founder:** Tayyab Mughal (Pakistan) · **Dedicated To:** Issa Mughal · **Sponsors:** [SadaSend](https://www.sadasend.com) & [DataDaur](https://www.datadaur.com)
