# Mulk Development Roadmap

**Mulk** (`.mlk`) is a compiled, zero-GC, capability-safe systems programming language designed for Robotics, Physical AI, Edge Accelerators, Cryptography, and Zero-Trust Cloud Services (`mulklang.org` · `github.com/mulklang/mulk`).

> **Current public release:** **`v0.1.0-alpha.6`** (Edition `2027` preview · released 2026-12-18). Mulk is alpha software: syntax and APIs may change before `1.0.0`.
> See [CHANGELOG.md](CHANGELOG.md) for shipped history, [feedback.md](feedback.md) for open review items, and [GOVERNANCE.md](GOVERNANCE.md) for how roadmap decisions are made.

---

## 1. Constitutional Design Laws (Immutable)

Every compiler pass, standard library module, and RFC obeys six permanent rules ([spec/00-constitutional-laws.md](spec/00-constitutional-laws.md)):

1. **One-Sight Legibility:** Any human engineer or AI agent can audit logic, hardware/network permissions (`allow: [...]`), memory bounds (`memory:`), and timing deadlines (`every:`) at a glance.
2. **Everyday English Syntax:** Compact core keyword set (`read`, `edit`, `take`, `task`, `func`, `record`, `enum`, `every`, `memory`, `allow`, `secret`, `limit`) inside explicit `{ }` blocks—rejecting lifetime sigils (`'a`), turbofish (`::<>`), and pointer punctuation soup.
3. **Zero Macros & Zero Hidden Control Flow:** No text/token macros, no implicit type coercions, and no hidden heap allocations or hidden inheritance dispatch.
4. **Zero Ambient Authority (Pure by Default):** Every function (`allow: []`) and external dependency (`allow = []`) starts pure with zero access to the network, filesystem, environment, clock, or hardware.
5. **Zero Garbage Collection:** Static ownership (`read` / `edit` / `take`), lexical `Own<T>` lifetime checking, `StaticArena<N>`, and `noHeap` enforcement deliver flat tail latency without stop-the-world pauses.
6. **Complexity in the Compiler, Not the Surface Code:** `mulkc` performs ownership inference, SI/frame/tensor verification, `secret` side-channel flow analysis, static WCET bounds, and native/C23/LLVM/MLIR/PTX/SPIR-V lowering behind a clean frontend.

---

## 2. Platform Support & Stability Policy

| Platform | Distribution | CI Tier | Status in `v0.1.0-alpha.6` |
| :--- | :--- | :--- | :--- |
| **macOS Apple Silicon (`aarch64-apple-darwin`)** | `.tar.gz` + SHA-256 + `scripts/install.sh` | Tier 1 (`macos-latest`) | Supported & verified |
| **Linux x86_64 (`x86_64-unknown-linux-gnu`)** | `.tar.gz` + `.deb` + SHA-256 + Docker | Tier 1 (`ubuntu-latest`) | Supported & verified |
| **Linux ARM64 (`aarch64-unknown-linux-gnu`)** | `.tar.gz` + `.deb` + SHA-256 + Docker | Tier 1 (`ubuntu-24.04-arm`) | Supported & verified |
| **macOS Intel (`x86_64-apple-darwin`)** | Source build (`cargo build`) | Tier 2 | Supported from source |
| **Windows (`x86_64-pc-windows-gnu` MSYS2)** | Source build | Deferred | Deferred by maintainer focus; restoring `windows-latest` later |
| **Edge / Cross Targets** | `--target=aarch64-linux` / `riscv64` / `thumbv8m` / `wasm32-wasip3` | Cross object / ELF / Wasm | Supported (`--linker`/`--sysroot` or built-in ELF) |

- **Versioning:** [Semantic Versioning](https://semver.org); releases after `v0.1.0-alpha-4` increment dotted alpha pre-release numbers (`v0.1.0-alpha.5`, `v0.1.0-alpha.6`, …) until explicitly promoted. See [RELEASING.md](RELEASING.md).
- **Language editions:** `2027` and `2028` are accepted in `Mulk.toml` as **previews**. No edition carries a long-term-support promise before `1.0.0`; every breaking syntax or semantic change requires an RFC in [spec/rfcs/](spec/rfcs/) and a changelog migration note.

---

## 3. Repository Architecture

```text
mulk/
├── stage0/                 # Primary Rust compiler, CLI (`mulk`), LSP (`mulk-lsp`), and test suites
│   ├── lexer/  parser/     # UTF-8 tokenizer, spans, recursive-descent + Pratt parser
│   ├── ast/    sema/       # AST, formatter, doc extractor, borrow/SI/tensor/WCET/secret/ORM proofs
│   ├── codegen/            # MulkIR verifier + C17/C23, LLVM IR, MLIR, PTX, SPIR-V, ELF/Mach-O, Wasm
│   ├── lsp/    cli/        # IDE language server (`mulk-lsp`) + unified CLI (`mulk`) + probes/DoD tests
├── compiler/               # Stage-1 self-hosted frontend in `.mlk` + `mulk selfhost` differential suite
├── std/                    # `.mlk` standard library modules + strict `-std=c17 -Werror` native runtime headers
├── spec/                   # Normative language laws (`spec/00`–`05`) and accepted RFCs (`0001`–`0006`)
├── docs/                   # Documentation hub, enterprise guide, architecture notes, generated std reference
├── book/ & course/         # *The Mulk Book*, Professional Engineer curriculum, auto-graded labs & snippet CI
├── examples/               # Checked `.mlk` programs, multi-module projects & the `guarantee_rover` soundness suite
├── benchmarks/             # Cross-language latency/throughput suite (`benchmarks/lang-suite/`) & 2 kHz RT bench
└── editors/                # VS Code / Cursor / Antigravity extension (`mulk-lang`) & Tree-sitter grammar
```

---

## 4. Release Progression & Milestone Roadmap

### Shipped Releases

| Version | Milestone Summary | Details |
| :--- | :--- | :--- |
| **`v0.1-alpha` .. `v0.1-alpha-6`** | Pre-public foundation milestones: 29-keyword core spec, borrow/unit/tensor/WCET/secret passes, C23/LLVM/MLIR/PTX/SPIR-V/WASM emitters, `mulk.schema`, generics/traits/`throws`/channels, SocketCAN/EtherCAT, `mulk.db` ORM, `mulk.web` HTTP/WS/SSE, `std.id` `MUID-256 PQ`, Stage-1 differential frontend, and *The Mulk Book*. | [CHANGELOG](CHANGELOG.md) |
| **`v0.1.0-alpha-4`** *(2026-12-10)* | **First Public Release:** Phase F1–F3 (`Own<T>`, `always`/`onFail`, capturing closures, `List`/`Map`/`Set`/`Text`/`Bytes`, `Atomic`/`Lock`/`ReadWrite`, `where`, `#line` DWARF, object cache, LLVM IR parity), [RFC 0004](spec/rfcs/0004-heap-memory-and-own.md)–[0006](spec/rfcs/0006-containers-and-sync.md), Round 5–6 soundness closures, 9-phase `scripts/ci-deep.sh`, prebuilt `.tar.gz`/`.deb` archives + SHA-256 installers, cross-language benchmarks, and `llms.txt`. | [CHANGELOG](CHANGELOG.md#v010-alpha-4---2026-12-10) |
| **`v0.1.0-alpha.5`** *(2026-12-16)* | **Pure-Mulk Self-Hosting (`Stage-2.0`–`Stage-2.6`) & Tooling Parity:** Triple-stage convergence (`stage2 == stage3`), `MulkIR v0.3` SSA across C23/LLVM/Wasm/MLIR/PTX/SPIR-V, NIST FIPS 202/203/204 PQC, typed `import c`, XNU/SCHED_FIFO real-time determinism, SocketCAN-FD/EtherCAT, and predictive LSP + Stage-2 CLI. | [CHANGELOG](CHANGELOG.md#v010-alpha5---2026-12-16) |
| **`v0.1.0-alpha.6`** *(Current, 2026-12-18)* | **IDE Super-Intelligence, Native `.md` Preview, Clean Syntax, Backlog Closure & CI Sharding:** Native Markdown GFM engine/preview (`std.fmt.markdown`, `mulk md`, `mulk preview`), `mulk-lang v0.7.5` + `mulk-lsp` + `MulkDbg` live DAP, `examples/nexus_edge_gateway`, Stage-2 default CLI + `-O3`, `mulk fmt` parse-abort guard, CBOM algorithms, OpenAPI path grouping, freestanding C23 fix, dynamic `std.fmt.text` (`null` vs `"null"`), dynamic `std.data.sqlite` + parameterized `SELECT` cursor, `mulk.web` RFC 9112 chunked HTTP / custom headers / streaming / `> 64 KiB` bodies, `std.os.os.readLineStdin()`, value-returning `if/else` expressions, `toJson(val)`, `TextBuf.{addBool, addF64, addJsonStr, toStrOwned}`, `Bug 4` diverging/loop-exit `E0301` relaxation, and `std.core.{i64ToF64, f64ToI64}`. | [CHANGELOG](CHANGELOG.md#v010-alpha6---2026-12-18) |

### Upcoming Roadmap

#### Milestone 1 — `v0.1.0-alpha.6+` (Portability, Contract Soundness, Developer Experience & Live Watcher)
- [ ] **Contract enforcement (`P0-32`, [feedback.md](feedback.md)):** Prove, emit runtime checks for, or reject every `requires:`/`ensures:` contract (zero silent drops).
- [ ] **Stage-2 OTel metrics parity (`P1-52`, [feedback.md](feedback.md)):** Post both `/v1/traces` and `/v1/metrics` in `compiler/cli_aux.mlk` and report `exported:true` only when both succeed.
- [ ] **Super-Intelligence Live Server Watcher:** Structured HTTP request/error logging (`MULK_HTTP_LOG`, `webLogInfo`/`Warn`/`Error`), `mulk serve --watch` / `mulk watch` hot reload with rolling latency/anomaly telemetry, and IDE `Mulk Server Watcher` view.
- [ ] **Windows Tier-1 CI Restoration *(Deferred)*:** Revisit `windows-latest` CI and SQLite confirmation later.
- [x] **Transitive C Header Cache (`P1-29`):** Track full compiler `-MD -MF` transitive `#include` dependencies and SHA-256 content hashes inside `.mulk-cache/objects/*.deps` (`MULK_OBJ_CACHE_V2`), verified by `pr61_p129_transitive_c_header_cache_invalidation`.
- [x] **Doc comments (`//!` / `///`):** AST doc comments, `mulk doc` Markdown/JSON/`--check` output, `mulk-lsp` hover and completion, and full stdlib coverage.
- [x] **Structured doc comments & doc tests:** `# Parameters` / `# Returns` / `# Errors` / `# Traps` / `# Security` / `# Example` sections and `mulk doc --test` compiling every example.
- [x] **Project standards:** [GOVERNANCE.md](GOVERNANCE.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), [SUPPORT.md](SUPPORT.md), [RELEASING.md](RELEASING.md), pull-request-only workflow and SemVer release names.
- [x] **Homebrew formula release automation:** [scripts/update-homebrew-formula.sh](scripts/update-homebrew-formula.sh) + [`.github/workflows/release.yml`](.github/workflows/release.yml) automatically render and attach updated [packaging/homebrew/mulk.rb](packaging/homebrew/mulk.rb) checksums on `v*` release tags.
- [x] **CI Publishing, Cross-OS Benchmarks & Diagnostic Parity (`P1-30`, `P1-37`, `P1-40`):** Fixed VS Code publishing workflow & LF CSV hygiene (`P1-40`), typed `import c` FFI return prototypes preserving `2^53+1` precision (`P1-37`, `pr73`), statistical cross-language benchmarks with Linux `x86_64`, Linux `arm64`, and macOS Apple Silicon automated matrix publishing ([`.github/workflows/benchmarks.yml`](.github/workflows/benchmarks.yml)), live `rtP99JitterNs` telemetry (`P1-30`), and Stage-2 selfhost negative parity (`neg_parity: 4/4`, `pr77`).
- [ ] **Editor Marketplace Publishing *(postponed)*:** [`.github/workflows/publish-vscode.yml`](.github/workflows/publish-vscode.yml) automates `.vsix` packaging (`.vscodeignore`, repository metadata, Marketplace-safe README, `changelogs.md`, and `scripts/check-extension-sync.sh`) for `mulk-lang` (`v0.7.5` with live inspectors, `MulkDbg` DAP, Testing Explorer, interlocking `M` logo, and native `.md` preview); live Marketplace / Open VSX upload awaits `VSCE_PAT` and `OVSX_PAT` secrets.

#### Milestone 2 — `v0.1.0` (Hardware Verification, Cryptography Hardening & Production Core)
- [ ] **OS-Native Portability & TLS Fallbacks:**
  - [x] macOS `Security.framework` SecureTransport TLS client fallback & uniform **TLS 1.3 minimum default** + strict `ca_file` pinning across OpenSSL and SecureTransport (`P1-39`, [`std/net/tls_rt.h`](std/net/tls_rt.h), [`std/net/http.mlk`](std/net/http.mlk), [`std/net/socket.mlk`](std/net/socket.mlk), verified by `pr62` & `pr76`).
  - [x] Deterministic real-time OS scheduling across macOS XNU (`THREAD_TIME_CONSTRAINT_POLICY`, `0.0 µs` 2 kHz p99 jitter), gated Linux `SCHED_FIFO`/`SCHED_DEADLINE` sleep-then-spin, `c_rt` baseline parity (`P1-42`), and explicit `std.robot.realtime` OS return codes (`-ENOTSUP` on unsupported macOS calls, Windows `VirtualLock`, `P1-31`/`P1-34`/`P1-38`, verified by `pr75`).
  - [x] Bidirectional SocketCAN-FD (`SO_TIMESTAMPING` / RX), CANopen RPDO1 / DBC helpers, strict `-ENODEV` mode (`MULK_FIELDBUS_STRICT=1`), and IEEE `0x88A4` raw `AF_PACKET` EtherCAT ([std/robot/canfd_ecat_rt.h](std/robot/canfd_ecat_rt.h), [std/robot/fieldbus.mlk](std/robot/fieldbus.mlk), verified by `pr63`).
  - [x] WASI live runtime execution & Preview 1/2/3 parity (`clock_time_get`, `random_get`, `args_sizes_get`, `environ_sizes_get`, `environ_get` + `MULK_TICKS`, `[console]` numeric formatting, `wasi:http/outgoing-handler@0.2.0::handle`, `wasi:sockets/tcp@0.2.0::start-connect`, unconditional WASI `memory` export, `task` `_start` entry & WAT parity, `-o *.wasm` path fix, and structural module validation verified live in `pr71` & `pr74`, closing `P1-32`; Windows Schannel remains deferred with Windows CI).
- [ ] **Hardware-in-the-Loop Robotics Benchmark:** Execute live `PREEMPT_RT` + CAN-FD / EtherCAT latency benchmarks on Jetson Orin alongside the ROS 2 baseline in [`benchmarks/ros2-vs-mulk/`](benchmarks/ros2-vs-mulk/).
- [x] **Post-Quantum Cryptography Backends:** Constant-time zero-heap NIST FIPS 202 (SHA3-256/512, SHAKE128/256 with full 32B/64B ACVP KAT vectors), FIPS 203 `ML-KEM-768` (`mulk_pq_zeroize` secret wipe, [`std/crypto/fips203_rt.h`](std/crypto/fips203_rt.h), `pr64`), branchless FIPS 204 `ML-DSA-65` (`mulk_mldsa_mont_reduce`/`reduce32`/`decompose`/`use_hint`/`poly_chknorm`, [`std/crypto/fips204_rt.h`](std/crypto/fips204_rt.h), `pr65`, `pr71`), and production `Bytes`-based OS-CSPRNG [`std/crypto/pq.mlk`](std/crypto/pq.mlk) APIs with `throws(str)` error handling, `secret` key tainting, `encrypt`/`decrypt(..., using: Bytes)` HKDF-SHA256 integration (`P1-44`, `P1-45`, `pr83`, OpenSSL 4.1.1 interop verified), and `-DMULK_NO_HEAP` cleanliness. (Remaining: third-party formal machine-checked assembly audit.)
- [ ] **Live GPU / NPU Kernel Execution:** Lowering through `MulkIR v0.2` (`IrTensorShape`, `MatmulAdd`), MLIR `linalg.generic`/`linalg.matmul` (`tile_sizes = [16, 16, 16]`), 16x16 shared-memory tiled SM_87 PTX (`bias[row*N + col]`), and `Workgroup` tiled SPIR-V 1.5 shipped (`P1-35` codegen, `pr78`, `pr81`); hardware-verified CUDA (`ptxas`/GPU) and Vulkan device dispatch tests on CI runners with accelerators still open.
- [ ] **Bare-Metal MCU & `[preview]` Graduation:** Cortex-M33 & RISC-V32 linker scripts (`.ld`), 48-entry vector/trap startup C codegen ([`stage0/codegen/src/baremetal.rs`](stage0/codegen/src/baremetal.rs)), `ELFCLASS32` hardware firmware (`EM_ARM=40`/`EM_RISCV=243` + flash origins `0x08000000`/`0x20000000`), `--profile=freestanding` zero-libc C23 builds, non-dry-run `mulk flash` unlinked refusal (`pr64`), `-lgcc`/hard-float linking + Cortex-M33 `CPACR` FPU unlock + weak 64-bit `__atomic_*_8` shims + naked RV32 `_start` SP/`mtvec` init + `--board=`/`--memory-map=` presets (`P1-33`, `pr85`) shipped; remaining: bundling `ld.lld` + `compiler-rt`/sysroots in release archives for offline hosts + QEMU/hardware flash CI tests.

#### Milestone 3 — `v0.2.0` → `v1.0.0` (Ecosystem Scale, Stability Guarantees & Self-Hosting Independence)
- [ ] **Full `MulkIR` Backend Convergence:**
  - [x] Enforced `verify_backend_ir` across all backends, shared `IrTensorOpKind` / `collect_tensor_ir_funcs` IR tensor dispatch in PTX & SPIR-V, `IrModule`-driven MLIR (`linalg.matmul`, `arith.addi`/`subi`/`muli`/`divsi`/`remsi`, `scf.if`, `scf.for`), WASI/Wasm, and native Mach-O/ELF/COFF codegen ([`ir.rs`](stage0/codegen/src/ir.rs), [`mlir.rs`](stage0/codegen/src/mlir.rs), [`ptx.rs`](stage0/codegen/src/ptx.rs), [`spirv.rs`](stage0/codegen/src/spirv.rs), [`wasm.rs`](stage0/codegen/src/wasm.rs), [`native_obj.rs`](stage0/codegen/src/native_obj.rs), verified by `pr72`).
  - [x] Instruction-level `MulkIR v0.3` SSA CFG convergence (`stage0/codegen/src/ssa.rs` & `compiler/mulkir/ir.mlk`, `pr82`, `pr84`, `pr88`–`pr92`, `pr100`–`pr101`): verified SSA CFGs with `SsaTerm::Switch`, unit & payload `enum` destructuring `match`, `record` lit/get/set, fixed `[T; N]`/`List<T>` arrays + `for x in xs` + bounds traps, multi-capture closures (`ClosureMake`/`ClosureCall`), `Opt<T>` (`none()`/`some()`/`if let`/`??`/`latest ... or`), `Bytes` (`0..255`/bounds traps), `Atomic<i64>` (`AtomicAdd` overflow traps), value-returning `if/else`, reference evaluator (`eval_ssa_task`), direct SSA C23 (`emit_c23_from_ssa`), direct LLVM IR lowering, full Wasm/WAT SSA parity in both Stage 0 and Stage 2 (`wasm_ssa.mlk`, executed live via `node:wasi`), MLIR `MulkIR-SSA`/`linalg.matmul`/`scf.for`/`scf.if` in both Stage 0 and Stage 2 (`mlir.rs`, `gpu.mlk`), Stage-2 PTX (`sm_87`)/SPIR-V 1.5, Stage-2 bare-metal `ELFCLASS32` + standalone `ELF64` (`native.mlk`), default pure-Mulk Stage-2 CLI cutover (`dod_v01` 49/49, `architect_probes` 102/102), and cross-OS matrix CI + benchmark workflows (`ci.yml`, `benchmarks.yml`).
- [x] **Stage-2 Compiler Independence (`Stage-2.0` → `Stage-2.6`):** Retired `template_bootstrap` (`mulk_s1_compile_to_c` / `mulk_io_emit_stage2_bootstrap`) and achieved triple-stage pure-Mulk self-hosting (`stage0 -> stage1 -> stage2 == stage3`) inside [`compiler/`](compiler/README.md) (`mulkc`), detailed in **§4a** below.
- [ ] **Edition `2027` Freeze & Third-Party Audit Artifacts:** Freeze Edition `2027` semantics as the first long-term-supported edition at `1.0.0`, and prepare independent third-party safety/security audit artifacts.
- [ ] **Hosted `MulkHub` Package Registry *(Deferred Post-`1.0.0`)*:** Launch cryptographically signed `org.mulk/*` registry mirrors (`mulk approve` / `mulk audit`) and hosted semantic version solver after `v1.0.0`.

---

## 4a. Deep Breakdown: Stage-2 Compiler Independence (`compiler/`)

[`compiler/main.mlk`](compiler/main.mlk) and [`compiler/cli.mlk`](compiler/cli.mlk) now implement the full pure-Mulk self-hosted `mulkc` compiler (`template_bootstrap: false`, verified with byte-for-byte `stage2 == stage3` convergence via `mulk selfhost --diag=json`), completing all seven sequential gates below:

| Sub-Stage | Target Modules (`compiler/` vs `stage0/`) | Technical Scope & Deliverables | Hard Exit Gate (`mulk selfhost` / CI) |
| :--- | :--- | :--- | :--- |
| **`Stage-2.0` *(Done)*** | [`compiler/loader.mlk`](compiler/loader.mlk) + [`std/fs/file.mlk`](std/fs/file.mlk) ↔ [`std/core/io_rt.h`](std/core/io_rt.h) | Chunked unbounded I/O (`readFileChunk`, `isDir`), `TextBuf.addByte`/`byteAt` + `MulkOpt_` generic container lowering, dynamic `realloc`-backed hosted token storage in [`std/core/io_rt.h`](std/core/io_rt.h), and [`compiler/loader.mlk`](compiler/loader.mlk) (`readSourceUnbounded`, `parseManifestSummary`, `extractImportsStage2`, `resolveImportCandidatesStage2`, `loadProjectGraphStage2`) loading multi-file `Mulk.toml` projects (`examples/guarantee_rover`, `examples/ai_gateway_rag_service`); legacy `mulk_s1_compile_to_c` and `mulk_io_emit_stage2_bootstrap` retired. | **Verified (`pr66`, `pr70`):** Stage-2 binary loads multi-file projects with zero C template fallback (`template_bootstrap: false`). |
| **`Stage-2.1` *(Done)*** | [`compiler/lexer.mlk`](compiler/lexer.mlk) ↔ `stage0/lexer/` | Full UTF-8 token stream emission (`tag:offset:line:col:len`): nested block comments, multiline/escaped/interpolated strings, radix/float numbers, SI unit suffixes (`.Nm`, `.us`, `.degC`), `@` attributes, doc comments, 29-keyword classification. | **Verified (0% token/span diff)** via `mulk selfhost --diag=json` (`lex_parity` across all `.mlk` files in `std/`, `compiler/`, `tests/`, and `examples/`). |
| **`Stage-2.2` *(Done)*** | [`compiler/ast.mlk`](compiler/ast.mlk) + [`compiler/parser.mlk`](compiler/parser.mlk) + [`compiler/fmt.mlk`](compiler/fmt.mlk) ↔ `stage0/ast/` + `stage0/parser/` | Full pure-Mulk syntax & AST parity (`Stage-2.2a`–`Stage-2.2d`): iterative `memory: noHeap` parser (`parseModuleAstStage2`, `parseFuncHeaderStage2`, `parseTaskHeaderStage2`, `parseBodyAstStage2`, `parseRecordBodyStage2`, `parseEnumBodyStage2`, `parseTraitBodyStage2`, `parseImplBodyStage2`, `E0200`–`E0209` recovery) plus recursive heap AST arena & canonical `mulk fmt` roundtrip formatter (`compiler/fmt.mlk`, `formatModuleStage2`) preserving comments, attributes, signatures, structured allow-lists, `match`/closures, and C23 pre-record container typedef ordering. | **Verified (0% AST & formatted byte diff)** across all repository `.mlk` files (`mulk selfhost` `parse_parity` & `fmt_parity` + `pr51`). |
| **`Stage-2.3` *(Done)*** | [`compiler/sema.mlk`](compiler/sema.mlk) + [`compiler/sema_flow.mlk`](compiler/sema_flow.mlk) + [`compiler/sema_types.mlk`](compiler/sema_types.mlk) + [`compiler/sema_rt_db.mlk`](compiler/sema_rt_db.mlk) ↔ `stage0/sema/` | Port all 8 static analyzers into pure `.mlk`: (1) capabilities, FFI, imports & closure laundering (`E0290`, `E0501`); (2) constant-time `secret` taint & closure/impl propagation (`E0510`); (3) ownership, lifetimes, borrows & parallel races (`E0301`–`E0304`); (4) types, generics/`where`, closures, labels, `limit`, `match`, contracts (`E0305`–`E0320`); (5) SI dimensional, affine temperature & frames (`E0310`–`E0313`); (6) tensor shape proofs (`E0312`); (7) C header WCET, `noHeap`, bounded loops, recursion & deadlines (`E0401`–`E0408`); (8) ORM tenancy, SQL, projections, N+1 & 0-RTT routes (`E0601`–`E0605`, `E0701`–`E0702`). | **Verified (`pr67`):** `mulkc_s2` passes positive repo corpus (`0` false positives) & exact diagnostic code parity across compile-time negative tests in `examples/guarantee_rover/negative/`. |
| **`Stage-2.4` *(Done)*** | [`compiler/mulkir/ir.mlk`](compiler/mulkir/ir.mlk) ↔ [`stage0/codegen/src/ir.rs`](stage0/codegen/src/ir.rs) | Ported complete typed `MulkIR v0.2` lowering (`MulkIrModule`, `%Rec_*`, `%Enum_*`, containers/locks/closures/SI units, `impl` methods, `Task`, `IrOp` `Let`/`Assign`/`Call`/`Send`/`Return`/`Branch`/`Loop`/`Structured`/`Cleanup`/`Switch`/`Jump`/`Arith`/`Construct`), `verifyMulkIrStage2`, canonical formatting (`formatMulkIrStage2`), and `MULK_STAGE1_IR_IN`/`OUT` dispatch in [`compiler/main.mlk`](compiler/main.mlk). | **Verified (`pr68`):** `mulkc_s2` emits byte-for-byte identical `MulkIR v0.2` text across positive programs & multi-file projects and enforces negative `verifyMulkIrStage2` invariants (`within: 0.ms`, `break` outside loop, empty return, arity mismatch). |
| **`Stage-2.5` *(Done)*** | [`compiler/codegen.mlk`](compiler/codegen.mlk) + [`compiler/backends/`](compiler/backends/) (`c_runtime.mlk`, `c_types.mlk`, `c_lower.mlk`, `llvm.mlk`, `wasm.mlk`, `native.mlk`) ↔ `stage0/codegen/` | Ported full pure-Mulk C23 emitter (`emitProgramC23Stage2` with pre-record container typedefs, strict `-std=c17 -fwrapv -Wall -Wextra -Werror` emission, SQL/ORM `@tenantScoped`/`@primaryKey`/`@foreign`/`sql(...)`, schemas, tensors, `parallel` free-var thunks, `always` cleanups, and `declassify`/sealed provenance), plus LLVM IR (`emitProgramLlvmStage2`), WASI Preview 3 WAT (`emitWatWasip3Stage2`), Native ELF64/Mach-O encoders, and unbounded hosted token storage in [`std/core/io_rt.h`](std/core/io_rt.h). | **Verified (`pr69`):** Stage-2 C23 binaries match Stage-0 across single-file, DB/ORM, and multi-file projects, self-bootstrap [`compiler/main.mlk`](compiler/main.mlk) cleanly, pass ASan/UBSan & TSan runs, compile & run Stage-2 LLVM IR via `clang -x ir`, and emit valid `wasm32-wasip3` WAT modules (`E9000 == 0`). |
| **`Stage-2.6` *(Done)*** | [`compiler/cli.mlk`](compiler/cli.mlk) + [`compiler/cli_extra.mlk`](compiler/cli_extra.mlk) + [`compiler/backends/gpu.mlk`](compiler/backends/gpu.mlk) + [`compiler/backends/wasm_ssa.mlk`](compiler/backends/wasm_ssa.mlk) + [`compiler/main.mlk`](compiler/main.mlk) + `mulk selfhost` ↔ `stage0/` | Ported `Mulk.toml`/`Mulk.lock`, C23 orchestration, and full Stage-2 CLI (`check`, `build`, `run`, `test`, `fmt`, `lint`, `doc`, `audit`, `approve`, `init`, `clean`, `doctor`, `version`, `ci`, `keygen`, `--release` CycloneDX/Ed25519 `mulk-provenance-v1`/`verify`, `bundle`, `web`, `docker`, `bench`, `profile`, `kernel`, `serve`, `flash`, `monitor`, `selfhost`) plus direct binary `.wasm` (`wasm_ssa.mlk`), SSA LLVM IR, MLIR/PTX/SPIR-V (`gpu.mlk`), `ELFCLASS32` MCU + startup C + `.ld`, and standalone `ELF64` (`native.mlk`); retired `template_bootstrap` and wired `emitC23Stage2` into `MULK_STAGE1_OUT`/`MULK_STAGE2_OUT`. | **Verified (`mulk selfhost --diag=json`, `pr70`, `pr90`, `pr91`):** Triple-stage convergence `stage0 -> stage1 -> stage2 == stage3` with `sha256(stage2) == sha256(stage3)` (`template_bootstrap: false`), cross-stage signed provenance verification, live `node:wasi` Stage-2 `.wasm` execution, and Stage-2 `serve`/`flash`/`monitor`/CI parity. |

---

## 5. How Work Is Tracked

- **Releases & Verified Changes:** [CHANGELOG.md](CHANGELOG.md) and [RELEASING.md](RELEASING.md)
- **Decisions & Roles:** [GOVERNANCE.md](GOVERNANCE.md) and [MAINTAINERS.md](MAINTAINERS.md)
- **Architectural Decisions & Known Gaps:** [feedback.md](feedback.md) and [mulk-cybersecurity.md](mulk-cybersecurity.md)
- **Language Specification & RFCs:** [spec/00-constitutional-laws.md](spec/00-constitutional-laws.md) and [spec/rfcs/](spec/rfcs/)
- **Contributor Rules & Zero-Drift Checklist:** [CONTRIBUTING.md](CONTRIBUTING.md)
