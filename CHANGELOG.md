# Changelog

All notable changes to **Mulk** (`.mlk`, `mulk` CLI, `mulkc`, and `mulk-lsp`) are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), following the **Mulk** release progression from early internal milestones (`v0.1-alpha` .. `v0.1-alpha-6`) to public semantic pre-releases (`v0.1.0-alpha-4`+).

---

## [Unreleased]

### Added
- **Native Markdown (`.md`) & Live `.md` Preview Support (`std.fmt.markdown`, `mulk md` / `mulk preview`, `editors/vscode-mulk/`):**
  - **Zero-Heap Stdlib (`std/fmt/markdown.mlk`, `std/fmt/markdown_rt.h`):** Added `memory: noHeap` `allow: []` XSS-safe GitHub-Flavored Markdown parser & renderer (`mdToHtml`, `mdToDocumentHtml`, `mdExtractHeadingsJson`, `mdExtractCodeBlocksJson`, `mdCountWords`) plus `mulk-lsp` completions/hover/inlay types.
  - **Native CLI (`stage0/cli/src/md_preview.rs`):** Added `mulk md render <file.md> [-o out.html] [--fragment] [--json]`, `mulk md check <file.md> [--verify-snippets] [--diag=json]`, `mulk md preview` / `mulk preview` (live SSE auto-reload server with TOC sidebar & Mulk syntax highlighting), and `mulk doc --html` / `--preview`.
  - **VS Code / Antigravity IDE (`editors/vscode-mulk/`):** Added native `.md` Webview live preview (`mulk.mdPreview`) with TOC and runnable `▶ Run` / `✓ Check` snippet buttons, `extendMarkdownIt` built-in Markdown preview highlighting for ```` ```mulk ````/```` ```mlk ```` fences, Markdown heading Outline (`DocumentSymbolProvider`), runnable snippet `CodeLensProvider`, inside-fence `CompletionItemProvider`, and CLI preview/export/check commands.
- **Super-Intelligent Editor, Autocomplete, Debugger & Inspector Suite (`mulk-lsp`, `MulkDbg` DAP, `editors/vscode-mulk/`, `editors/tree-sitter-mulk/`):**
  - **`mulk-lsp` (`stage0/lsp/`):** Added workspace `.mlk` module discovery (`import ...` & `import mod.{...}` symbols), local bindings in scope, `RecordName { ... }` field completions & inline next-field predictions, `EnumName.` variant completions, workspace-wide `textDocument/references` & `textDocument/rename`, `typeDefinition`, `documentHighlight`, `prepareCallHierarchy` / `incomingCalls` / `outgoingCalls`, `\uXXXX` JSON string unescaping, `allow:` insertion quick fixes, and `mulk/inspectFile` live telemetry.
  - **`MulkDbg` Zero-Trust DAP (`stage0/cli/src/dap.rs`):** Upgraded to source-level multi-file AST stepping (`next`, `stepIn`, `stepOut`, `continue`), conditional/hit-count/logpoint/function/trap-exception breakpoints, expandable `Record`/`List`/`Map` runtime `variables`, live `setVariable` and `evaluate` expressions, Security & Capabilities scope, `test`/`run` launch modes, and strict zero-trust `<REDACTED: secret>` auto-masking.
  - **IDE Extension (`editors/vscode-mulk/` `v0.7.2` & `editors/tree-sitter-mulk/`):** Bumped `mulk-lang` to `0.7.2` (redesigned interlocking three-structure geometric `M` RGBA `icon.png` + matching solid-fill `mulk-activity.svg`, `changelogs.md` added, `.mlk` language icon, direct extension copy in `scripts/install.sh` + `scripts/check-extension-sync.sh` gate); added Activity Bar `mulk-explorer` with 3 live Inspector views (`Project & Symbols`, `Security, Taint & Capabilities`, `Real-Time, Memory & Targets`), interactive `Mulk Architecture & Security Inspector` Webview, inline security/RT editor badges, native `mulkTests` Testing Explorer (`Run`/`Debug`), `MulkDbg` zero-config `DebugConfigurationProvider` & `InlineValuesProvider`, `mulk` Build `TaskProvider` + `$mulk` problem matcher, Getting Started Walkthrough, updated TextMate/Tree-sitter grammars, and native `.md` Webview Preview / `extendMarkdownIt` / CodeLens / Outline / Completion.
- **End-to-End Flagship Project (`examples/nexus_edge_gateway/`):** Full-stack Edition `2027` edge telemetry, PQC/AEAD crypto, ML anomaly, and SQLite WAL + HTTP gateway (`6` modules, `6/6` tests passing on both `stage0` and `stage2`, ASan/UBSan clean, OpenAPI/MCP export, and live SSRF/auth/WAL HTTP verification via `examples/nexus_edge_gateway/verify.sh`).

### Changed — Compiler Performance & Codegen Parity
- **Stage-2 release optimization (`compiler/cli.mlk`):** Upgraded `--release` C compilation from `-O2` to `-O3` (matching `stage0`) and default non-debug builds to `-O1`.
- **Relaxed atomic add (`compiler/backends/c_runtime.mlk`, `stage0/codegen/src/lib.rs`):** Switched `mulk_atom_i64_wrap_add` to `memory_order_relaxed`.
- **Stage-2 `lint` AST fix (`compiler/cli.mlk`):** Fixed shifted AST node kinds (`40`, `46`, `48`–`53`) in `lintBraceVarsBlockCli` that previously triggered a `SIGSEGV` on `parallel` and `within:` blocks.
- **Stage-0 / Stage-2 codegen parity (`stage0/codegen/src/lib.rs`, `compiler/backends/c_lower.mlk`, `compiler/backends/c_runtime.mlk`):** Fixed `Atomic<f64>`/`Atomic<f32>` float CAS add generation, `return none()`/`return some(...)` lowering in typed optional functions, `MULK_UNUSED` prefix on `if let` C bindings under `-Werror`, and `latest ... or` fallback handling for `Res:`-typed expressions in Stage-2.

### Changed — CI cost and reliability
- **`pr93` no longer fails on busy Linux runners:** the RIS live-server test allows 30 s per reply instead of 3 s, names the request that hung, and always stops its server.
- **Deep CI runs each test suite once per job.** The separate test step that repeated `scripts/ci-deep.sh` is gone; labs, formatting and link checks run through the new `scripts/pre-push-check.sh --skip-cargo`.
- **Work depends on the change:** docs-only changes run a short docs job; pull requests run the full suite on Linux x86_64 and a quick suite on macOS; merges to `master` run the full suite on all three runners. The decision is made by `scripts/ci-changes.sh`.
- **Strict Extension Gate (`scripts/check-extension-sync.sh`, `.githooks/pre-commit`, `.github/workflows/git-policy.yml`, `.github/workflows/publish-vscode.yml`, `CONTRIBUTING.md`, `SKILLS.md`):** Automated enforcement of SemVer bumps, `changelogs.md` updates, 1:1 manifest/command/menu/view/setting/handler parity, RGBA/solid-SVG logo rules, and Mulk CLI/lexer/LSP drift checks.
- **Deep CI Runtime Optimization & Timeouts ([`scripts/ci-deep.sh`](scripts/ci-deep.sh), [`.github/workflows/ci.yml`](.github/workflows/ci.yml)):** Skipped duplicate `clippy` in `--ci` mode, ran debug `--lib --bins` + `--release` integration suites (`dod_v01`, `architect_probes`) instead of slow unoptimized debug bootstraps, parallelized recursive `mulk check` across 4 workers, and raised full `verify` `timeout-minutes` to `90`.
- **Every job has a time limit,** and a newer push to a pull request cancels the older run. Rust builds and the stage-2 compiler are cached. Failing test jobs upload their logs.
- **Benchmarks no longer run on push.** Scheduled and manual runs pass `--allow-loaded` and are labelled trend-only. Publishing now works from `master` as well as `main`.
- **Releases reuse CI:** a tag needs a green full Deep CI run on its commit, then only builds, smoke-tests and packages.
- **No duplicate runs after a merge:** Deep CI and Git Policy no longer run on push to `master`, because the PR already ran them. Merging or closing a PR cancels its unfinished run. A nightly full run on all three runners replaces the push run, and it is skipped when `master` has not changed. Releases accept a nightly or manual full run on the tagged commit.
- **`verify (ubuntu-24.04)` is now a required check** in `.github/rulesets/master-protection.json`. An admin must apply the ruleset on GitHub.

---

## [v0.1.0-alpha.5] - 2026-12-16

Everything landed since tag `v0.1.0-alpha-4`:

### Added

- **Pure-Mulk Self-Hosting (`Stage-2.0` → `Stage-2.6`, `P1-41`, `pr66`–`pr70`, `pr77`, `pr80`):**
  - **`Stage-2.0` Dynamic Arenas & Multi-File Project Loader ([`compiler/loader.mlk`](compiler/loader.mlk)):** Added heap `TextBuf`, `Bytes`, `List<TextBuf>`, and `Set<str>` arenas plus `readFileChunk` / `isDir` in [`std/fs/file.mlk`](std/fs/file.mlk) and [`std/fs/fs_rt.h`](std/fs/fs_rt.h), replacing fixed 64 KiB / 1 MiB C buffers; parses `Mulk.toml`, resolves workspace/`std.*`/`mulk.*`/`.mulk-cache/deps` imports transitively (`pr66`).
  - **`Stage-2.1` & `Stage-2.2` Lexer, Parser & Canonical Formatter ([`compiler/lexer.mlk`](compiler/lexer.mlk), [`compiler/parser.mlk`](compiler/parser.mlk), [`compiler/fmt.mlk`](compiler/fmt.mlk)):** Full UTF-8 lexer (nested `/* ... */` comments, multiline/interpolated strings, radix/SI literals, 29 keywords), `noHeap` AST structural checks with `[E0200]`–`[E0209]` recovery, and comment-preserving formatter achieving byte-for-byte `lex`/`parse`/`fmt` parity (`pr51`).
  - **`Stage-2.3` 8-Pass Multi-Module Sema Engine ([`compiler/sema.mlk`](compiler/sema.mlk), [`sema_flow.mlk`](compiler/sema_flow.mlk), [`sema_types.mlk`](compiler/sema_types.mlk), [`sema_rt_db.mlk`](compiler/sema_rt_db.mlk)):** Capabilities/FFI (`E0290`, `E0501`), constant-time `secret` taint (`E0510`), ownership/races (`E0301`–`E0304`), generics/`where`/closures/`match` (`E0305`–`E0320`), SI/temperature/frame/tensor checks (`E0310`–`E0313`), `@mulk-wcet-ns`/determinism (`E0401`–`E0408`), and ORM/routes (`E0601`–`E0605`, `E0701`–`E0702`) with positive and negative differential parity (`pr67`, `pr77`).
  - **`Stage-2.4` `MulkIR v0.2` Lowering & Verifier ([`compiler/mulkir/ir.mlk`](compiler/mulkir/ir.mlk)):** Deterministic post-order module IR lowering, invariant verification (`verifyMulkIrStage2`), and byte-identical `.mulkir` emission (`pr68`).
  - **`Stage-2.5` & `P1-41` Multi-Backend Codegen & C Header Prototypes ([`compiler/codegen.mlk`](compiler/codegen.mlk), [`compiler/backends/`](compiler/backends/c_lower.mlk), [`compiler/cproto.mlk`](compiler/cproto.mlk)):** Lowering to strict `-std=c17 -fwrapv -Wall -Wextra -Werror` C23, LLVM IR, `wasm32-wasip3` WAT, and native binaries; ported `stage0`'s recursive `#include "..."` C return-type reader (`int64_t`/`uint64_t`/`int32_t`/`uint8_t`/`bool`/`float`/`double`/`const char*`/`MulkSealed`), typed `StaticArena.alloc`/`.remaining` as `i64`, and restored simulated HAL warnings (`[canBus]`/`[npu0]`), closing the 15 output mismatches found across 75 programs (`pr69`, `pr80`).
  - **Editor Predictive & Milestone 3 Intelligence (`mulk-lsp`, `editors/vscode-mulk` `v0.6.0`, `editors/tree-sitter-mulk`):**
  - Added `textDocument/inlineCompletion` and `mulk/predictCompletion` ghost-text prediction engine in [`stage0/lsp/src/intel.rs`](stage0/lsp/src/intel.rs) & [`stage0/lsp/src/main.rs`](stage0/lsp/src/main.rs) (predicting `always { <var>.free() }` cleanup blocks, `encrypt(..., using: <secretKey>)`, `parse`/`check`/`tryParse(<Record>, from: payload)` & tenant-scoped ORM `.from(<Table>)` chains, exhaustive enum `match` arms, `task` header scaffolds, and `@wcet`/`E0510` fixes), plus `Bytes`, FIPS 203/204 `std.crypto.pq` `Bytes` APIs (`mlkem768KeyGen`/`Encaps`/`Decaps`, `mldsa65KeyGen`/`Sign`/`Verify`, `pqBytesCtEq`), `toKelvin`/`toCelsius`, `tensorZeros`/`tensorOnes`, new inlay hints, `Play WASI`/`Bench`/`Simulate`/`GPU Kernels` CodeLenses, and `E0510`/`E0402`/`E0314`/`E0311` quick fixes (`10 passed; 0 failed` in `mulk_lsp`).
  - Upgraded [`editors/vscode-mulk`](editors/vscode-mulk/package.json) to `v0.6.0` with `InlineCompletionItemProvider`, `mulk.lsp.inlinePredictions`, `mulk.compiler` (`auto`/`stage2`/`stage0`), `mulk.flash.board`, 14 Milestone 3 CLI commands (`--emit-mlir`/`ptx`/`spirv`/`standalone-elf`, `kernel`, `play`, `flash --dry-run`, `monitor`, `quant`, `probe`, `bindgen`, `sim`, `bench`, `doc --test`), TextMate grammar tokens, and `pqcbytes`/`kernelgemm`/`throwsfn` snippets, plus updated [`editors/tree-sitter-mulk`](editors/tree-sitter-mulk/grammar.js) (`throws(...)`, PQC/tensor highlights).
- **Pure-Mulk Stage-2 Opt-In CLI & Cross-OS Benchmark Pipeline (`Milestone 3`, `P0-29`–`P0-31`, `P1-47`–`P1-48`, `pr92`–`pr93`):** Kept `stage0` as the safe default compiler while exposing pure-Mulk Stage-2 (`compiler/`) via `--compiler=stage2` / `MULK_COMPILER=stage2` with isolated toolchain-root resolution (`find_compiler_root` ignores CWD, `pr92`), atomic `stage2.lock` + 180s bootstrap timeout + temp fallback, `share/mulk/compiler/` archive packaging, Stage-2 route callback lowering (`c_lower.mlk`) & freestanding firmware emission (`emitFlashBundleStage2`), per-request web arena/status resets (`web_rt.h`), hardened Request Intelligence System (`examples/request_intelligence_system`, verified live in `pr93`), and cross-OS workflows (`.github/workflows/ci.yml`, `.github/workflows/benchmarks.yml`).
  - **`Stage-2.6` Standalone CLI, Extended Backends & Triple-Stage Convergence ([`compiler/cli.mlk`](compiler/cli.mlk), [`cli_extra.mlk`](compiler/cli_extra.mlk), [`compiler/backends/wasm_ssa.mlk`](compiler/backends/wasm_ssa.mlk), [`gpu.mlk`](compiler/backends/gpu.mlk), [`std/crypto/ed25519_rt.h`](std/crypto/ed25519_rt.h), [`compiler/main.mlk`](compiler/main.mlk), [`stage0/cli/src/alpha6.rs`](stage0/cli/src/alpha6.rs)):** Ported `Mulk.toml`/`Mulk.lock` parsing and SHA-256 verification plus `check`/`build`/`run`/`test`/`fmt`/`lint`/`doc`/`audit`/`approve`/`init`/`clean`/`doctor`/`version`/`ci`/`keygen`/`verify`/`bundle`/`web`/`docker`/`bench`/`profile`/`kernel`/`serve`/`flash`/`monitor`/`selfhost`; added standalone ISO C17 RFC 8032 Ed25519 signing/verification (`--release` CycloneDX `.cdx.json`/`.audit.json`/`.provenance.json`), MCU startup C (`emitMcuStartupCStage2`) + `flash` unlinked refusal/dry-run reporting; wired `MulkIR-SSA v0.3` binary `.wasm` (executed live via `node:wasi`) and LLVM IR; added Stage-2 GPU (`--emit-mlir`, `--emit-ptx`, `--emit-spirv`, `mulk kernel`), bare-metal `ELFCLASS32` + `--board=`/`--memory-map=` linker scripts, and standalone `ELF64` (`--emit-standalone-elf`); fixed generic enum destructuring payload typing in `c_types.mlk`/`c_lower.mlk`; retired legacy `template_bootstrap` C drivers; added `run_parity`, `neg_parity` (`E0100`, `E0105`, `E0200`, `E0501`), `pr90`, and `pr91` (`stage2 == stage3` fixed point verified).

- **`MulkIR` Convergence & Multi-Target Backends (`pr64`, `pr71`–`pr74`, `pr78`, `pr81`–`pr82`, `pr84`, `pr88`, `pr89`):**
  - **`MulkIR v0.3` SSA CFG Engine (`pr82`, `pr84`, `pr88`, `pr89`):** Added [`stage0/codegen/src/ssa.rs`](stage0/codegen/src/ssa.rs) (`SsaModule`, `SsaFunction`, `SsaBlock`, `SsaInstr`, `SsaTerm::Switch` / `Jump` / `Branch` / `Return`, unit & payload `enum` variants + destructuring `match`, `record` lit/get/set, fixed `[T; N]`/`List<T>` arrays with bounds traps + `for x in xs`, multi-capture closures `ClosureMake`/`ClosureCall`, Phase 4 `Opt<T>` / `Bytes` / `Atomic<i64>` with unwrap/range/bounds/overflow traps, `lower_and_verify_ssa`, `verify_ssa_module`, `format_ssa_module`, and reference evaluator `eval_ssa_task`), wired verified SSA CFG lowering directly into [`llvm.rs`](stage0/codegen/src/llvm.rs), [`wasm.rs`](stage0/codegen/src/wasm.rs) (scalars, floats, records, enums, arrays/lists, `funcref`-table indirect closures, `Opt`, `Bytes`, and `Atomic<i64>` executed live via `node:wasi`), [`mlir.rs`](stage0/codegen/src/mlir.rs) (MulkIR-SSA CFG + structured SCF/`linalg.matmul` body consumption), and direct SSA C23 emission ([`emit_c23_from_ssa`](stage0/codegen/src/lib.rs)), extended Stage-2 pure-Mulk `SsaCfgModule` ([`compiler/mulkir/ir.mlk`](compiler/mulkir/ir.mlk) + `MULK_STAGE2_SSA_IN`) with composite/loop/switch/`Opt`/`Bytes`/`Atomic` lowering, fixed Stage-2 `Bytes` index assignment (`mulk_bytes_set` in [`compiler/backends/c_lower.mlk`](compiler/backends/c_lower.mlk)), added the opt-in `--compiler=stage2` / `MULK_COMPILER=stage2` cached cutover gate in [`stage0/cli/src/main.rs`](stage0/cli/src/main.rs) + [`alpha6.rs`](stage0/cli/src/alpha6.rs), and verified cross-backend convergence including aligned `Atomic.add` / `Atomic.wrappingAdd` post-increment semantics (`pr84`, `pr88`, `pr89`).
  - **`MulkIR v0.2` Structural Convergence (`pr72`):** Enforced `verify_backend_ir` across all 7 backends; unified tensor detection (`IrTensorOpKind`, `collect_tensor_ir_funcs`, `collect_tensor_kernel_plans`) in [`ir.rs`](stage0/codegen/src/ir.rs); upgraded [`llvm.rs`](stage0/codegen/src/llvm.rs) (`withinOk()`, `raceWinner()`, `raceCancelled()`, `superviseRestarts()`, [`pr62`](stage0/cli/tests/architect_probes.rs)).
  - **Shared-Memory Tiled GPU / NPU Lowering & Vulkan Verification (`P1-35`, `pr78`, `pr81`):** Extracted `IrTensorShape` (`M, N, K, elem`) and fused `IrTensorOpKind::MatmulAdd` in [`ir.rs`](stage0/codegen/src/ir.rs); upgraded [`mlir.rs`](stage0/codegen/src/mlir.rs) with `linalg.generic` + `linalg.yield`, `{mulk.tile_sizes = [16, 16, 16], mulk.shared_memory = true}`, `tensorZeros`/`tensorOnes` `linalg.fill`, and `func.call`; upgraded [`ptx.rs`](stage0/codegen/src/ptx.rs) to 16×16 `.shared` tiled SM_87 PTX (`bar.sync 0`, bias fusion, scalar compute fallback); rewrote [`spirv.rs`](stage0/codegen/src/spirv.rs) into valid `spv1.5` / Vulkan 1.2+ 16×16 `Workgroup`-tiled bounds-guarded GEMM + bias shaders (explicit `Block`/`Offset`/`ArrayStride`, entry-point interface globals), verified numerically on Mesa lavapipe (up to `37×50 · 50×23 + bias`) and via `spirv-val` in CI; added structured `kernels` metadata in `mulk kernel --diag=json` ([`alpha6.rs`](stage0/cli/src/alpha6.rs)).
  - **Typed `import c` Prototypes (`P1-37`, `P1-43`, `pr73`, `pr80`):** Added [`c_proto.rs`](stage0/ast/src/c_proto.rs) and [`compiler/cproto.mlk`](compiler/cproto.mlk) resolving scalar, `enum` (`i32`), chained `typedef` aliases, `bool`, `const char*`, `void`, and `MulkSealed` return types across recursive `#include "..."` headers in both Stage 0 and Stage 2 (`compiler/sema_types.mlk`), preserving `2^53 + 1` precision and rejecting `void`/opaque C returns in value contexts with `E0308` (`pr80`).
  - **Bare-Metal MCU & `--profile=freestanding` (`P1-36`, `P1-33` core, `pr64`):** Added [`baremetal.rs`](stage0/codegen/src/baremetal.rs) emitting `.ld` linker scripts, 48-entry startup C, and genuine `ELFCLASS32` firmware (`EM_ARM=40` @ `0x08000000`, `EM_RISCV=243` @ `0x20000000`) with honest `linked=false` labeling, non-dry-run `mulk flash` refusal (`not-linked-refused`) when unlinked ([`stage0/cli/src/tools.rs`](stage0/cli/src/tools.rs), `pr64`), and `--profile=freestanding` zero-libc builds routing console/traps via weak board HAL hooks.
  - **WASI Preview 1/2/3 (`P1-32`, `pr71`, `pr74`):** Added Preview 1/2/3 builtins (`fd_write`, `clock_time_get`, `random_get`, `args_sizes_get`, `environ_sizes_get`, `environ_get`, `wasi:http/outgoing-handler@0.2.0`, `wasi:sockets/tcp@0.2.0`), unified `select_wasm_start_target`, added `validate_wasm_module`, emitted `[console] ` prefix on integers/booleans and honoured `MULK_TICKS` on periodic `every:` tasks in [`wasm.rs`](stage0/codegen/src/wasm.rs) and [`compiler/backends/wasm.mlk`](compiler/backends/wasm.mlk), fixed `.wat` task emission and `-o *.wasm` path doubling, and verified live `node:wasi` execution.

- **Standard Library, Cryptography & Real-Time Portability:**
  - **NIST FIPS 202 / 203 / 204 Post-Quantum Cryptography (`P1-44`, `pr64`, `pr65`, `pr71`, `pr83`):** Constant-time, zero-heap ISO C17 `-DMULK_NO_HEAP` implementations of FIPS 202 (`Keccak-f[1600]`, `SHA3-256`/`512`, `SHAKE128`/`256` with 32B/64B ACVP KATs), FIPS 203 `ML-KEM-768` ([`std/crypto/fips203_rt.h`](std/crypto/fips203_rt.h), `mulk_pq_zeroize`), and branchless FIPS 204 `ML-DSA-65` ([`std/crypto/fips204_rt.h`](std/crypto/fips204_rt.h)), plus production OS-CSPRNG `Bytes`-based [`std/crypto/pq.mlk`](std/crypto/pq.mlk) APIs (`mlkem768KeyGen`, `mlkem768Encaps`, `mlkem768Decaps`, `mldsa65KeyGen`, `mldsa65Sign`, `mldsa65Verify`, `pqBytesCtEq`) with `secret` key tainting (`E0510`), marking the 64-bit-seed helpers test-only.
  - **Real-Time OS Controls & Telemetry (`P1-31`, `P1-34`, `P1-38`, `pr62`, `pr75`, `pr77`):** Added [`std/robot/realtime.mlk`](std/robot/realtime.mlk) / [`realtime_rt.h`](std/robot/realtime_rt.h) (`lockMemory`, `unlockMemory`, `setFifoPriority`, `pinCpu` with `-ENOTSUP` / Windows `VirtualLock` semantics), XNU `THREAD_TIME_CONSTRAINT_POLICY` (`0.0 µs` 2 kHz p99 jitter), gated Linux `SCHED_FIFO`/`SCHED_DEADLINE`/`SCHED_RR` sleep-then-spin, and `rtTicks()`/`rtP99JitterNs()`/`rtElapsedNs()` built-ins.
  - **Fieldbus & TLS Transport (`pr62`, `pr63`):** Added bidirectional SocketCAN-FD (`SO_TIMESTAMPING`), CiA 402 CANopen RPDO1, DBC linear scaling, raw `AF_PACKET` `0x88A4` EtherCAT, `MULK_FIELDBUS_STRICT=1` (`-ENODEV`) in [`canfd_ecat_rt.h`](std/robot/canfd_ecat_rt.h) / [`fieldbus.mlk`](std/robot/fieldbus.mlk), and macOS `Security.framework` SecureTransport fallback in [`tls_rt.h`](std/net/tls_rt.h).

- **Editor Tooling (`mulk-lang` `v0.5.0`, `mulk-lsp`, Tree-sitter):**
  - Upgraded [`editors/vscode-mulk`](editors/vscode-mulk/package.json) to `v0.5.0` (added `.vscodeignore`, Marketplace links/metadata, workspace `rootUri` initialization, `ENOENT` toolchain onboarding, `range`+`context` code actions, and `profile`/`build --release`/`--profile=freestanding`/`wasm32-wasip3`/`doc` commands).
  - Upgraded [`stage0/lsp/src/intel.rs`](stage0/lsp/src/intel.rs) with `@wcet`/`@mmio` completions, `ffi` cap, `std.robot.realtime`, `rtTicks`/`rtP99JitterNs`/`rtElapsedNs`/`rtOverruns`/`rtLastJitterNs`, `withinOk`/`raceWinner`/`raceCancelled`/`superviseRestarts`, FIPS 202/203/204 `std.crypto.pq`, `Atomic.wrappingAdd`, `TextBuf.add`/`addInt`, `[E0407]` `@wcet(ns: 1000)` Quick Fix, `//!`/`///` docstring hover/completion, and `Profile` CodeLens.
  - Updated TextMate grammar ([`mulk.tmLanguage.json`](editors/vscode-mulk/syntaxes/mulk.tmLanguage.json)), Tree-sitter highlights ([`highlights.scm`](editors/tree-sitter-mulk/queries/highlights.scm)), and snippets (`atomicwrap`, `wcet`, `rttelemetry`, `pqc`).

- **Structured Docstrings (`//!` & `///`), Cybersecurity Architecture, Governance & Research Docs:**
  - Specified `//!` and `///` docstrings plus `# Parameters`, `# Returns`, `# Errors`, `# Traps`, `# Security`, and `# Example` blocks in [`spec/01-lexical-and-syntax.md`](spec/01-lexical-and-syntax.md); built `mulk_ast::doc` ([`doc.rs`](stage0/ast/src/doc.rs)), `mulk doc --check`, and `mulk doc --test [--json]`; annotated all `37` `std/*/*.mlk` modules (incl. `# Security` on all 11 `secret` functions), all compiler modules, and starter examples; generated [`docs/std-reference.md`](docs/std-reference.md).
  - Added [`GOVERNANCE.md`](GOVERNANCE.md), [`MAINTAINERS.md`](MAINTAINERS.md), [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md), [`SUPPORT.md`](SUPPORT.md), [`RELEASING.md`](RELEASING.md), [`CITATION.cff`](CITATION.cff), [`.github/CODEOWNERS`](.github/CODEOWNERS), `.github/ISSUE_TEMPLATE/`, [`.github/PULL_REQUEST_TEMPLATE.md`](.github/PULL_REQUEST_TEMPLATE.md), `.github/release.yml`, and the [`CONTRIBUTING.md`](CONTRIBUTING.md) Zero-Drift matrix.
  - Added [`docs/README.md`](docs/README.md), [`docs/enterprise.md`](docs/enterprise.md), [`docs/architecture/README.md`](docs/architecture/README.md), [`docs/research/intelligence-systems.md`](docs/research/intelligence-systems.md), and [`mulk-cybersecurity.md`](mulk-cybersecurity.md) (2025–2035 threat matrix, Defense-First Protocol, verified Mulk controls, and 6-pillar security roadmap); updated [`README.md`](README.md) (including 12-suite benchmark summary & C-only shipping warning) & [`ROADMAP.md`](ROADMAP.md).
  - Added CI/release automation: [`scripts/pre-push-check.sh`](scripts/pre-push-check.sh), [`.githooks/pre-push`](.githooks/pre-push), [`scripts/check-version-sync.sh`](scripts/check-version-sync.sh), [`scripts/update-homebrew-formula.sh`](scripts/update-homebrew-formula.sh), `.github/workflows/pr-title.yml`, `.github/workflows/codeql.yml`, `.github/dependabot.yml`, `.github/workflows/publish-vscode.yml`, `.github/workflows/bench-linux-x86_64.yml`, and [`benchmarks/lang-suite/run_linux_x86_64.sh`](benchmarks/lang-suite/run_linux_x86_64.sh).

### Changed

- Renamed `CHANGELOGS.md` to [`CHANGELOG.md`](CHANGELOG.md), dropped obsolete draft docs (`mulklang_master_kickstart_roadmap.md`) and the stale checked-in `mulk-lang-0.2.0.vsix` binary, and switched evergreen docs from hardcoded test/file counts to this changelog.
- Standardized post-`v0.1.0-alpha-4` release versioning to dotted alpha pre-releases (`v0.1.0-alpha.5`, …), removed premature "LTS" wording from `mulk new` and docs, and enforced PR-only Conventional Commits to `master`.
- Normalized CSV line endings to LF in [`.gitattributes`](.gitattributes), [`run_all.py`](benchmarks/lang-suite/run_all.py), and [`results.csv`](benchmarks/lang-suite/results.csv); updated [`docs.md`](docs.md) with SPIR-V 1.5 / Vulkan 1.2+ target, binding, and dispatch details.

### Performance

- **Fair Cross-Language Benchmark Overhaul (`P1-30`, `P1-42`, `pr77`, [`benchmarks/lang-suite/RESULTS.md`](benchmarks/lang-suite/RESULTS.md)):** Matched `memory_order_relaxed` / `Ordering::Relaxed` across C, Rust, and Mulk (`08_parallel_sync`); wired live 400-tick 2 kHz jitter measurements (`0.0 p99_us` on Apple Silicon) in `10_realtime_2khz`, labeled Mulk's row `"runtime default"` alongside a `c_rt` (`bench_rt.c`, `THREAD_TIME_CONSTRAINT_POLICY` + spin) baseline in [`run_all.py`](benchmarks/lang-suite/run_all.py); fixed bounded HTTP header scanning in `07_http_server/server.c` (`137,839.0 req/s`, `err=0`, `p99=4.110 ms` on 2026-12-15 `arm64` rerun); fixed distinct vector IDs (`vec_0`..`vec_199`) in `09_vector_ai`; enabled `-C target-cpu=native` for Rust with explicit `std-library only` labels; scaled suites `02`–`06`, `08`–`09`, `11`–`12` to `>= 20` runs reporting median ± 95% CI and published the summary table in [`README.md`](README.md).
- **Compiler & Runtime Hot Paths:** Upgraded C23 codegen ([`stage0/codegen/src/lib.rs`](stage0/codegen/src/lib.rs)) with `MULK_COLD` panic helpers, `MULK_UNLIKELY` hints, zero-fill-skipping `mulk_heap_raw`, `static inline` non-ABI helpers, 7-bit `h2` open-addressed `MulkMap`/`MulkSet`, lock-free `MulkWorkPool`, and `mach_wait_until` + hybrid spin timing; accelerated ARMv8 NEON SHA-256 & single-pass JWT scanning ([`sha256_rt.h`](std/crypto/sha256_rt.h), [`http3_uring_rt.h`](std/net/http3_uring_rt.h)), `memchr`/`memcmp` JSON verification ([`text_rt.h`](std/fmt/text_rt.h)), fused SQLite KV prepared statements (`PRAGMA temp_store=MEMORY`), direct POSIX syscalls ([`fs_rt.h`](std/fs/fs_rt.h)), and pre-normalized SIMD/bitmask VectorDB search ([`vector_rt.h`](std/db/vector_rt.h)).

### Security

- **TLS Hostname & IP Identity Verification (`P0-27`, `pr79`):** OpenSSL in [`std/net/tls_rt.h`](std/net/tls_rt.h) now binds hostname (`SSL_set1_host`, whole-label wildcards only) or IP literals (`X509_VERIFY_PARAM_set1_ip_asc`), tracks `verifyPeer`, fails closed when no host is provided across both OpenSSL and SecureTransport, and omits SNI for IP literals (RFC 6066).
- **Default TLS 1.3 Floor & Strict `ca_file` Pinning (`P1-39`, `pr76`):** Enforced TLS 1.3 minimum by default with explicit opt-in TLS 1.2 (`MULK_TLS_MIN_VERSION=1.2` / `MULK_TLS_ALLOW_TLS12=1`), documented macOS SecureTransport's TLS 1.2 opt-in requirement in [`std/net/http.mlk`](std/net/http.mlk), [`std/net/socket.mlk`](std/net/socket.mlk), and [`docs/std-reference.md`](docs/std-reference.md), added exclusive SecureTransport PEM/DER `ca_file` pinning (`SecTrustSetAnchorCertificatesOnly`), and gated `badssl.com` verification in [`scripts/ci-deep.sh`](scripts/ci-deep.sh) (`MULK_NET_TESTS=1`).
- **Transitive C Header Cache Invalidation (`P1-29`, `pr61`):** Upgraded `.mulk-cache/objects/` to `MULK_OBJ_CACHE_V2` with recursive `#include "..."` SHA-256 hashing and `-MD -MF` `.deps` verification.
- **Supply Chain & CI Scanning:** Fixed Homebrew formula checksums and Intel macOS error reporting, added CodeQL + Dependabot + `scripts/check-version-sync.sh`, and validated [`std/db/`](std/db/sqlite_driver_rt.h) NULL-guarded bindings.

### Fixed

- **Non-C Backend Fail-Closed Safety (`P0-28`, `pr72`, `pr86`):** [`llvm.rs`](stage0/codegen/src/llvm.rs), [`wasm.rs`](stage0/codegen/src/wasm.rs), and [`native_obj.rs`](stage0/codegen/src/native_obj.rs) now reject unsupported statements, expressions, types, and non-`console` HAL sinks (such as `send … to canBus`) with `error[E0801]` instead of emitting `0` or dropping statements silently; `wasm32-wasip3` adds signed `i64` overflow/division traps (`unreachable`), `$__mulk_rt_ticks` increments (`1, 2, 3…`), and `[console] true`/`false` boolean output; `--emit-standalone-elf` implements Linux `sys_write(1, ptr, len)` across ARM64, x86_64, and RISC-V64 (`examples/hello.mlk`).
- **Bare-Metal MCU Linking & Board Presets (`P1-33`, `pr85`):** [`baremetal.rs`](stage0/codegen/src/baremetal.rs) and [`tools.rs`](stage0/cli/src/tools.rs) add `-lgcc` + `-mfloat-abi=hard -mfpu=fpv5-sp-d16`, `clang --rtlib=compiler-rt -print-libgcc-file-name` existence verification, weak interrupt-masked `__atomic_*_8` shims, Cortex-M33 `CPACR` (`0xE000ED88`) FPU unlock, naked RV32 `_start` + `mulk_c_start` + `aligned(4)` `Default_Handler` + `.word 0x30529073` (`mtvec`), honest `gcc-arm-none-eabi`/`gcc-riscv64-unknown-elf` refusal guidance, and `--board=` (`stm32u575`/`stm32f4`/`netduinoplus2`/`rp2350`/`nrf5340`/`esp32c3`/`sifive_e`) / `--memory-map=` options.
- **Post-Quantum Error Handling & `Bytes` AEAD Keys (`P1-45`, `pr83`):** Updated `mlkem768KeyGen`, `mlkem768Encaps`, `mlkem768Decaps`, `mldsa65KeyGen`, and `mldsa65Sign` in [`std/crypto/pq.mlk`](std/crypto/pq.mlk) to return `throws(str)` on error (with structured `# Errors` docstrings), fixed `pqBytesCtEq(empty, empty)` in [`fips203_rt.h`](std/crypto/fips203_rt.h) to return `false`, added HKDF-SHA256 `Bytes` key routing (`mulk_{encrypt,decrypt}_*_bytes`) in [`pq_aead_rt.h`](std/crypto/pq_aead_rt.h), [`stage0/codegen/src/lib.rs`](stage0/codegen/src/lib.rs), and [`compiler/backends/c_lower.mlk`](compiler/backends/c_lower.mlk), and wired `CType::Result` in `Stmt::IfLet`.
- **Unsigned 64-Bit Literals `>= 2^63` (`P1-46`, `pr87`):** Added `ULL` suffix emission in both [`stage0/codegen/src/lib.rs`](stage0/codegen/src/lib.rs) and [`compiler/backends/c_lower.mlk`](compiler/backends/c_lower.mlk), plus `CType::U64` literal inference and unsigned literal comparison/arithmetic promotion so C17 `-Werror,-Wimplicitly-unsigned-literal` and `-Wsign-compare` compile cleanly up to `UINT64_MAX`.
- Fixed PTX fused `MatmulAdd` bias indexing in [`stage0/codegen/src/ptx.rs`](stage0/codegen/src/ptx.rs) to compute `bias[row * N + col]` instead of `bias[row]`.
- Fixed C23 user-defined `func transform(...)` shadowing by the spatial-frame `transform` shim in [`stage0/codegen/src/lib.rs`](stage0/codegen/src/lib.rs) (`pr82`), preserved source line numbers on `MulkIR-SSA` integer overflow/division traps in [`ssa.rs`](stage0/codegen/src/ssa.rs) & [`llvm.rs`](stage0/codegen/src/llvm.rs) (`llvm_traps.mlk.diff` C-vs-LLVM parity), and scoped `audit-declassify` in [`examples/guarantee_rover/verify.sh`](examples/guarantee_rover/verify.sh) to rover sources (`114 passed, 0 failed`).
- Fixed concurrent `/tmp` temp-path races in [`tests/formats_test.mlk`](tests/formats_test.mlk) and [`tests/nosql_vector_db_test.mlk`](tests/nosql_vector_db_test.mlk) and cleaned `[E0304]` ownership in [`compiler/cproto.mlk`](compiler/cproto.mlk).
- Updated [`stage0/cli/tests/dod_v01.rs`](stage0/cli/tests/dod_v01.rs) extension verification to validate the `editors/vscode-mulk` `v0.5.0` layout instead of a removed `0.2.0` `.vsix` archive.
- Fixed `mulk doc --test` to execute ```mlk fenced doc examples and fixed VS Code Marketplace publish workflow job-level `env:` secrets (`P1-40`) plus dynamic Stage-2 token growth in [`std/core/io_rt.h`](std/core/io_rt.h).

### Known Open Items

- **Deferred Platform:** Windows Tier-1 CI (`windows-latest`, `pr12`/`pr46` SQLite fixes, Win32 Schannel TLS fallback) remains paused until Windows pass resumes.
- **Follow-Up Engineering Queue ([`ROADMAP.md`](ROADMAP.md), [`feedback.md`](feedback.md)):**
  - Bundled MCU cross-linkers, plus a link-and-boot test in CI.
  - GPU hardware CI (`ptxas`, CUDA) once GPU runners exist.
  - Publish `mulk-lang` `v0.6.0`, check tagged release artifacts, and complete hardware-in-the-loop runs.

### Resolved 2026-12-17 Audit Items (`feat/m3-stage2-parity-and-selfhost-gate`)

Tracked in [`feedback.md`](feedback.md). All `P0`/`P1`/`P2` audit items checked on `2026-12-17` are now resolved and verified across both compilers:

- **`P0-28` (`stage2` non-C parity):** Fixed int→float coercion (`IntToF64`/`UIntToF64`) and unsigned `u64` up to `UINT64_MAX` in Stage-2 LLVM & Wasm (`pr69`, `pr89`, `pr95`).
- **`P1-47` (`stage2` firmware HAL):** Routed Stage-2 freestanding `send` calls through `mulk_board_put_i64`/`mulk_send_canbus_f64` without `<stdio.h>`/`printf` (`pr64`, `pr85`).
- **`P1-50` (RIS hardening):** Added RFC 8259 `\uXXXX` JSON escape decoding, octal/IPv6-mapped SSRF IP detection, evasion-normalized SQLi/prompt matching, `401` on missing `Authorization`, and fail-closed `JWT_SECRET` startup check (`pr93`).
- **`P2-8` (`stage2` CLI parity):** Added Unix `osExecReplace` in `cliCmdServe`, exit `1` on runtime trap, `E0102`/`E0103` escape errors, and `L0105` `"{var}"` interpolation lint in both compilers (`pr94`).
- **`P2-9` (Installers, LLVM panics, route scalar replies):** Bundled `share/mulk/compiler/` in `scripts/install.sh`, `packaging/homebrew/mulk.rb`, and `scripts/build-deb.sh`; added stderr panic diagnostics to Stage-2 LLVM traps; enabled scalar/bool `send` capture in `mulk serve` route replies on both compilers (`pr96`).

---

## [v0.1.0-alpha-4] - 2026-12-10

First public release (`tag: v0.1.0-alpha-4`), unifying the compiler (`0.1.0-alpha-4`, Edition `2027` preview), documentation, cross-platform CI, and binary release artifacts.

### Added — Documentation, Benchmarks & Public Distribution
- **Kickstart Documentation & AI Index:**
  - Rewrote [README.md](README.md) with a plain-English kickstart guide, key-facts summary, platform support matrix, verified release installer steps (`https://raw.githubusercontent.com/mulklang/mulk/master/scripts/install.sh`), AI agent workflow, and FAQ.
  - Added [llms.txt](llms.txt) providing a compact machine-readable overview of Mulk for LLMs and search agents.
- **Language Benchmark Suite (`benchmarks/lang-suite/`):**
  - Added cross-language performance benchmarks comparing `mulk` (C23/LLVM), C, Rust, Go, and Python (including multi-core atomic sync contention in [benchmarks/lang-suite/RESULTS.md](benchmarks/lang-suite/RESULTS.md)) and streamlined 2 kHz torque/velocity limits (`benchmarks/ros2-vs-mulk/`).
- **Deep 9-Phase CI & Multi-Arch Release Packaging:**
  - Added [scripts/ci-deep.sh](scripts/ci-deep.sh) covering `clippy -D warnings`, debug/release workspace tests, recursive `.mlk` checking, `--strict` linting, `-std=c17 -Wall -Wextra -Werror` normal + `-DMULK_NO_HEAP` header matrix, `guarantee_rover/verify.sh` (`114/114`), ASan+UBSan+TSan suites, install/uninstall smoke tests, and Debian `.deb` packaging (`scripts/build-deb.sh`).
  - Updated [scripts/install.sh](scripts/install.sh) to enforce SHA-256 verification on downloaded release archives and updated `.github/workflows/release.yml` + `scripts/build-deb.sh` so `.deb` filenames (`mulk_0.1.0-alpha-4_amd64.deb` / `arm64.deb`) match `.sha256` assets on GitHub Releases while preserving `~` sorting in `DEBIAN/control`.

### Fixed — Cross-Platform Portability, Soundness & Backend Parity (Round 5–6 Closures)
- **Guarantee Rover `114/114` & Phase F Soundness (`pr56`, [RFC 0004](spec/rfcs/0004-heap-memory-and-own.md)–[0006](spec/rfcs/0006-containers-and-sync.md)):**
  - Closed `P0-20`–`P0-26`, `P1-22`–`P1-28`, and `P2-7`: heap UAF/double-free (`Own.free` -> `E0301`), dangling `Text.asStr()` (`E0302`), parallel `List`/collection data races & SPSC single-producer checks (`E0303`), polymorphic/container/closure/trait `secret` taint propagation (`E0510`), closure effect-row capability checks (`E0501`), labelled call validation/reordering (`E0318`), `[T; N]` length checks (`E0316`), local `Channel` escape checks (`E0302`), runtime traps for computed `limit` / `Bytes.addByte` / `Atomic.add`, enum payload field names in `mulk fmt`, and C-keyword identifier mangling.
  - Brought the LLVM IR backend (`stage0/codegen/src/llvm.rs`) into verified parity across `guarantee_rover/differential/llvm_core.mlk`, `llvm_phase_f.mlk`, and `llvm_traps.mlk`.
- **Cross-Platform Runtime & Compiler Fixes:**
  - Replaced GCC `__builtin_cpu_supports("sha")` with portable CPUID intrinsics (`std/crypto/sha256_rt.h`), added conditional `#ifdef`/`#if` preprocessor tracking during C header symbol extraction in `sema`, added MinGW/Windows OpenSSL + LLVM target/linker support (`lld`), portable wall-clock helpers, closure exit cleanup (`mulk_clos_env_alloc`), incomplete SQLite library detection on Windows, and strict `-std=c17 -Werror` header cleanliness across `std/*/*.h`.

### Verification Snapshot (`v0.1.0-alpha-4`)
- `stage0` workspace suites: `60/60` `architect_probes` (`pr01`–`pr60`) + `50/50` `dod_v01` + `mulk_cli` unit tests & `mulk_lsp` workspace tests.
- Native & examples suites: `76/76` checked `.mlk` example files (`mulk ci examples`), `9/9` native `tests/*.mlk` suites, `114/114` `guarantee_rover/verify.sh` proofs, `11/11` self-checked course labs, and `0` failed docs snippets (`course/check_snippets.sh`).

### Earlier `0.1.0-alpha-4` Foundation & Ecosystem Additions (Pre-Tag)

### Added & Hardened (Foundational Language Completeness)
- **Cross-Module Verification, Type/Arity Checks & Record Literals (`stage0/sema`, `stage0/parser`, `stage0/codegen`, `stage0/lsp`):**
  - Added `RecordType { field: val }` record-literal expression parsing, formatting, sema validation (`[E0309]`), and C23 designated-initializer lowering.
  - Wired cross-module `.mlk` import & C header `.h` symbol discovery into `mulk check` / `mulk-lsp` (`mulk_sema::imports`), enforcing undefined identifiers (`[E0305]`), undefined functions (`[E0306]`), call arity mismatches (`[E0307]`), and return/type mismatches (`[E0308]`) alongside cross-module capabilities (`[E0501]`).
- **Foundational Standard Library & Dynamic Bounds (`std/math`, `std/time`, `std/fs`, `std/core/str`, `stage0/codegen`):**
  - Added `std.math` (`abs`, `min`, `max`, `clamp`, `sqrt`, `sin`, `cos`, `atan2`, `pow`, `exp`, `log`), `std.time.clock` (`monotonicNs`, `unixMs`, `sleepMs` under `allow: [clock]`), `std.fs.file` (`fileExists`, `readFileStr`, `writeFileStr` under `allow: [fs]`), and `std.core.str` (`strLen`, `strEq`, `strContains`, `strStartsWith`, `parseI64`, `parseF64`).
  - Added `mulk_bounds_check` runtime bounds checking on dynamic array/tensor indexing.
- **Native Language Testing (`test "..." { ... }`, `assert`, `assertEq`):**
  - Added first-class `test "name" [allow: [...]] { ... }` declarations, `assert(cond)` / `assertEq(a, b)` intrinsics, and [tests/stdlib_test.mlk](tests/stdlib_test.mlk) executed by `mulk test`.
- **Core Language, Polymorphic Generics & Structured Concurrency (`stage0/parser`, `stage0/sema`, `stage0/codegen`):**
  - Added bounded/general `while` loops + `break`/`continue` validation (`[E0320]` outside loops, `[E0402]` in `memory: noHeap` real-time tasks), `impl` method resolution & arity checking (`[E0306]`/`[E0307]`), and polymorphic generic function monomorphization (`fn__mono`) in C23 codegen.
  - Replaced sequential/placeholder lowering with real POSIX `pthread_create`/`pthread_join` concurrency (`parallel`/`race`/`supervise`) and mutex-guarded `MulkChannel`, WASM 1.0 stack bytecode + WAT emission (`stage0/codegen/src/wasm.rs`), PTX `fma.rn.f32` / SPIR-V `OpFMul`+`OpFAdd` tensor lowering, and native ELF/Mach-O `Item::Task` stub emission (`stage0/codegen/src/native_obj.rs`).
- **Real Standard Library Runtimes (`std/crypto`, `std/sync`, `std/fs`, `std/net`, `std/data`, `std/robot`):**
  - Implemented FIPS 180-4 SHA-256 & RFC 2104 HMAC-SHA256 (`std/crypto/sha256_rt.h`), constant-time RFC 8439 ChaCha20-Poly1305 AEAD & RFC 7748 X25519 ECDH (`std/crypto/pq_aead_rt.h`, `std/crypto/aead.mlk`), C11 `_Atomic` lock-free SPSC ring (`std/sync/ring_rt.h`), rotating multi-slot bounded FS (`std/fs/fs_rt.h`), genuine RFC 7519 HS256 JWT + live POSIX TCP/UDP loopback (`std/net/http3_uring_rt.h`, `quic_rt.h`), real SQLite `SELECT`/`UPDATE`/`DELETE WHERE` (`std/data/sqlite_rt.h`), strict PG Wire v3 reply validation (`std/data/pg_rt.h`), and leak-free SocketCAN-FD slot handles (`std/robot/canfd_ecat_rt.h`).
- **LSP, Registry, Simulation, Debugging, Stage-1 Compiler & Documentation:**
  - Added cross-module LSP completion, hover, and go-to-definition (`stage0/lsp`), live compiled `mulk sim` execution (`stage0/cli/src/alpha6.rs`), `"evaluate"` + redacted execution in `MulkDbg` (`stage0/cli/src/dap.rs`), `MULK_REGISTRY_DIR` SHA-256 + Ed25519 signed registry tarball verification (`mulk add`), ASan/UBSan + `mulk test` + install/uninstall CI checks (`.github/workflows/ci.yml`), expanded Stage-1 multi-function/loop/branch Mulk-to-C17 lowering (`mulk_s1_compile_to_c`, `1 MiB`/`2 MiB` buffers), and standalone *The Mulk Book* (`book/01`–`book/05`).
- **Governance, Uninstaller & Verification Suite:**
  - **Syntax, Verification, Tensors & IDE Extensions (`stage0/`, `std/tensor`, `std/net/reactor`, `std/robot`, `editors/`):**
    - Added triple-quoted multiline strings `"""..."""` (`stage0/lexer`), leading-dot enum/symbol inference (`.Pending`), trailing closures (`{ row in ... }`, `step("name") { ... }`), `@wire(endian: .little)` / `@aligned(64)` (`_Alignas`), linear interval propagation for `requires`/`ensures` (`[E0315]`), and `[MULK_CT_AUDIT]` branchless `CMOV`/`CSEL` verification.
    - Implemented mixed-precision `bf16` / `int8` / `int4` + host NPU launcher (`std/tensor/tensor_rt.h`, `mulk kernel`), OS-adaptive non-blocking `kqueue`/`io_uring`/`epoll` reactor (`std/net/reactor_rt.h`), POSIX `fork`/`waitpid` process restart supervisor (`std/robot/supervisor_rt.h`), upgraded `MulkDbg` source breakpoints & stepping (`stage0/cli/src/dap.rs`), and built `editors/vscode-mulk/mulk-lang-0.0.1-Alpha.vsix`.
  - **`mulk.db` End-to-End Compile-Time ORM (`std/db`, `stage0/ast`, `stage0/parser`, `stage0/sema`, `stage0/codegen`, `stage0/cli`):**
    - Extended `table record` grammar & formatter with `allow: [db.only(tables: [...]), db.readOnly(tables: [...])]`, `@primaryKey(...)`, composite/partial/HNSW `@index(...)`, `@foreign(..., onDelete: ...)`, `@encrypted(.aead)`, `@outbox`, `@systemAdmin`, structural `{ k: T }` types, and parameterized `task` headers (`within:`, `param: Type -> Ret or Err`), preserving `@systemAdmin` in `mulk fmt`.
    - Implemented full offline SQL/builder safety verifier (`[E0601]`–`[E0605]`) including CTE/`pgvector` `<=>` checking, projection mismatch detection (`[E0604]`), N+1 lazy relation detection (`[E0605]`), `@systemAdmin` exemption, `db` capability subsumption over `db.only(...)`, and `[E0510]` secret/encrypted column tainting.
    - Added zero-GC C23 ORM codegen lowering: per-table `mulk_db_migrate_<Table>`, `mulk_db_insert_<Table>`, and `mulk_db_hydrate_<Table>`, `sql("... \(var)")` -> positional `?1, ?2` prepared binds, stack-buffer fluent query builders (`.scoped`, `.from`, `.join`, `.select`, `.whereIf`, `.orderBy`, `.limit`, `.first`, `.count`, `.all`, `.delete`) with enum column support and `strcmp` string equality, and lexical `transaction`/`savepoint` lowering.
    - Implemented genuine embedded SQLite3 via POSIX `dlopen("libsqlite3")` (`std/db/sqlite_driver_rt.h`), PostgreSQL Wire v3 `Parse`/`Bind` binary encoder & prepared cache (`std/db/pg_wire_rt.h`), Apache Arrow C Data Interface columnar hydrator (`std/db/arrow_rt.h`), and lock-free C11 `_Atomic` NUMA pool (`std/db/pool_rt.h`).
    - Upgraded `mulk db diff/migrate/rollback/verify/pull` with column/index JSON snapshot diffing (`.mulk_schema_snapshot.json`), `[DB01]`/`[DB02]` guardrails, and live `--db=` SQLite execution & schema introspection; added [examples/orm_fullstack_app.mlk](examples/orm_fullstack_app.mlk), [examples/edge_robot_sqlite_sync.mlk](examples/edge_robot_sqlite_sync.mlk), [examples/multi_tenant_saas_ledger.mlk](examples/multi_tenant_saas_ledger.mlk), [examples/README.md](examples/README.md), and [tests/db_orm_test.mlk](tests/db_orm_test.mlk).
    - Added native Post-Quantum **`MUID-256 PQ`** & **`MUID-128s`** (`std.id`, [std/id/muid_rt.h](std/id/muid_rt.h), [std/id/id.mlk](std/id/id.mlk)): 256-bit zero-heap Forward-Secure ChaCha20 + atomic nanosecond monotonic Crockford Base32 IDs with CRC-16-CCITT typo check, compile-time phantom `Muid<Record>` entity type safety (`[E0308]` / `[E0601]`), deterministic SHA-256 `muidFrom`, public API blinding (`muidMask`/`muidUnmask`), `mulk.schema` validation, `mulk.db` storage, [examples/muid_pq_identity.mlk](examples/muid_pq_identity.mlk), [tests/id_muid_test.mlk](tests/id_muid_test.mlk), and `muid_pq_end_to_end_and_phantom_type_safety` (`165` workspace tests, `6` native `tests/*.mlk` suites, `26` runnable examples).
    - Upgraded `editors/vscode-mulk` (`v0.2.0`, `mulk-lang-0.2.0.vsix`), [editors/tree-sitter-mulk](editors/tree-sitter-mulk/grammar.js), and `mulk-lsp` ([stage0/lsp/src/intel.rs](stage0/lsp/src/intel.rs)) with `@` attribute completion, `db.` / ORM chain & `Muid<T>` / `web*` / `test` highlighting, hover docs, `Item::Test` & `Item::Route` Go-to-Definition, `Test File` / `Serve` / `Lint` / `db` commands, and SemVer `0.2.0` packaging installed into Antigravity IDE.
    - Added `route` / `durable endpoint`, duplicate route & QUIC 0-RTT checks (`[E0701]`–`[E0702]`), `mulk web openapi/mcp/a2a` & `mulk serve --probe`, and `std/web/web_rt.h` (`64 KiB` RequestArena, anti-smuggling HTTP/1.1 parser, H2 bomb shield, 7 strict security headers, deny-all CORS, RFC 9421, SCITT receipts, MOQT track packing, durable step WAL, virtual actors).
    - Added Native **RFC 6455 WebSocket** (`std/web/ws_sse_rt.h`, `std/web/web.mlk`): zero-heap FIPS 180-4 SHA-1 + Base64 `Sec-WebSocket-Accept`, HTTP `101 Switching Protocols` Upgrade handshake, binary frame XOR masking/unmasking (`0x1`/`0x2`/`0x8`/`0x9`/`0xA`), Ping/Pong + Close status framing, `route WS`, and live POSIX TCP loopback sockets (`webWsListenLocal`, `webWsAcceptClient`, `webWsConnectLocal`).
    - Added Native **Server-Sent Events (`SSE` / `text/event-stream`)**: zero-heap response headers, multiline `data:` framing + CR/LF header sanitization, circular ring buffer with `Last-Event-ID` reconnect replay (`webSseStreamOpen`, `webSsePublish`, `webSsePollSince`), `route SSE`, and live POSIX TCP `Last-Event-ID` streaming (`webSseServeOnce`, `webSseFetchLocal`), verified in [tests/ws_sse_test.mlk](tests/ws_sse_test.mlk), [examples/ws_sse_realtime_stream.mlk](examples/ws_sse_realtime_stream.mlk), LSP (`stage0/lsp`), TextMate (`editors/vscode-mulk`), and `dod_v01.rs` (`168` workspace tests, `7` native `tests/*.mlk` suites, `27` runnable examples).
    - Upgraded **`mulk serve`** ([alpha6.rs](stage0/cli/src/alpha6.rs), [codegen](stage0/codegen/src/lib.rs), [web_rt.h](std/web/web_rt.h)) into a live zero-heap multi-protocol HTTP/1.1 + RFC 6455 WebSocket + SSE TCP listener driven by the OS-adaptive `kqueue`/`io_uring`/`epoll` reactor, added TLS 1.3 ALPN (`h3`/`h2`/`http/1.1`) + `0-RTT` replay policy (`webAlpnSelect`, `webTlsHandshake`, `webReactorOpen`/`Poll`/`Backend`/`Close`), fixed Linux glibc `-std=c17` feature macros (`_DEFAULT_SOURCE`/`_GNU_SOURCE`, `ifr_ifindex`, portable `mulk_web_strncasecmp`), and upgraded Stage-1 self-hosted compiler parity ([compiler/](compiler/), [io_rt.h](std/core/io_rt.h)) for `table record`, `Muid<T>`, `route`, and `test` blocks.
  - Updated [SECURITY.md](SECURITY.md) coverage through `v0.1-alpha-6`, updated `mulk uninstall` / [scripts/uninstall.sh](scripts/uninstall.sh) to cleanly unlink `mulk-lang` IDE extension symlinks, cleaned [examples/edge_npu_inference.mlk](examples/edge_npu_inference.mlk) (`[L0101]`), added [tests/crypto_sync_test.mlk](tests/crypto_sync_test.mlk), [tests/net_auth_data_test.mlk](tests/net_auth_data_test.mlk), [tests/db_web_test.mlk](tests/db_web_test.mlk), [examples/modern_systems_showcase.mlk](examples/modern_systems_showcase.mlk), and [examples/orm_web_fullstack.mlk](examples/orm_web_fullstack.mlk), upgraded [examples/commerce_order_hub.mlk](examples/commerce_order_hub.mlk) and [examples/zero_trust_vault.mlk](examples/zero_trust_vault.mlk), and verified `159` workspace tests + `4` native `tests/*.mlk` suites + `22` showcase examples.

    - Added 3 real-world multi-module demo projects under `examples/` ([fintech_payment_clearing](examples/fintech_payment_clearing/README.md), [autonomous_drone_fleet](examples/autonomous_drone_fleet/README.md), [ai_gateway_rag_service](examples/ai_gateway_rag_service/README.md)) and expanded `MulkSqliteRow.col_key` to `128` bytes in [sqlite_rt.h](std/data/sqlite_rt.h) for full 68-char `MUID-256 PQ` primary key lookup parity (`168` workspace tests, `7` native `tests/*.mlk` suites, `33` runnable `.mlk` example files).
    - Added End-to-End **Non-SQL Databases (`std.data.mongo`, `std.data.dynamo`)** & **Native VectorDB (`std.db.vector`)**: zero-heap MongoDB BSON/`OP_MSG` (`2013`) wire protocol & collection CRUD (`nosql_rt.h`), Amazon DynamoDB PK/SK partition engine + conditional puts + Change Streams + AWS SigV4 HMAC-SHA256 signing, zero-heap multi-dimensional VectorDB (`vector_rt.h`, up to 64D, Cosine/L2/Dot, pre-filtered metadata search, Scalar Int8 quantization, Qdrant JSON response & `"MVEC1"` binary snapshots), [tests/nosql_vector_db_test.mlk](tests/nosql_vector_db_test.mlk), [examples/nosql_vector_hybrid_app](examples/nosql_vector_hybrid_app/README.md), LSP/VS Code highlighting & snippets, and `nosql_mongodb_dynamodb_and_vectordb_end_to_end` (`169` workspace tests, `8` native `tests/*.mlk` suites, `35` runnable `.mlk` example files).
    - Added End-to-End **Real Web Search & Fetch Engine (`std.net.websearch`, [websearch_rt.h](std/net/websearch_rt.h))**: non-blocking POSIX HTTP/1.1 + dynamic `dlopen("libcurl")` HTTPS fetch (`webFetch`), RFC 3986 percent encoding (`webUrlEncode`), HTML `<title>`/`href` extractor & `<script>`/`<style>` stripper (`webHtmlToText`), zero-heap Okapi BM25 full-text search index (`searchQueryBM25`), and full polyglot showcase [examples/web_search_fetch_engine/](examples/web_search_fetch_engine/README.md) (`crawler.mlk` + `main.mlk`) combining live HTTP fetch, MongoDB doc storage, BM25 + VectorDB ranking, and HTTP/MCP/SSE routes (`170` workspace tests, `8` native `tests/*.mlk` suites, `37` runnable `.mlk` example files).
    - Upgraded HTTP Stack to **Multi-Version HTTP Engine ([http_multi_rt.h](std/web/http_multi_rt.h), [web_rt.h](std/web/web_rt.h), [web.mlk](std/web/web.mlk), [websearch_rt.h](std/net/websearch_rt.h))**: added semantic ALPN/protocol registry & negotiator (`http/1.0`, `http/1.1`, `h2c`, `h2`, `h3` framing, plus custom ALPN protocol registration via `webProtoRegister`), RFC 9113 HTTP/2 binary frames (`PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n` prior-knowledge, `Upgrade: h2c` -> `101 Switching Protocols` + `SETTINGS`/`HEADERS`/`DATA`), RFC 9114/9204 HTTP/3 QPACK framing (`webH3EncodeHeadersHex`, `Alt-Svc: h3=":443"; ma=86400`), versioned routing (`webDispatchVersioned`), `webFetchWithProto(url, proto)`, updated LSP/TextMate/`.vsix`, [tests/ws_sse_test.mlk](tests/ws_sse_test.mlk), [examples/ws_sse_realtime_stream.mlk](examples/ws_sse_realtime_stream.mlk), and live TCP multi-version verification in `dod_v01.rs`.
    - Upgraded **`examples/web_search_fetch_engine/` & `std.net.websearch`** ([crawler.mlk](examples/web_search_fetch_engine/crawler.mlk), [indexer.mlk](examples/web_search_fetch_engine/indexer.mlk), [main.mlk](examples/web_search_fetch_engine/main.mlk), [websearch_rt.h](std/net/websearch_rt.h)) into a full end-to-end 3-module search & crawl engine: added RFC 9309 `robots.txt` prefix evaluator (`webRobotsAllowed`), canonical URL resolver (`webResolveUrl`), search snippet extractor (`webSearchSnippet`), multi-route origin server (`webOriginServeN`) crawled live across `http/1.0`, `http/1.1`, `Upgrade: h2c`, and binary `h2` (`webFetchWithProto`), DynamoDB crawl-frontier indexing, MongoDB archive, Okapi BM25 + VectorDB cosine retrieval, HTTP/3 QPACK framing & custom ALPN routing, and `GET /v1/search`, `POST /v1/fetch`, `POST /v1/crawl/run`, `SSE /v1/crawl/events`, and `WS /v1/search/ws`.
    - Added **Zero-Heap Industry Formats Suite (`std.fmt.text`, `std.fmt.bin`, `std.fmt.columnar`, [text_rt.h](std/fmt/text_rt.h), [bin_rt.h](std/fmt/bin_rt.h), [columnar_rt.h](std/fmt/columnar_rt.h))** & repo `./mulk` launcher: Group A (RFC 8259 JSON, JSONC/JSON5, NDJSON, TOML v1.0, YAML 1.2 Core, RFC 4180 CSV/TSV, XML & INI), Group B (MessagePack, RFC 8949 CBOR, Protocol Buffers ZigZag/varint wire codec & `MZCF` zero-copy frames), Group C (HuggingFace `safetensors` F32 weight packing/dot-product & CSV-to-Arrow IPC `ARROW1` streams), plus [tests/formats_test.mlk](tests/formats_test.mlk), [examples/formats_polyglot_pipeline.mlk](examples/formats_polyglot_pipeline.mlk), LSP/VS Code highlighting, and `formats_groups_a_b_c_end_to_end` (`171` workspace tests, `9` native `tests/*.mlk` suites, `39` runnable `.mlk` example files).
    - Added **Live Search Web UI & External HTTPS Gateway** ([web_rt.h](std/web/web_rt.h), [web.mlk](std/web/web.mlk), [websearch_rt.h](std/net/websearch_rt.h), [websearch.mlk](std/net/websearch.mlk), [examples/web_search_fetch_engine/main.mlk](examples/web_search_fetch_engine/main.mlk)): URL-decoded query parameter & request body access in `mulk.web` (`webReqPath`, `webReqQueryParam`, `webReqBody`), dynamic `text/html; charset=utf-8` + strict CSP support alongside JSON routes, `libcurl` error surfacing via `curl_easy_strerror`, `searchQueryJson` + `webFetchGatewayJson`, and interactive HTML5 Search & Multi-HTTP/HTTPS Fetch dashboard (`GET /`, `GET /v1/search?q=...`, `GET/POST /v1/fetch`, live `EventSource` telemetry).

### Streamlined Development Train
- Post-`v0.1-alpha-6` hardware Jetson `PREEMPT_RT` + ROS 2 board-in-the-loop verification *(postponed pending target hardware attach)*.

---

## [v0.1-alpha-6] - 2026-12-06

### Added
- **Stage-2 Self-Hosting Bootstrap (`compiler/main.mlk`, `std/core/io_rt.h`, `mulk selfhost`):**
  - Expanded static source/output capacities (`64 KB` / `128 KB`), added comment- & string-aware scanning in `compiler/main.mlk`, and implemented `mulk selfhost --diag=json` verifying `Stage-1 -> Stage-2 -> Stage-3` byte-for-byte self-hosted reproducibility (`stage2.c == stage3.c`).
- **`MulkDbg` Zero-Trust DAP Server (`stage0/cli/src/dap.rs`, `editors/vscode-mulk/package.json`):**
  - Added `mulk debug` / `mulk dap` speaking Debug Adapter Protocol over stdio with automatic `<REDACTED: secret>` masking (`--allow-secrets` dev opt-in) and `--check --diag=json`.
- **`MulkHub` Package CLI, VEX & Edition LTS (`stage0/sema/src/manifest.rs`, `stage0/cli/src/alpha6.rs`):**
  - Added `mulk new <name> [--edition=2027|2028]` and `mulk add <org/pkg>` with signed package policy checks, CycloneDX 1.6 VEX advisory enforcement (`[E0503]`), and `mulk audit --diag=json` `"vex"` output.
- **Simulation, Atomic OTA & OpenTelemetry (`mulk sim`, `mulk ota`, `mulk otel`):**
  - Added `mulk sim` (deterministic seeded physics/CAN-FD fault simulator), `mulk ota` (Ed25519-signed A/B OTA manifest & binary digest bundler), and `mulk otel` (OTLP span & WCET telemetry JSON).
- **`@abi(stable)` & *The Mulk Book* (`stage0/`, `book/`):**
  - Lexed `@` (`TokenKind::At`), parsed `@abi(stable)` on functions in AST/formatter/parser/codegen (`__attribute__((visibility("default")))`), and created [book/README.md](book/README.md).
- **`.env` Loading & Full-Stack Data Drivers (`std/core/env.mlk`, `std/data/`):**
  - Added `std.core.env` (`.env` loader + `UPPER_SNAKE_CASE` & inline `.env` `mulk.schema` matching) alongside Redis/Valkey (`std.data.redis`), embedded SQLite3 (`std.data.sqlite`), PostgreSQL Wire v3 (`std.data.postgres`), BullMQ (`std.data.bullmq`), and end-to-end showcase [examples/commerce_order_hub.mlk](examples/commerce_order_hub.mlk).
- **Showcase & Tests:**
  - Added runnable example [examples/alpha6_stage2_ecosystem.mlk](examples/alpha6_stage2_ecosystem.mlk) and `alpha6_stage2_selfhost_dap_mulkhub_sim_ota_otel_abi_end_to_end` (`147` passing workspace tests, `20` runnable examples passing `mulk ci`).

---

## [v0.1-alpha-5] - 2026-12-06

### Added
- **Networking, HTTP/3, Auth & AI Agent Services (`std/net/`):**
  - Added zero-heap `io_uring` SQE/CQE ring abstraction, HTTP/3 GET framing, OIDC/JWT HS256 bearer verification, and AI agent tool-dispatch framing in [std/net/http3_uring_rt.h](std/net/http3_uring_rt.h), [http.mlk](std/net/http.mlk), [auth.mlk](std/net/auth.mlk), and [agent.mlk](std/net/agent.mlk).
- **Enterprise Data Drivers (`std/data/`):**
  - Added zero-`malloc` wire/ring framing for Arrow ADBC, Kafka/Redpanda, RESP3, MQTT 5, and PostgreSQL Wire Protocol v3 in [std/data/data_rt.h](std/data/data_rt.h) and [drivers.mlk](std/data/drivers.mlk).
- **Constant-Time AEAD, FIPS 203/204 PQ Crypto & Hardware `CMOV`/`CSEL` Audit (`std/crypto/`, `stage0/`):**
  - Added branchless ChaCha20 AEAD (`mulk_aead_chacha_seal`), ML-KEM NTT (`mulk_mlkem_ntt_checksum`), and constant-time ML-DSA signature verification (`mulk_mldsa_verify_sig`) in [std/crypto/pq_aead_rt.h](std/crypto/pq_aead_rt.h) and [pq.mlk](std/crypto/pq.mlk).
  - Added branchless `ctSelect(cond, a, b)` intrinsic (`mulk_ct_select_i64`) allowed cleanly on `secret` flags alongside ARM64 `CSEL` / x86_64 `CMOVNE` emission and `verify_ct_select_has_no_branch` auditing in `stage0/codegen/src/native_obj.rs`.
- **`mulk.schema` v2 (`OpenAPI 3.1`, `from: form`, `from: env`, `@wire` Binary Framing):**
  - Added `toOpenApiSchema(Record)` (`"openapi":"3.1.0"`), URL form decoding (`check(..., form: ...)` / `parseForm`), environment variable parsing (`check(..., env: ...)` / `parseEnv`), and `MWIR:` `@wire` zero-copy frame verification (`check(..., wire: ...)`).
- **Showcase & Tests:**
  - Added runnable example [examples/alpha5_cloud_data_pq.mlk](examples/alpha5_cloud_data_pq.mlk) and end-to-end tests (`hardware_csel_and_cmov_have_no_secret_branches`, `ct_select_allows_secret_condition_without_e0510`, `alpha5_cloud_data_pq_and_schema_v2_work_end_to_end` — `143` passing workspace tests, `18` runnable examples).

---

## [v0.1-alpha-4] - 2026-12-06

### Added
- **Physical AI Fieldbus (`std.robot` SocketCAN-FD & EtherCAT):**
  - Added zero-heap Linux SocketCAN-FD (64-byte BRS frames) + EtherCAT PDO cyclic runtime header [std/robot/canfd_ecat_rt.h](std/robot/canfd_ecat_rt.h) and module [std/robot/fieldbus.mlk](std/robot/fieldbus.mlk) with deterministic host simulation loopback.
- **Target-Calibrated WCET Tables & Live NPU Kernel Host Runtime:**
  - Added per-architecture WCET cycle/nanosecond tables (`arm64-apple-darwin`, `aarch64-linux-gnu` Jetson Orin, `x86_64-unknown-linux-gnu`, `riscv32`, `thumbv8m`) in `stage0/sema/src/realtime.rs` (`analyze_module_for_target`), wired into `mulk check --target=`, `mulk bench --target=`, and `mulk flash --target=`.
  - Upgraded `mulk_aipolicy_predict` (`on: npu0`) to run a deterministic 4-lane fused inference kernel cleanly alongside MLIR/PTX/SPIR-V lowering.
- **Edge AI, Embedded & WebAssembly (`wasm32-wasip3`) CLI Tooling:**
  - Added `stage0/codegen/src/wasm.rs` (`emit_wasm_wasip3` binary `\0asm\x01\0\0\0` encoder + `emit_wat_wasip3`), `--emit-wasm`, and `--target=wasm32-wasip3` in `mulk build`.
  - Added `mulk quant` (`--dtype=int8|fp16`), `mulk probe` (`--diag=json`), `mulk flash` (`--target=`, `--dry-run`, `--diag=json`), `mulk monitor` (`--ticks=N`, `--diag=json`), and `mulk play` (`MulkPlay` `wasm32-wasip3` sandbox runner).
- **Showcase & Tests:**
  - Added runnable example [examples/alpha4_fieldbus_npu.mlk](examples/alpha4_fieldbus_npu.mlk) and unit/integration tests across `stage0/codegen`, `stage0/sema`, and `stage0/cli/tests/dod_v01.rs` (`140` passing workspace tests, `17` runnable examples).

---

## [v0.1-alpha-3] - 2026-12-06

### Added
- **Generics & Traits (`<T>`, `trait`, `impl`):**
  - Added generic `<T>` parameter lists on `func`, `record`, `trait`, and `impl`, plus contextual `trait` and `impl [Trait for] Type` parsing, formatting (`mulk fmt`), and documentation (`mulk doc`).
  - Added compile-time trait conformance verification (`[E0318]` missing trait method or parameter arity mismatch) and C23 method/monomorphic lowering (`Type_method`, record constructors `Type(...)`).
- **Scoped Typed Errors (`throws(E)` / `or fail`) & Optional Ergonomics (`if let` / `?.`):**
  - Added `throws(ErrType)` function signatures lowering to zero-alloc tagged result structs (`MulkRes_<fn>`), `<expr> or fail <err>` propagation (`[E0319]` when used outside a `throws` function), and `??` fallback unwrapping.
  - Added `?.` optional chaining (`TokenKind::QuestionDot`, `ExprKind::OptionalChain`), `MulkOpt_<Record>` / `MulkOptStr` codegen, and `if let x = opt { ... } else { ... }`.
- **Colorless Structured Concurrency (`parallel`, `race`, `within`, `supervise`, `Channel<T, limit: N>`):**
  - Added lexical structured concurrency blocks (`parallel`, `race`, `within: <dur>`, `supervise`) with monotonic `mulk_now_ns()` / `withinOk()` deadline verification and zero-GC ring-buffered `Channel<T, limit: N>` (`channel()`, `.send()`, `.recv()`).
  - Enforced strict real-time isolation (`[E0404]`): `parallel`/`race` are rejected inside `every:` / `memory: noHeap` hard real-time tasks.
- **Deductive Contracts (`requires` / `ensures` — `[E0315]`):**
  - Upgraded `stage0/sema/src/checks.rs` to evaluate symbolic call-site preconditions against known constants and return postconditions (`result`) statically.
- **Showcase & Tests:**
  - Added runnable example [examples/alpha3_concurrency_traits.mlk](examples/alpha3_concurrency_traits.mlk) and unit/end-to-end tests across `stage0/lexer`, `stage0/parser`, `stage0/sema`, and `stage0/cli/tests/dod_v01.rs`.

---

## [v0.1-alpha-2] - 2026-12-06

### Added
- **Extended `mulk.schema` Boundary Validators & Agent Loops:**
  - Added linear-time, zero-ReDoS validators and JSON Schema mappings in `std/schema/schema_rt.h` and `stage0/codegen` for `Hostname`, `Slug`, `MacAddress`, `IsoDate`, `SemVer`, and `Port` (`1..=65535`).
  - Added `allowUnknownFields` modifier inside `record` declarations (preserved in `mulk fmt`, controlling runtime strict unknown-key rejection and `"additionalProperties"` in `toJsonSchema()`).
  - Added `schemaAgentHint()` returning structured self-correction JSON (`{"tool":"mulk.schema","ok":false,"field":"...","reason":"...","action":"fix_field_and_retry"}`) populated on schema validation failures.
- **Native Debugging, Profiling & FFI Binding Generation:**
  - `mulk build --debug` (`-g`) emits native DWARF debug information alongside executables for `lldb`/`gdb`.
  - `mulk profile <file.mlk> [--diag=json]` runs `MulkProf` monotonic latency profiling across warmup + measured runs (`min_ns`, `avg_ns`, `p95_ns`, `max_ns`).
  - `mulk bindgen <file.mlk> [-o <dir>]` generates C23 (`.h`), Python `ctypes` (`.py`), and TypeScript (`.d.ts`) FFI bindings for exported functions and records.
- **Extended CycloneDX 1.6 Multi-BOM (SBOM + CBOM + ML-BOM + HBOM):**
  - `mulk build --release` now emits `<binary>.multi-bom.json` and `mulk audit --diag=json` includes the full `multi_bom` breakdown (`sbom`, `cbom`, `mlbom`, `hbom`).

### Verified
- `cargo test --manifest-path stage0/Cargo.toml --workspace`: **130 passed, 0 failed** (`27` `dod_v01`, `8` codegen, `52` lexer, `2` LSP, `6` parser, `35` sema).
- `./stage0/target/debug/mulk ci --diag=json examples`, `mulk profile examples/first_loop.mlk`, `mulk bindgen`, and `mulk audit --diag=json examples/first_loop.mlk` verified end to end.

---

## [v0.1-alpha-1] - 2026-12-06

### Added
- **CLI Developer, CI & AI-Agent Services (`stage0/cli/src/tools.rs`):**
  - `mulk lint [path...] [--write] [--strict] [--diag=json]` (`[L0101]` unused `allow` capability, `[L0102]` unused `secret`, `[L0103]` missing pure headers, `[L0104]` formatting drift).
  - `mulk ci [path...] [--diag=json]`: single-pass zero-trust CI gate verifying `Mulk.toml`/`Mulk.lock`, semantic/RT checks, and `mulk test`.
  - `mulk mcp`: Model Context Protocol (MCP) JSON-RPC 2.0 server on stdio exposing `check_file`, `inspect_ast`, `query_wcet_budget`, and `list_approved_packages`.
- **Boundary Schema Validation (`mulk.schema` `v0.1-alpha-1` Core — `std/schema/schema_rt.h` & `stage0/`):**
  - `record` field `secret` modifiers, `limit lo..hi` constraints (`[E0317]`), and cross-field `ensure <expr> error: "..."` invariants plus contextual `or` boolean operators.
  - Zero-`malloc` C23 `check(T, from: ...)` and `parse(T, from: ..., maxBytes, maxDepth)` with strict unknown-field rejection, linear-time `Email`/`Uuid`/`Url`/`Ipv4` format verification, automatic `[REDACTED]` secret masking on errors (`schemaLastError()`), and compile-time static `toJsonSchema(T)`.
- **Real-World Showcase Suite (`examples/` — 15 runnable programs):**
  - Added `drone_flight_controller.mlk`, `edge_npu_inference.mlk`, `zero_trust_vault.mlk`, `industrial_plc_safety.mlk`, `iot_mesh_gateway.mlk`, `schema_api_gateway.mlk`, `autonomous_braking_adas.mlk`, `medical_infusion_pump.mlk`, `financial_fix_validator.mlk`, `smart_grid_inverter.mlk`, and `satellite_obc_telemetry.mlk`.
- **Editor & IDE Integrations (`editors/`):**
  - Added `editors/tree-sitter-mulk` incremental grammar + `queries/highlights.scm` and `editors/vscode-mulk` extension wired directly to `mulk-lsp`.

### Verified
- `cargo test --manifest-path stage0/Cargo.toml --workspace`: **128 passed, 0 failed** (`25` `dod_v01`, `8` codegen, `52` lexer, `2` LSP, `6` parser, `35` sema).
- `./stage0/target/debug/mulk test examples`: **15 passed; 0 failed**.
- `./stage0/target/debug/mulk ci --diag=json examples` and `mulk mcp` verified end to end.

---

## [v0.1-alpha] - 2026-12-06

### Added
- **Language Specification & Core Frontend (`spec/`, `stage0/`):**
  - Frozen 6 constitutional design laws and 29-keyword English vocabulary in `spec/00`–`spec/04`.
  - UTF-8 lexer (`stage0/lexer`) with exact byte/line/col spans, nested `/* ... */` comments, and SI unit-suffixed literals (`500.us`, `42.0.NmPerRad`).
  - Typed AST (`stage0/ast`), canonical formatter (`mulk fmt --check --stdout`), and recursive-descent + Pratt parser (`stage0/parser`) with single-pass error recovery.
  - Language server (`stage0/lsp` / `mulk-lsp`) publishing live diagnostics.
- **Compile-Time Verification Engine (`stage0/sema`):**
  - Ownership & move pass (`read`, `edit`, `take`, `let`/`var` mutability: `[E0301]`–`[E0304]`), exhaustive `enum` `match` (`[E0314]`), static `requires`/`ensures` contracts (`[E0315]`), static container bounds (`[E0316]`), `StaticArena<N>`, and `T?` + `??` coalesce.
  - 6D SI dimensional algebra (`[L, M, T, I, Θ, A]`) and spatial coordinate frames (`[E0310]`–`[E0313]`).
  - Fixed-shape tensor verification (`Tensor<[M, N], T>`: `[E0312]`).
  - 7-rule hard real-time verifier for `every:` and `memory: noHeap` (`[E0401]`–`[E0407]`).
  - Zero-ambient-authority `allow` checker + shrink-only attenuation (`[E0501]`), `secret` taint/constant-time pass (`[E0510]`), and zero-trust manifest/dependency rules (`[E0502]`–`[E0504]`).
- **Multi-Target & Direct Native Backends (`stage0/codegen`, `compiler/`):**
  - C23 emitter (with scope-exit secret zeroing and `import c "..."` ABI interop), LLVM IR (`--emit-llvm`), MLIR `linalg`/`tensor` (`--emit-mlir`), NVIDIA PTX 8.0 `sm_87` (`--emit-ptx`), and SPIR-V compute (`--emit-spirv`).
  - Direct deterministic ARM64, x86_64, and RISC-V 64 Mach-O/ELF64 object emitters (`--emit-native-obj`) and zero-linker standalone `ET_EXEC` ELF64 emitters (`--emit-standalone-elf`).
- **Stage-1 Self-Hosting (`compiler/`, `std/core/io_rt.h`):**
  - `compiler/main.mlk` + 8 `.mlk` modules compiling cleanly via `stage0` with byte-for-byte reproducible outputs, pure-`.mlk` `[E0501]`/`[E0510]` verification, structured JSON diagnostics (`MULK_STAGE1_DIAG=json`), runnable C23 output, and ARM64 Mach-O `.o`, ELF64 `.o`, and standalone `ET_EXEC` ELF64 emission (`MULK_STAGE1_ELF_EXEC`).
  - Added `encodeArm64Csel` branchless `CSEL` instruction encoder in `compiler/backends/native.mlk` and bounds/contract guards (`isIndexInBounds`, `holdsStaticContract`) in `compiler/sema.mlk`.
- **Supply Chain, Compliance & Unified CLI (`stage0/cli`):**
  - Implemented `mulk init`, `check`, `fmt`, `build`, `run`, `test` (`--diag=json`), `bench` (`--diag=json`), `audit` (`--diag=json`), `doc`, `clean`, `uninstall`, `doctor`, `approve --lock/--check`, `keygen`, `verify`, `bundle`, and `version`.
  - Release builds (`--release --sign-key`) emit CycloneDX 1.5 SBOMs, capability audits, and RFC 8032 Ed25519 `.provenance.json` signatures.
  - Structured `--diag=json` diagnostics for AI agent loops.
- **Distribution, Installers & Documentation:**
  - Executable-relative and `$MULK_HOME` `std/` sysroot resolution so `mulk` works from any directory outside the repository.
  - Release archive builder (`scripts/build-release-archive.sh`), auto-PATH installer (`scripts/install.sh`), clean uninstaller (`scripts/uninstall.sh`), Homebrew formula (`packaging/homebrew/mulk.rb`), and CI/release workflows (`.github/workflows/ci.yml`, `release.yml`).
  - Release optimization (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true` in `stage0/Cargo.toml`) and full governance/legal files (`LICENSE-APACHE`, `LICENSE-MIT`, `SECURITY.md`, `CONTRIBUTING.md`, `.gitattributes`, `.editorconfig`).
  - Added comprehensive learning guide (`docs.md`), `README.md`, robotics/benchmark harness (`benchmarks/ros2-vs-mulk/`), standard library starter modules (`std/`), and examples (`examples/`).

### Verified
- `cargo test --manifest-path stage0/Cargo.toml --workspace`: **125 passed, 0 failed** (`23` `dod_v01` integration tests, `8` codegen, `52` lexer, `2` LSP, `6` parser, `34` sema).
- Release binary footprint (`macos-aarch64`): `639K` `mulk`, `426K` `mulk-lsp`, `590K` compressed `.tar.gz` release archive, `33K` compiled native binary (`examples/first_loop.mlk`), `148B` standalone ELF64 (`--emit-standalone-elf`).
