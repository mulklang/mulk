# Mulk Development Roadmap

**Mulk** (`.mlk`) is a compiled, zero-GC, capability-safe systems programming language designed for Robotics, Physical AI, Edge Accelerators, Cryptography, and Zero-Trust Cloud Services (`mulklang.org` · `github.com/mulklang/mulk`).

> **Current public release:** **`v0.1.0-alpha-4`** (Edition `2027` preview · released 2026-12-10). Mulk is alpha software: syntax and APIs may change before `1.0.0`.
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

| Platform | Distribution | CI Tier | Status in `v0.1.0-alpha-4` |
| :--- | :--- | :--- | :--- |
| **macOS Apple Silicon (`aarch64-apple-darwin`)** | `.tar.gz` + SHA-256 + `scripts/install.sh` | Tier 1 (`macos-latest`) | Supported & verified |
| **Linux x86_64 (`x86_64-unknown-linux-gnu`)** | `.tar.gz` + `.deb` + SHA-256 + Docker | Tier 1 (`ubuntu-latest`) | Supported & verified |
| **Linux ARM64 (`aarch64-unknown-linux-gnu`)** | `.tar.gz` + `.deb` + SHA-256 + Docker | Tier 1 (`ubuntu-24.04-arm`) | Supported & verified |
| **macOS Intel (`x86_64-apple-darwin`)** | Source build (`cargo build`) | Tier 2 | Supported from source |
| **Windows (`x86_64-pc-windows-gnu` MSYS2)** | Source build | Preview (CI paused) | Stabilizing SQLite AV (`pr12`/`pr46`) |
| **Edge / Cross Targets** | `--target=aarch64-linux` / `riscv64` / `thumbv8m` / `wasm32-wasip3` | Cross object / ELF / Wasm | Supported (`--linker`/`--sysroot` or built-in ELF) |

- **Versioning:** [Semantic Versioning](https://semver.org); releases after `v0.1.0-alpha-4` use dotted pre-release names (`v0.1.0-alpha.5`, `v0.1.0-beta.1`). See [RELEASING.md](RELEASING.md).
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
| **`v0.1.0-alpha-4`** *(Current, 2026-12-10)* | **First Public Release:** Phase F1–F3 (`Own<T>`, `always`/`onFail`, capturing closures, `List`/`Map`/`Set`/`Text`/`Bytes`, `Atomic`/`Lock`/`ReadWrite`, `where`, `#line` DWARF, object cache, LLVM IR parity), [RFC 0004](spec/rfcs/0004-heap-memory-and-own.md)–[0006](spec/rfcs/0006-containers-and-sync.md), Round 5–6 soundness closures, 9-phase `scripts/ci-deep.sh`, prebuilt `.tar.gz`/`.deb` archives + SHA-256 installers, cross-language benchmarks, and `llms.txt`. | [CHANGELOG](CHANGELOG.md#v010-alpha-4---2026-12-10) |

### Upcoming Roadmap

#### Milestone 1 — `v0.1.0-alpha.5` → `v0.1.0-beta.1` (Portability, Developer Experience & Project Standards)
- [ ] **Windows Tier-1 CI Restoration:** Isolate `pr12`/`pr46` Windows Defender / MSYS2 SQLite DLL loading issues and re-enable `windows-latest` in [`.github/workflows/ci.yml`](.github/workflows/ci.yml).
- [ ] **Transitive C Header Cache (`P1-29`):** Track full compiler `-MD`/`-MF` transitive `#include` content hashes inside `.mulk-cache/objects/` so std runtime header edits always invalidate cached objects cleanly.
- [x] **Doc comments (`//!` / `///`):** AST doc comments, `mulk doc` Markdown/JSON/`--check` output, `mulk-lsp` hover and completion, and full stdlib coverage.
- [ ] **Structured doc comments & doc tests:** `# Parameters` / `# Returns` / `# Errors` / `# Traps` / `# Security` / `# Example` sections and `mulk doc --test` compiling every example.
- [x] **Project standards:** [GOVERNANCE.md](GOVERNANCE.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), [SUPPORT.md](SUPPORT.md), [RELEASING.md](RELEASING.md), pull-request-only workflow and SemVer release names.
- [ ] **Distribution & Editor Publishing:** Publish `mulk-lang` extension (`v0.4.0`) to Open VSX / VS Code Marketplace and automate [packaging/homebrew/mulk.rb](packaging/homebrew/mulk.rb) formula bumps on release tags.

#### Milestone 2 — `v0.1.0` (Hardware Verification, Cryptography Hardening & Production Core)
- [ ] **Hardware-in-the-Loop Robotics Benchmark:** Execute live `PREEMPT_RT` + CAN-FD / EtherCAT latency benchmarks on Jetson Orin alongside the ROS 2 baseline in [`benchmarks/ros2-vs-mulk/`](benchmarks/ros2-vs-mulk/).
- [ ] **Full Post-Quantum Cryptography Backends:** Replace prototype ML-KEM / ML-DSA helpers (`std/crypto/pq.mlk`) with verified constant-time FIPS 203 / FIPS 204 implementations audited under constant-time assembly checks.
- [ ] **Live GPU / NPU Kernel Execution:** Promote `--emit-ptx` / `--emit-spirv` / `on: npu0` from host CPU simulation fallback to hardware-verified device dispatch tests in CI runners where accelerators are present.
- [ ] **Promotion of `[preview]` Subcommands:** Graduate `mulk debug`, `mulk sim`, `mulk flash`, and `mulk play` from `[preview]` after cross-platform integration suites pass.

#### Milestone 3 — `v0.2.0` → `v1.0.0` (Ecosystem Scale, Stability Guarantees & Self-Hosting Independence)
- [ ] **Full `MulkIR` Backend Convergence:** Route every C23, LLVM IR, and native machine-code lowering pass through verified `MulkIR` with zero backend feature skew.
- [ ] **Stage-2 Compiler Independence:** Migrate semantic analysis, `MulkIR`, and native lowering from `stage0/` into `compiler/` (`mulkc`) for reproducible bootstrap without Rust in the target toolchain.
- [ ] **Hosted `MulkHub` Package Registry & Edition `2027` Freeze:** Launch cryptographically signed `org.mulk/*` registry mirrors (`mulk approve` / `mulk audit`), freeze Edition `2027` semantics as the first long-term-supported edition at `1.0.0`, and prepare independent third-party safety/security audit artifacts.

---

## 5. How Work Is Tracked

- **Releases & Verified Changes:** [CHANGELOG.md](CHANGELOG.md) and [RELEASING.md](RELEASING.md)
- **Decisions & Roles:** [GOVERNANCE.md](GOVERNANCE.md) and [MAINTAINERS.md](MAINTAINERS.md)
- **Architectural Decisions & Known Gaps:** [feedback.md](feedback.md)
- **Language Specification & RFCs:** [spec/00-constitutional-laws.md](spec/00-constitutional-laws.md) and [spec/rfcs/](spec/rfcs/)
- **Contributor Rules & Zero-Drift Checklist:** [CONTRIBUTING.md](CONTRIBUTING.md)
