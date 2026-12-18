<p align="center">
  <img src="editors/vscode-mulk/icon.png" alt="Mulk programming language logo" width="120" height="120" />
</p>

<h1 align="center">Mulk Programming Language</h1>

<p align="center">
  <strong>A compiled, memory-safe systems language for robotics, real-time control, edge AI and zero-trust services.</strong><br/>
  No garbage collector · No ambient authority · Compile-time SI units · Checked overflow · Secret-taint tracking · Built for humans and AI coding agents
</p>

<p align="center">
  <a href="https://github.com/mulklang/mulk/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/mulklang/mulk?include_prereleases&label=release"></a>
  <a href="https://github.com/mulklang/mulk/actions/workflows/ci.yml"><img alt="CI status" src="https://github.com/mulklang/mulk/actions/workflows/ci.yml/badge.svg?branch=master"></a>
  <a href="#license"><img alt="License: Apache-2.0 or MIT" src="https://img.shields.io/badge/license-Apache--2.0%20OR%20MIT-blue"></a>
  <img alt="Platforms: macOS arm64, Linux x86_64 and arm64" src="https://img.shields.io/badge/platforms-macOS%20arm64%20%7C%20Linux%20x86__64%20%7C%20Linux%20arm64-lightgrey">
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#kickstart-your-first-mulk-program-in-10-minutes">Kickstart</a> ·
  <a href="#learn-mulk-step-by-step-basic--enterprise">Learn</a> ·
  <a href="docs.md">Handbook</a> ·
  <a href="course/README.md">Course</a> ·
  <a href="spec/">Spec</a> ·
  <a href="examples/README.md">Examples</a> ·
  <a href="SKILLS.md">AI Agent Guide</a> ·
  <a href="#faq">FAQ</a>
</p>

---

## What is Mulk?

**Mulk is an open-source, compiled systems programming language (file extension `.mlk`) for software that must be fast, predictable and safe at the same time:** robot and drone controllers, industrial and medical devices, edge AI inference, and zero-trust backend services. Mulk compiles to native code through C17 (with `-Wall -Wextra -Werror`) or LLVM, has no garbage collector, and checks timing, memory and security rules at compile time.

Every `func` and `task` declares in its signature what it may do: its timing budget (`every: 500.us`), its memory policy (`memory: noHeap`) and the exact hardware or OS capabilities it may touch (`allow: [canBus, console]`). The compiler rejects code that breaks those promises.

**Key facts**

| | |
| :--- | :--- |
| **Paradigm** | Compiled, statically typed, ownership-based (`read` / `edit` / `take`), no GC |
| **Compiler** | `mulk` (pure-Mulk Stage-2 default when `compiler/` is present; Rust Stage-0 bootstrap fallback), backends: C17, LLVM IR, MulkIR; extra emitters for MLIR, PTX, SPIR-V, WASM |
| **Safety by default** | Pure functions (`allow: []`), checked integer overflow, exhaustive `match`, `secret` data taint, SI-unit and frame checking |
| **Real-time** | `every:` periodic tasks, `memory: noHeap` / `arena` / `heap`, WCET contracts on FFI (`@wcet`) |
| **Tooling** | Formatter, linter, test runner, LSP + VS Code extension, SBOM / audit output, MCP server for AI agents |
| **Platforms** | Prebuilt for macOS arm64, Linux x86_64, Linux arm64. Builds from source elsewhere ([status](#platform-support)) |
| **Status** | `0.1.0-alpha.6` — early alpha. Language and APIs may still change |
| **License** | Apache-2.0 or MIT, at your choice |

---

## Install

You need a **C compiler** (`clang` or `gcc`) on your `PATH`: Mulk compiles your program to C and then to a native binary.

- **macOS:** `xcode-select --install`
- **Ubuntu / Debian:** `sudo apt install clang` (or `build-essential`)

### Option 1 — One-line installer (macOS arm64, Linux x86_64 / arm64)

```bash
curl -fsSL https://raw.githubusercontent.com/mulklang/mulk/master/scripts/install.sh | bash
```

This downloads the latest release for your platform, **verifies its SHA-256 checksum** (the install stops if the checksum is missing or wrong), and installs `mulk`, `mulk-lsp` and the standard library into `~/.mulk`. Then open a new terminal, or run:

```bash
source ~/.mulk/env
```

Pin a version with `MULK_VERSION=v0.1.0-alpha.6`, or install elsewhere with `--prefix <dir>`. Remove everything later with `mulk uninstall`.

### Option 2 — Download a release manually

Pick your file from the [latest release](https://github.com/mulklang/mulk/releases/latest):

| Platform | File |
| :--- | :--- |
| macOS, Apple Silicon | `mulk-<version>-aarch64-apple-darwin.tar.gz` |
| Linux x86_64 | `mulk-<version>-x86_64-unknown-linux-gnu.tar.gz` or the `amd64` `.deb` |
| Linux arm64 | `mulk-<version>-aarch64-unknown-linux-gnu.tar.gz` or the `arm64` `.deb` |

Each file has a matching `.sha256`. Verify, unpack and run — the archive works in place, no install step needed:

```bash
shasum -a 256 -c mulk-0.1.0-alpha.6-aarch64-apple-darwin.tar.gz.sha256
tar xzf mulk-0.1.0-alpha.6-aarch64-apple-darwin.tar.gz
./mulk-0.1.0-alpha.6-aarch64-apple-darwin/bin/mulk --version
```

On Debian or Ubuntu, install the `.deb` instead (puts `mulk` in `/usr/local/bin`):

```bash
sudo apt install ./mulk_*_amd64.deb
```

### Option 3 — Build from source (any platform with Rust)

Requires the [Rust toolchain](https://rustup.rs) and a C compiler.

```bash
git clone https://github.com/mulklang/mulk.git
cd mulk
./scripts/install.sh --from-source
source ~/.mulk/env
```

Or build without installing:

```bash
cargo build --manifest-path stage0/Cargo.toml --workspace --release
./stage0/target/release/mulk run examples/hello.mlk
```

### Check your setup

```bash
mulk --version   # mulk 0.1.0-alpha.6
mulk doctor      # reports C compiler, LLVM, std library and hardware tooling
```

---

## Kickstart: your first Mulk program in 10 minutes

Every command and output below was run against the `0.1.0-alpha.6` release.

### 1. Create a project

```bash
mulk new my_robot
cd my_robot
```

This creates `Mulk.toml` (project and security policy), `Mulk.lock`, `.env` and `src/main.mlk`.

### 2. Run it

```bash
mulk run src/main.mlk
```

```text
Hello from my_robot (Edition 2027 LTS)
```

### 3. Write a function, a task and a test

Replace `src/main.mlk` with:

```mlk
module my_robot

import hal.{console}

// Pure function: no I/O allowed, no heap.
func clampSpeed(rpm: i64) -> i64
    memory: noHeap
    allow: []
{
    if rpm > 3000 {
        return 3000
    }
    return rpm
}

task main
    memory: noHeap
    allow: [console]
{
    let requested = 4200
    send clampSpeed(requested) to console
}

test "speed is clamped to 3000"
{
    assertEq(clampSpeed(4200), 3000)
    assertEq(clampSpeed(1200), 1200)
}
```

- `func` is a function. `allow: []` means it performs no I/O at all; `memory: noHeap` means it never allocates.
- `task` is an entry point or scheduled job. It must list every capability it uses — here only `console`.
- `send value to console` is how output happens: through a declared capability, never a hidden global.

### 4. Check, run and test

```bash
mulk fmt --check src/main.mlk   # canonical formatting (use `mulk fmt` to fix)
mulk check src/main.mlk         # types, capabilities, units, secrets, real-time rules
mulk run src/main.mlk           # [console] 3000
mulk test src                   # test result: ok. 1 passed; 0 failed
```

### 5. See the compiler protect you

Add this function above `task main`, and change the last line of `main` to `send sneaky(clampSpeed(requested)) to console`:

```mlk
// fragment: rejected on purpose (E0501)
func sneaky(x: i64) -> i64
    allow: []
{
    send x to console
    return x
}
```

```text
$ mulk check src/main.mlk
error[E0501]: undeclared capability `console` accessed inside func `sneaky`
  --> src/main.mlk:19:15
      |
   19 |     send x to console
      |               ^^^^^^^
   = help: grant permission via `allow: [console]`
```

A function cannot quietly do I/O, touch hardware or leak a `secret`: the permission must be in its signature, where reviewers and AI agents can see it.

### 6. Build a release binary

```bash
mulk build --release src/main.mlk -o robot
./robot   # [console] 3000
```

`--release` also writes a CycloneDX SBOM, a capability audit, a Multi-BOM and build provenance next to the binary (`robot.cdx.json`, `robot.audit.json`, …).

### 7. Set up your editor

Install the **Mulk Programming Language** extension for VS Code, Cursor or other VS Code-compatible editors from [editors/vscode-mulk](editors/vscode-mulk/README.md). It uses `mulk-lsp` for diagnostics, hover and formatting.

### Where next?

1. Work through [examples/01_basics](examples/01_basics/) → [04_enterprise](examples/04_enterprise/) (table below).
2. Read the [Zero-to-Hero Handbook](docs.md) for the full language.
3. Take the [Mulk Professional Engineer Course](course/README.md), with graded [labs](course/labs/README.md).
4. Look up error codes in [SKILLS.md §5](SKILLS.md) (diagnostic → fix table).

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

### Progressive Learning Track

| Stage | What You Master | Runnable Folder | Quick Verify |
| :--- | :--- | :--- | :--- |
| **1. Basics** | `let`/`var`, pure `func`, `for`/`while`, `record` + `impl`, `enum`/`T?`/`match` | [examples/01_basics/](examples/01_basics/) (5 lessons) | `mulk test examples/01_basics` |
| **2. Intermediate** | `read`/`edit`/`take` ownership, `requires:`/`ensures:`, SI units & frames, `<T>` & `trait`, `secret` + AEAD | [examples/02_intermediate/](examples/02_intermediate/) (5 lessons) | `mulk test examples/02_intermediate` |
| **3. Advanced** | `every: 500.us` + `StaticArena`, `Channel` + `parallel`/`race`/`within`, `Tensor<[R,C]>`, zero-heap `mulk.schema` | [examples/03_advanced/](examples/03_advanced/) (4 lessons) | `mulk test examples/03_advanced` |
| **4. Enterprise** | `.env` + JWT + `Muid<T>` gateway, `@tenantScoped` `mulk.db` ORM + `SAVEPOINT`/`@outbox`, 2 kHz Physical AI + WAL | [examples/04_enterprise/](examples/04_enterprise/) (3 lessons) | `mulk test examples/04_enterprise` |
| **5. Domain Blueprints** | **Mulk Web Framework**, **Databases** (SQL/PG/Mongo/Vector), **Queues/BullMQ**, **IoT**, **AI**, **Infra**, **Cloud** | [examples/05_domains/](examples/05_domains/) (7 guides) | `mulk test examples/05_domains` |

> The examples live in the repository, so clone it first (`git clone https://github.com/mulklang/mulk.git`). For architecture tables and API walkthroughs of Web, Databases, Queues, IoT, AI, Infra & Cloud, see [docs.md §10](docs.md#10-domain-architecture-guides-web-framework-databases-queuesbullmq-iot-ai-infra--cloud).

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
| **Hard Real-Time Determinism** | Manual discipline; mutex/heap spikes | `#![no_std]` + manual discipline | Unsuitable (GC / GIL / dynamic runtime) | **`every:` + `memory: noHeap` verified (`[E0401]`–`[E0408]`)** |
| **Ambient OS Authority** | Full process privileges | Full process privileges + `build.rs` | Full process privileges | **Zero ambient authority (`allow: [...]`, deps `allow = []`)** |
| **Secret Side-Channel Flow** | Manual (`explicit_bzero`) | Manual crates; branches allowed | Not statically tracked | **Compile-time `secret` taint (`[E0510]`) + `ctSelect` + `declassify`** |
| **Physical Units & Frames** | Heavy template libraries | Verbose wrapper crates | Runtime cost or none | **Built-in 6D SI units & coordinate frames (`[E0310]`–`[E0313]`)** |
| **Integer Overflow** | Signed overflow = UB | Debug trap / release wrap | Arbitrary-precision or JS float | **Checked trap by default + explicit `wrapping*`/`saturating*`/`checked*`** |
| **Human + AI Legibility** | Macros, templates, header sprawl | Lifetimes `'a`, macros, turbofish | Clean syntax, loose static proofs | **Compact keyword surface, no macros, canonical `mulk fmt`, `mulk mcp`** |

**Honest fit check:** Use Python or TypeScript for exploratory notebooks or rich browser UIs, and Rust or C++ when you need a mature ecosystem today. Choose Mulk when deterministic timing, explicit capability boundaries, physical-unit and secret-flow guarantees, or zero-trust builds matter — and you are comfortable with an alpha-stage language.

---

## Language & Compiler Guarantees

| Guarantee | What the Compiler Enforces | Diagnostics | Spec / RFC |
| :--- | :--- | :--- | :--- |
| **Capabilities & Supply Chain** | Functions pure by default (`allow: []`); transitive permission attenuation; C FFI gated on `ffi`; `allowBuildScripts = false`, `requireSignedPackages = true` in `Mulk.toml`; fail-closed `std.*`/`mulk.*` & brace imports | `E0290`, `E0306`, `E0501`–`E0504` | [spec/03](spec/03-zero-trust-security.md) |
| **Canonical `std/` Trust & AEAD Crypto** | `@declassifies` restricted exclusively to toolchain `std/` root; `encrypt`/`decrypt` use 24-byte-nonce XChaCha20-Poly1305 (`_Atomic` seq + OS CSPRNG) & RFC 5869 HKDF-SHA256; integer keys & raw `secret` sinks/branches rejected | `E0308`, `E0510` | [spec/05 §4](spec/05-arithmetic-and-overflow.md) |
| **Checked Arithmetic & Literal Bounds** | Strict `bool` for `if`/`while`/`&&`/`\|\|`/`!`; compile-time literal range checking (`i8`..`u64`, `Port`, record fields, enums, arrays); runtime signed/narrowing/division traps; explicit `wrapping*`/`saturating*`/`checked*` | `E0308`, `runtime panic` | [spec/05](spec/05-arithmetic-and-overflow.md) |
| **Ownership, Exhaustiveness & Cleanup** | Linear `take`, exclusive `edit`, shared `read`; `Own<T>` recursive heap handles (use-after-free / double free → `E0301`, dangling borrows → `E0302`); LIFO `always` / `onFail` scope cleanup; `Option<T>`, `Result<T, E>` & generic `enum Name<T>`; capturing `fn(A) -> B` callbacks; exhaustive `match` | `E0301`–`E0304`, `E0314`–`E0316` | [spec/02](spec/02-ownership-and-mem.md), [RFC 0001](spec/rfcs/0001-match-and-enum-syntax.md), [RFC 0004](spec/rfcs/0004-heap-memory-and-own.md), [RFC 0005](spec/rfcs/0005-closures-and-effects.md) |
| **Real-Time & Memory Policies** | Explicit header `memory: noHeap \| arena \| heap` (`[E0408]`); `noHeap`/`every:` rejects `Own.new`/heap ops, unbounded loops, recursion, blocking locks/syscalls; `@wcet(ns: N)` on C FFI imports (`-Werror` default) | `E0401`–`E0408`, `E9000` | [spec/04](spec/04-robotics-and-ai.md), [RFC 0003](spec/rfcs/0003-ffi-wcet-and-channels.md), [RFC 0006](spec/rfcs/0006-containers-and-sync.md) |
| **SI Units, Frames & Tensors** | Dimensional `[L,M,T,I,Θ,A]` algebra with scale normalization (`km` -> `Meters`), spatial frames (`LidarFrame` -> `BodyFrame`), affine temperatures, and static `Tensor<[R, C], T>` shapes | `E0310`–`E0313` | [spec/04](spec/04-robotics-and-ai.md), [RFC 0002](spec/rfcs/0002-affine-units.md) |
| **Zero-Heap Boundary Schemas, ORM & Web** | Static JSON/Form/Env/`@wire` validation + Draft 2020-12 OpenAPI/JSON Schema; tenant-scoped compile-time `mulk.db` ORM (`libsqlite3`, PG Wire v3); `mulk.web` HTTP/WS/SSE | `E0317`, `E0601`–`E0605`, `E0701`–`E0702` | [docs.md §4.7 & §9](docs.md) |

---

## Benchmarks (`arm64` / Darwin · Updated 2026-12-17)

Measured on an idle host with [`benchmarks/lang-suite/run_all.py`](benchmarks/lang-suite/run_all.py) on Apple Silicon (`arm64` / Darwin, 12 logical CPUs) using median ± 95% CI (`50` startup runs, `20` runs per compute/workload suite including `10_realtime_2khz`, and `5` HTTP loadgen rounds, `err=0`), `-C target-cpu=native` / `-march=native`, and matched memory orderings under default pure-Mulk Stage-2 compilation. Full raw tables live in [`benchmarks/lang-suite/RESULTS.md`](benchmarks/lang-suite/RESULTS.md) and [`results.csv`](benchmarks/lang-suite/results.csv); cross-OS Linux `x86_64`, Linux `arm64`, and macOS Apple Silicon runs are automated via [`.github/workflows/benchmarks.yml`](.github/workflows/benchmarks.yml).

| Workload | `mulk_c23` Median | Peak RSS | Throughput / Metric | Comparison Baselines |
| :--- | ---: | ---: | :--- | :--- |
| **`01_startup_cli`** (cold CLI, 33.0 KB bin) | **`3.015 ms`** | `1.66 MB` | `3.015 ± 0.203 ms` | `c` `2.908`, `go` `3.473`, `rust` `3.475`, `bun` `9.456`, `python` `20.025`, `node` `63.778 ms` |
| **`02_compute_math`** (primes + 160x160 matmul) | **`245.203 ms`** | `3.12 MB` | `mulk_llvm`: `246.360 ms` | `go` `204.197`, `bun` `237.059`, `c` `241.724`, `rust` `257.824`, `node` `459.316`, `python` `7195.764 ms` |
| **`03_collections_map`** (350x Map + List sum) | **`210.506 ms`** | `5.97 MB` | `mulk_llvm`: `227.738 ms` | `c` `233.113`, `rust` `292.766`, `bun` `319.423`, `go` `401.948`, `node` `1226.595`, `python` `1699.139 ms` |
| **`04_json_parse`** (2.5M JSON payloads) | **`204.954 ms`** | `1.83 MB` | **`12.20M ops/s`** | `rust` `217.092`, `c` `264.579`, `bun` `337.777`, `node` `1356.742`, `python` `3500.675`, `go` `3781.688 ms` |
| **`05_crypto_jwt`** (400k HS256 JWT + SHA-256) | **`222.103 ms`** | `1.66 MB` | **`1.80M ops/s`** | `go` `421.255`, `c` `441.272`, `bun` `534.427`, `node` `1428.255`, std `rust` `1637.563`, `python` `1886.076 ms` |
| **`06_sqlite_wal`** (100k inserts + 50k lookups) | **`324.978 ms`** | `7.81 MB` | `461.6k ops/s` | `node` `230.557`, `python` `297.171`, `c` `315.012`, `rust` `323.758`, `bun` `327.840 ms` |
| **`07_http_server`** (keep-alive + open@10k) | **`0.456 ms`** | `3.08 MB` | **`139,202.1 req/s`** (`p99 7.728 ms`) | `c` `137,295.9`, `rust` `137,223.3`, `go` `132,683.5`, `bun` `116,202.2`, `node` `96,951.9`, `python` `23,801.2 req/s` |
| **`08_parallel_sync`** (8 workers x 4M relaxed) | **`242.413 ms`** | `1.78 MB` | **`33.00M ops/s`** | `c` `210.411`, `rust` `211.018`, `go` `365.339`, `python` `1804.315 ms` |
| **`09_vector_ai`** (850k cosine + 4M int8 dot) | **`197.376 ms`** | `2.00 MB` | **`24.57M ops/s`** | `rust` `215.732`, `c` `232.421`, `go` `236.202`, `node` `542.289`, `bun` `571.188`, `python` `37349.234 ms` |
| **`10_realtime_2khz`** (400 ticks @ 500 us) | **`199.501 ms`** | `1.67 MB` | **`0.0 us` p99 jitter** (runtime default) | `c_rt` `0.0 us` (`THREAD_TIME_CONSTRAINT_POLICY`), `python` `223.8`, `c` `231.5`, `go` `318.1`, `rust` `524.4 us` |
| **`11_text_pipeline`** (10M formatted rows) | **`216.704 ms`** | `1.92 MB` | **`46.15M ops/s`** | `c` `214.436`, `rust` `352.305`, `go` `481.898`, `node` `622.815`, `bun` `702.745`, `python` `1587.157 ms` |
| **`12_file_io_hash`** (89.6 MB I/O + SHA-256) | **`241.764 ms`** | `1.98 MB` | `11,581.5 ops/s` | `bun` `164.010`, `c` `222.890`, `python` `226.740`, `go` `232.614`, `node` `243.915`, std `rust` `615.857 ms` |

- **Notes:** Measured on an idle host (load guard `<= 6.00` passed without override, closing `P1-49`). In `05` and `12`, `rust` uses standard-library scalar SHA-256 without external `sha2`/HW-SHA crates; in `10_realtime_2khz`, `mulk_c23` activates XNU `THREAD_TIME_CONSTRAINT_POLICY` + spin by default (matched by `c_rt`), whereas `c`/`rust`/`go` measure default sleeps.
- **Built-in Control Loop (`mulk bench --diag=json`, 1,000,000 iterations):** `mulkc` completed in `665,000 ns` (`checksum=47999055`).

---

## Essential Commands

```bash
# Check, format, lint, test, run or compile natively (C17/C23 with -Wall -Wextra -Werror)
mulk check examples/first_loop.mlk
mulk fmt --check examples/first_loop.mlk
mulk lint examples/aead_secret_gateway.mlk
mulk test tests
mulk build --release --sign-key=release.key examples/hello.mlk -o /tmp/hello_rel

# Accelerator & cross-target outputs
mulk build std/tensor/tensor.mlk --emit-llvm --emit-mlir --emit-ptx --emit-spirv -o /tmp/t
mulk build examples/hello.mlk --emit-standalone-elf --target=aarch64-linux -o /tmp/hello_a64

# AI-agent MCP server, capability / Multi-BOM audit, FFI bindings, ORM & containers
mulk audit --diag=json examples/first_loop.mlk
mulk bindgen std/units/units.mlk -o /tmp/bindings
mulk db verify examples/orm_fullstack_app.mlk
mulk docker examples/orm_web_fullstack.mlk --port=8080 --compose --systemd -o /tmp/docker_app
mulk serve examples/05_domains/01_mulk_web_framework.mlk --host=0.0.0.0 --port=8080
mulk md check README.md && mulk preview README.md --open
mulk mcp
```

Run `mulk --help` for the full list. Pass `--diag=json` to `check`, `test`, `lint`, `ci`, `audit` or `profile` for machine-readable diagnostics.

---

## Platform Support

| Platform | Prebuilt release | Build from source | Notes |
| :--- | :---: | :---: | :--- |
| macOS, Apple Silicon (arm64) | ✅ | ✅ | Primary development platform |
| Linux x86_64 (glibc) | ✅ `.tar.gz` + `.deb` | ✅ | Tested on Ubuntu 24.04 |
| Linux arm64 (glibc) | ✅ `.tar.gz` + `.deb` | ✅ | Tested on Ubuntu 24.04 |
| macOS, Intel (x86_64) | — | ✅ | No prebuilt archive yet; use Option 3 |
| Windows (MSYS2 / MinGW-w64) | — | ⚠️ Experimental | Windows CI is paused while SQLite runtime issues are fixed |
| Docker (Ubuntu 24.04) | — | ✅ | `mulk-toolchain` and non-root `mulk-runtime` images, see [docker/](docker/README.md) |

---

## For AI Coding Agents and LLMs

Mulk is designed to be written and reviewed by AI agents as well as people: one canonical format, no macros, permissions visible in every signature, and structured diagnostics.

- **[SKILLS.md](SKILLS.md)** — the operating manual for AI code agents: agent loop, hard rules, a reference program and a diagnostic → fix table.
- **[llms.txt](llms.txt)** — a short, link-rich summary of Mulk for LLMs and AI search engines.
- **`--diag=json`** — JSON diagnostics with error code, span and fix hint for `check`, `test`, `lint`, `ci` and `audit`.
- **`mulk mcp`** — a Model Context Protocol server on stdio, so MCP clients can check, build and audit Mulk code.

Recommended agent loop: edit → `mulk fmt` → `mulk check --diag=json` → fix → `mulk test` → `mulk ci`.

---

## How Mulk Is Verified

Every pull request and release must pass all of these; the exact results for each release are recorded in [CHANGELOG.md](CHANGELOG.md).

- **Stage-0 compiler:** `cargo clippy -D warnings` and every `cargo test --workspace` suite, including the `architect_probes` end-to-end suite and `dod_v01`.
- **Language suites:** native `tests/*.mlk`, `mulk ci examples` over every example (`mulk fmt --check` clean), the course lab self-check, doc-comment coverage (`mulk doc --check`) and the docs snippet gate.
- **Acceptance gate:** [`examples/guarantee_rover/verify.sh`](examples/guarantee_rover/) — positive programs, negative and trap proofs that must fail with the right diagnostic, an ASan + UBSan run, and C-vs-LLVM differential checks.
- **Release pipeline:** every tagged release runs clippy, the full test suite and the deep CI script on each platform before publishing archives, `.deb` packages and SHA-256 checksums.
- **Maturity notes:**
  - Simulated host fallbacks (`mulk_canbus_joint_angles`, `mulk_aipolicy_predict`) print explicit `simulated` notices on `stderr`.
  - `mulk debug`, `mulk sim`, `mulk flash` and `mulk play` are **`[preview]`** features. `mulk flash` links with `--board=`/`--memory-map=` presets when a cross-toolchain is installed (otherwise refuses unlinked images), emitting zero-stdio freestanding HAL calls on both `stage0` and `stage2`.
  - **C backend is the primary production target.** `--emit-llvm`, `--target=wasm32-wasip3`, and `--emit-standalone-elf` support part of the language and refuse unsupported constructs with `error[E0801]`; see [Backend support](docs.md#52a-backend-support-read-before-shipping-a-non-c-build).
  - `mulk selfhost` executes triple-stage pure-Mulk self-hosting (`stage0 -> stage1 -> stage2 == stage3`, `template_bootstrap: false`, with positive, negative and run-output parity in [`compiler/`](compiler/README.md)); `stage2` is the default compiler when `compiler/` is present (including release archives and `install.sh`/Homebrew/`.deb` installs), with `--compiler=stage0` / `MULK_COMPILER=stage0` available as fallback; see [Which compiler runs your command](docs.md#52b-which-compiler-runs-your-command).
  - The [Request Intelligence System](examples/request_intelligence_system/) example enforces fail-closed JWT auth (`JWT_SECRET` required at startup), RFC 8259 `\uXXXX` JSON decoding, octal/IPv6 SSRF detection, and normalized SQLi/prompt inspection (`examples/request_intelligence_system/README.md`), verified as a standalone gateway reference in `pr93`.
  - `mulk bench` runs a synthetic C loop harness (`benchmarks/lang-suite/` holds the 12-suite cross-language benchmark harness and [`RESULTS.md`](benchmarks/lang-suite/RESULTS.md)).

The full review ledger, including open issues, is in [feedback.md](feedback.md).

---

## Curated Examples & Multi-Module Projects

Browse every checked `.mlk` example in [examples/README.md](examples/README.md):

- **Learn Step-by-Step:** [01_basics/](examples/01_basics/) · [02_intermediate/](examples/02_intermediate/) · [03_advanced/](examples/03_advanced/) · [04_enterprise/](examples/04_enterprise/)
- **Domain Blueprints:** [01_mulk_web_framework.mlk](examples/05_domains/01_mulk_web_framework.mlk) · [02_databases_sql_nosql_vector.mlk](examples/05_domains/02_databases_sql_nosql_vector.mlk) · [03_queues_bullmq_and_streams.mlk](examples/05_domains/03_queues_bullmq_and_streams.mlk) · [04_iot_mqtt_quic_edge.mlk](examples/05_domains/04_iot_mqtt_quic_edge.mlk) · [05_ai_npu_rag_and_agents.mlk](examples/05_domains/05_ai_npu_rag_and_agents.mlk) · [06_infra_reactor_supervisor_env.mlk](examples/05_domains/06_infra_reactor_supervisor_env.mlk) · [07_cloud_sigv4_http3_pq.mlk](examples/05_domains/07_cloud_sigv4_http3_pq.mlk)
- **Start Here:** [hello.mlk](examples/hello.mlk) · [modern_systems_showcase.mlk](examples/modern_systems_showcase.mlk) · [checked_arithmetic_safety.mlk](examples/checked_arithmetic_safety.mlk)
- **Robotics & Hard Real-Time:** [first_loop.mlk](examples/first_loop.mlk) · [robotics_state_machine.mlk](examples/robotics_state_machine.mlk) · [drone_flight_controller.mlk](examples/drone_flight_controller.mlk) · [autonomous_braking_adas.mlk](examples/autonomous_braking_adas.mlk) · [alpha4_fieldbus_npu.mlk](examples/alpha4_fieldbus_npu.mlk)
- **Edge AI, Safety & Medical:** [edge_npu_inference.mlk](examples/edge_npu_inference.mlk) · [medical_infusion_pump.mlk](examples/medical_infusion_pump.mlk) · [industrial_plc_safety.mlk](examples/industrial_plc_safety.mlk) · [smart_grid_inverter.mlk](examples/smart_grid_inverter.mlk)
- **Cryptography, Security & Boundary Schemas:** [aead_secret_gateway.mlk](examples/aead_secret_gateway.mlk) · [zero_trust_vault.mlk](examples/zero_trust_vault.mlk) · [schema_api_gateway.mlk](examples/schema_api_gateway.mlk) · [muid_pq_identity.mlk](examples/muid_pq_identity.mlk)
- **Full-Stack ORM, Web, NoSQL & Formats:** [orm_fullstack_app.mlk](examples/orm_fullstack_app.mlk) · [commerce_order_hub.mlk](examples/commerce_order_hub.mlk) · [ws_sse_realtime_stream.mlk](examples/ws_sse_realtime_stream.mlk) · [formats_polyglot_pipeline.mlk](examples/formats_polyglot_pipeline.mlk)
- **Multi-Module Showcase Apps:** [nexus_edge_gateway/](examples/nexus_edge_gateway/) · [request_intelligence_system/](examples/request_intelligence_system/) · [fintech_payment_clearing/](examples/fintech_payment_clearing/) · [autonomous_drone_fleet/](examples/autonomous_drone_fleet/) · [ai_gateway_rag_service/](examples/ai_gateway_rag_service/) · [nosql_vector_hybrid_app/](examples/nosql_vector_hybrid_app/) · [web_search_fetch_engine/](examples/web_search_fetch_engine/) · [guarantee_rover/](examples/guarantee_rover/)

---

## Documentation & Learning Path

| Document | Purpose |
| :--- | :--- |
| **[Documentation Hub](docs/README.md)** | Unified navigation across guides, specifications, generated API docs, and architecture notes |
| **[Enterprise Trust & Operations](docs/enterprise.md)** | Zero-trust architecture, CycloneDX Multi-BOM provenance, compliance alignment, and cloud deployment |
| **[Defense-First Cybersecurity Report](mulk-cybersecurity.md)** | 2025–2035 threat landscape, verified native security controls, and 6-pillar defense roadmap |
| **[Zero-to-Hero Handbook](docs.md)** | Complete walkthrough from basics, ownership, SI units, real-time WCET and AEAD security to `mulk.db`, `mulk.web`, and comparisons with C++, Rust, Go, Python and TypeScript |
| **[Stdlib API Reference](docs/std-reference.md)** | Auto-generated API, capability, and docstring reference for all `std/` modules via `mulk doc` |
| **[Mulk Professional Engineer Course](course/README.md)** | Outcome-based curriculum (Associate → Engineer → Professional → Enterprise Architect) aligned to SWEBOK, NIST SSDF and safety-critical engineering practice, with auto-graded [labs](course/labs/README.md) |
| **[SKILLS.md](SKILLS.md)** | Verified operating manual for AI code agents |
| **[The Mulk Book](book/README.md)** | Structured Edition `2027` chapters and migration guides |
| **[Language Specification & RFCs](spec/)** | Constitutional laws, lexical / docstring / ownership / security / real-time / arithmetic specs (`spec/00`–`05`) and RFCs [0001](spec/rfcs/0001-match-and-enum-syntax.md)–[0006](spec/rfcs/0006-containers-and-sync.md) |
| **[IDE Extension & LSP](editors/vscode-mulk/README.md)** | VS Code, Cursor and Antigravity extension (`mulk-lsp` + Tree-sitter grammar) |
| **[Architect Review Log](feedback.md)** | Living security and soundness review ledger, with open issues |
| **[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md)** | Contributor Zero-Drift workflow, vulnerability reporting, version history and public roadmap |
| **[Governance](GOVERNANCE.md) · [Code of Conduct](CODE_OF_CONDUCT.md) · [Support](SUPPORT.md) · [Releasing](RELEASING.md)** | How decisions are made, community standards, where to get help, and the release checklist |

---

## FAQ

**What is the Mulk programming language?**
Mulk is an open-source, compiled systems language (`.mlk`) for robotics, real-time control, edge AI and zero-trust services. It has no garbage collector, compiles to native code through C17 or LLVM, and checks capabilities, timing budgets, memory policies, physical units and secret data flow at compile time.

**Is Mulk ready for production?**
Not yet. Mulk is at `0.1.0-alpha.6`. The compiler, standard library and tooling are tested continuously (see the [verification gates](#how-mulk-is-verified)), but syntax and APIs can still change before `1.0`. It is ready for learning, prototypes and evaluation.

**How is Mulk different from Rust?**
Both are memory-safe without a garbage collector. Mulk adds language-level capabilities (`allow: [...]`, so a function cannot do I/O it did not declare), real-time contracts (`every:`, `memory: noHeap`, `@wcet`), built-in SI units and coordinate frames, and compile-time `secret` taint tracking. Mulk avoids macros and lifetime annotations to keep code short and easy to review. Rust has a far larger ecosystem today.

**How is Mulk different from C or C++?**
Mulk compiles to C17, so it reaches the same targets, but signed overflow traps instead of being undefined, `match` must be exhaustive, ownership is checked, and code has no ambient authority over the OS or hardware.

**Does Mulk have a garbage collector?**
No. Memory is managed by ownership (`read` / `edit` / `take`), scoped cleanup (`always` / `onFail`), arenas and explicit `Own<T>` heap handles. Real-time code can forbid heap use entirely with `memory: noHeap`.

**Which platforms does Mulk support?**
Prebuilt releases for macOS arm64, Linux x86_64 and Linux arm64; source builds elsewhere, including Intel macOS. Windows support is experimental. The compiler can also emit LLVM IR, MLIR, PTX, SPIR-V, WASM and bare-metal ELF/Mach-O objects; these emitters are partial, so ship from the C backend for now. See [Platform Support](#platform-support).

**What do I need to install Mulk?**
A C compiler (`clang` or `gcc`). The one-line installer downloads a verified prebuilt toolchain; building from source also needs Rust.

**Can AI coding assistants write Mulk?**
Yes. Mulk ships [SKILLS.md](SKILLS.md) and [llms.txt](llms.txt) for AI agents, JSON diagnostics (`--diag=json`) and an MCP server (`mulk mcp`), so tools such as Claude Code, Cursor or Copilot can check and fix Mulk code in a loop.

**What can I build with Mulk?**
Robot and drone controllers, PLC and medical-device logic, edge AI inference pipelines, IoT gateways, and backend services with the built-in web framework, ORM (SQLite, PostgreSQL), queues and cloud clients. See [examples/](examples/README.md).

**Is Mulk free and open source?**
Yes, dual-licensed under Apache-2.0 or MIT.

**How do I contribute or report a security issue?**
See [CONTRIBUTING.md](CONTRIBUTING.md) for code and [SECURITY.md](SECURITY.md) for vulnerabilities (never public issues). For questions, see [SUPPORT.md](SUPPORT.md).

---

## Repository Layout

| Path | Description |
| :--- | :--- |
| [stage0/](stage0/) | Primary Rust compiler workspace (`ast`, `lexer`, `parser`, `sema`, `codegen`, `cli`, `lsp`) |
| [std/](std/) | Canonical zero-GC `.mlk` standard library & C runtime headers (`core`, `crypto`, `data`, `db`, `fmt`, `fs`, `id`, `math`, `net`, `robot`, `schema`, `sync`, `tensor`, `time`, `units`, `web`) |
| [examples/](examples/) | Checked `.mlk` programs: the learning track, 7 domain blueprints, showcases, multi-module projects and `guarantee_rover/` |
| [tests/](tests/) | 10 native `test "..."` suites covering stdlib, crypto, ORM, web/WS/SSE, NoSQL/VectorDB, formats, Markdown and MUID |
| [course/](course/) | Professional engineer course, labs and auto-grader |
| [compiler/](compiler/) | Pure-Mulk self-hosted `mulkc` compiler (`Stage-2.0`–`Stage-2.6`, `stage2 == stage3` parity; see [compiler/README.md](compiler/README.md)) |
| [editors/](editors/) | `vscode-mulk` extension and `tree-sitter-mulk` grammar |
| [Dockerfile](Dockerfile) · [docker/](docker/) | Multi-stage Ubuntu 24.04 images (`toolchain` & non-root `runtime`), Compose stack and cloud deployment guide |
| [benchmarks/](benchmarks/) · [scripts/](scripts/) · [packaging/](packaging/) | 12-suite cross-language benchmark suite ([lang-suite](benchmarks/lang-suite/RESULTS.md)) & 2 kHz RT harness, release archiver, installer / uninstaller and Homebrew packaging |

---

## Vision, Dedication & Sponsors

**Mulk** was architected from first principles by **Tayyab Mughal** (**Computer & AI Systems Architect**, Pakistan) in collaboration with his AI engineering partner—created as a lasting gift for his son **Issa Mughal** and future generations of engineers building resilient, high-integrity technology that empowers humanity and intelligent machines alike.

- **Founder & Chief Architect:** **Tayyab Mughal**
- **Dedicated To:** **Issa Mughal**
- **Project Sponsors:** Supported by **[SadaSend](https://www.sadasend.com)** and **[DataDaur](https://www.datadaur.com)**

If Mulk is useful to you, ⭐ **star the repository** — it helps other engineers find it.

---

## License

Dual-licensed under Apache-2.0 or MIT, at your option ([LICENSE-APACHE](LICENSE-APACHE), [LICENSE-MIT](LICENSE-MIT)).
