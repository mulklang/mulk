# Mulk for Physical AI and Intelligence Systems — Research Brief

> **Status:** Research proposal, not a commitment · **Updated:** 2026-12-10 (four research rounds) · **Baseline:** `0.1.0-alpha-4`
> **Subsequent fixes landed (`2026-12-11`–`2026-12-15`):** Since this snapshot was written, `P0-28` (fail-closed LLVM/Wasm/standalone-ELF `E0801`), `P1-30` (fair benchmarks & `rtP99JitterNs`), `P1-31` (macOS `THREAD_TIME_CONSTRAINT_POLICY` `0.0 µs` p99), `P1-32` (`wasm32-wasip3` task entry, validator gate & overflow traps), `P1-33` (`-lgcc`/hard-float, Cortex-M33 FPU unlock, weak 64-bit atomics, RV32 `_start`, `--board=`/`--memory-map=`), `P1-34` (Linux `SCHED_FIFO`/`SCHED_DEADLINE` sleep-then-spin), `P1-35` (shared-memory tiled GPU MLIR/PTX/SPIR-V), `P1-36` (`--profile=freestanding` & `ELFCLASS32`), `P1-37` (typed `import c`), `P1-38` (`std.robot.realtime` `-ENOTSUP` / Windows `VirtualLock`), `P1-39` (uniform TLS 1.3 + SecureTransport CA pinning), `P1-44`/`P1-45` (FIPS 202/203/204 `throws(str)` + `Bytes` AEAD), and `P1-46` (`u64` `ULL` literals) have shipped in [feedback.md](../../feedback.md). Only bundled offline cross-linkers inside release archives remain open.
> **Hosts measured:** Apple M2 Pro (arm64, macOS), and Linux arm64 in a container limited to **1 CPU and 64 MB RAM** as a low-end-board stand-in.
> Every Mulk number here was measured for this brief. Market figures are as reported by the cited sources; several conflict, and the ranges are given. Open defects are tracked in [feedback.md](../../feedback.md).

## 1. Summary

**The world Mulk is entering:**
- **Memory is now the scarce resource.** AI demand has pulled DRAM capacity into HBM. TrendForce reported PC DRAM contract prices up 105–110% in one quarter of 2026, and Gartner expects average PC prices about 17% higher than 2025 ([qz.com](https://qz.com/how-the-ai-memory-crunch-went-from-sold-out-chips-to-pricier-cars), [tech-insider](https://tech-insider.org/ddr5-ram-prices-2026/), [shattered.io](https://shattered.io/memory-chip-shortage-pc-prices-up-17-percent-2026/)).
- **Data centres are limited by power, not chips.** Gartner predicted power shortages would delay more than 30% of data-centre expansions by 2026, and inference is now over half of AI compute ([Computer Weekly](https://www.computerweekly.com/opinion/The-power-crunch-How-energy-constraints-reshape-datacentre-strategy), [S&P Global](https://www.spglobal.com/en/research-insights/special-reports/ai-energy-problem-why-it-might-be-fine)).
- **AI is moving onto microcontrollers.** 2026 MCUs ship with NPUs; for example, TI's MSPM0G5187 pairs a Cortex-M0+ with a 2.56 GOPS NPU at 80 MHz ([All About Circuits](https://www.allaboutcircuits.com/news/4-standout-microcontrollers-from-embedded-world-2026/)). RISC-V ships about 2.5 billion cores a year ([Octopart](https://octopart.com/pulse/p/your-mcu-got-smarter)).
- **Regulators require secure software.** The EU Cyber Resilience Act's 24-hour vulnerability reporting applies from 11 September 2026, with SBOMs and the rest of its duties from 11 December 2027 and fines up to €15 M or 2.5% of turnover ([TechTarget](https://www.techtarget.com/cybersecurity/feature/EU-Cyber-Resilience-Act-reporting-What-CISOs-need-to-know), [Sonatype](https://www.sonatype.com/blog/the-cra-reporting-deadline-is-almost-here)). US agencies asked critical-software makers for memory-safety roadmaps by 1 January 2026 ([CISA](https://www.cisa.gov/case-memory-safe-roadmaps)).
- **AI agents are being attacked in production.** Indirect prompt injection, poisoned MCP tools and prompt-to-code-execution bugs were all reported in 2026 ([Kaspersky](https://www.kaspersky.com/blog/ai-agents-under-attack-2026-incidents/56169/), [OWASP GenAI](https://genai.owasp.org/2026/10/08/genai-and-agentic-ai-exploit-roundup-q3-2026/)).
- **Robots still split a Python "brain" from a C++ "spine",** because ROS 2's middleware and containers add jitter that is hard to bound ([arXiv 2603.07442](https://arxiv.org/pdf/2603.07442), [MDPI Processes](https://mdpi-res.com/d_attachment/processes/processes-14-00804/article_deploy/processes-14-00804.pdf), [techUK](https://www.techuk.org/insights/guest-insights/rethinking-robotics-infrastructure-for-physical-ai)).

**What this means for Mulk:**
1. **Win by doing less work, not by out-running C.** Mulk already matches C on CPU work. When hardware is expensive and power-limited, the winner is the language that needs the least memory, the fewest cores and the least energy for a guaranteed result. Mulk can be the language where a **memory budget, time budget and energy budget are part of the type check**.
2. **Own the boundary where AI touches the world.** Capabilities, secret data flow, timing budgets, units and contracts let Mulk be the layer that an AI model must act through: on a microcontroller, in a robot, and in the cloud.
3. **Make compliance a compiler output.** Mulk already emits SBOMs, VEX checks, signed OTA bundles and audit reports. With a little more, a Mulk build can produce most of the CRA evidence a device maker needs.

No language can be "unbeatable" on raw speed: at C speed, the remaining gains come from removing work, memory and uncertainty. That is the race Mulk can win, and the rest of this brief is how.

## 2. Research method (four rounds)

| Round | Question | How |
| :--- | :--- | :--- |
| 1 | What problems will dominate robotics, AI, IoT, infrastructure and cloud over the next decade? | Web research across market, regulatory, security and robotics sources (references in §11) |
| 2 | What can Mulk actually target and do today, beyond what the docs say? | Built the same control program for every advertised target; inspected generated C, WebAssembly and PTX |
| 3 | How does Mulk behave on constrained hardware? | Real-time jitter on a 1-CPU / 64 MB Linux container, idle and with a CPU hog; macOS scheduler experiments |
| 4 | What blocks Mulk, and what should it build first? | Combined rounds 1–3 into the candidate list (§6), blockers (§7) and roadmap (§9) |

## 3. Round 1 — the forces shaping the next decade

| Force | Evidence | What it demands from a systems language |
| :--- | :--- | :--- |
| **Expensive memory** | DRAM contract prices up 45–50% in Q4 2025 and 105–110% (PC DRAM) in Q1 2026 per TrendForce, as reported; some analysts expect tightness past 2026 | Small binaries, no garbage-collector headroom, compile-time knowledge of RAM use |
| **Power-limited compute** | Interconnection queues of 6+ years in key US markets; inference is the growth driver and cannot be time-shifted like training | More inference per watt on CPUs and small accelerators; low-bit kernels; predictable energy use |
| **AI on MCUs and NPUs** | NPU-equipped MCUs from TI, NXP and Infineon in 2026; RISC-V in mass production (for example the ESP32-S31) | One language from the MCU to the server; first-class NPU offload; RISC-V and Cortex-M targets that actually build |
| **Low-bit inference on CPUs** | bitnet.cpp reported 1.37–6.46× speedups over llama.cpp for ternary models on CPU ([arXiv 2410.16144](https://arxiv.org/html/2410.16144v2)); an Intel study found 2-bit runtimes faster still ([arXiv 2508.06753](https://arxiv.org/pdf/2508.06753v1)) | INT8/INT4/ternary kernels with SIMD that a normal developer can write safely |
| **Regulation** | CRA reporting from Sep 2026, SBOMs from Dec 2027; CISA memory-safety roadmaps | Memory safety, SBOMs, vulnerability disclosure and signed updates by default |
| **Agent attacks** | Rising indirect prompt injection; MCP tool poisoning measured across clients ([arXiv 2603.21642](https://arxiv.org/html/2603.21642)); prompt-to-RCE in agent frameworks | Code that is confined by construction; untrusted data that cannot drive privileged actions |
| **Robot determinism** | Sub-millisecond determinism with ROS 2 "remains active research"; containers add measurable jitter; DDS adds serialization overhead | Deterministic scheduling, zero-copy local messaging, mixed-criticality partitioning |
| **Safety certification** | Rust's Ferrocene is qualified for ISO 26262 ASIL D, with core-library certification at IEC 61508 SIL 2 ([The Register](https://www.theregister.com/2025/12/04/rust_core_library_partly_polished/)) | A credible path to a qualified Mulk toolchain, or Mulk is locked out of cars, medical and industrial |
| **Competition** | Mojo 1.0 shipped and went open source in August 2026 after Qualcomm acquired Modular ([Simon Willison](https://simonwillison.net/2026/Aug/18/mojo-is-now-open-source/)); WebAssembly components gained async in WASI 0.3 | Do not fight Mojo on GPU kernels or Rust on general systems code; win on guarantees they do not check |
| **Hardware memory safety** | CHERIoT microcontrollers enforce memory safety in hardware; the CHERI project lists a May 2026 Microsoft post on CHERIoT-Ibex, but volume-silicon status is unconfirmed ([CHERI project](https://cheri.cst.cam.ac.uk/)) | Map Mulk capabilities onto hardware capabilities as a future target |

## 4. Round 2 — what Mulk can really do today

I built one 20-line `memory: noHeap` control program (`every: 1.ms`, a PID step, one `send`) for every target that `mulk build --target` advertises.

| Target | Advertised | Result | Finding |
| :--- | :--- | :--- | :--- |
| macOS / Linux host | ✅ | ✅ Builds and runs | C-speed binaries of ~33 KB, ~1.7 MB RSS |
| `thumbv8m` (Cortex-M33), `riscv32` | ✅ | ❌ Needs an external cross toolchain | Generated C also fails freestanding compilation: it always includes `stdio.h`, `pthread.h`, `signal.h`, `execinfo.h` and more. **A 20-line program becomes 789 lines of C**, most of it hosted runtime (P1-33) |
| `riscv64`, `aarch64-linux`, `x86_64-linux` cross builds | ✅ | ❌ Needs `--linker`/`--sysroot` | No bundled cross toolchain (P1-33) |
| `wasm32-wasip3` | ✅ | ⚠️ "Builds", but the output is invalid | A 102-byte module: `send` is dropped and `_start` calls a three-argument function with no arguments, which a validator rejects (P1-32) |
| GPU (`mulk kernel` → PTX/SPIR-V/MLIR) | ✅ | ⚠️ Real but naive | One fixed matrix-multiply template, one thread per output, no tiling or shared memory — far from cuBLAS-class speed |
| Robotics I/O (`std.robot`: CAN-FD, EtherCAT, SocketCAN, shared-memory ring, supervisor) | ✅ | ✅ Present | Strong base for the robot "spine" |
| Supply chain (`--release` SBOM/CBOM/ML-BOM, `mulk add` VEX checks, `mulk ota` signed A/B bundles, `mulk verify`) | ✅ | ✅ Present | Most of the CRA evidence chain already exists |
| Agents (`mulk mcp`, `mulk web` → MCP schemas and A2A cards) | ✅ | ✅ Present | Good base for confined agent tools |

**Lesson:** Mulk's guarantees are real on hosted targets, and the robotics and supply-chain libraries are ahead of most languages. The "everywhere" claim is not yet true: microcontroller, cross-compiled and WebAssembly outputs are blocked or broken.

## 5. Round 3 — Mulk on constrained hardware

### 5.1 Real-time jitter, 2 kHz loop

| Setup | p50 | p99 | p99.9 | Max |
| :--- | ---: | ---: | ---: | ---: |
| **macOS, Mulk today** | 44 µs | 55–58 µs (one run 332 µs) | — | 75–380 µs |
| macOS, C `nanosleep` | — | 118–127 µs | — | — |
| **macOS, time-constraint thread policy** (proposed, P1-31) | **0.0 µs** | **0.2 µs** | — | **≤ 8 µs** (9 of 9 runs) |
| Linux 1 CPU / 64 MB, idle — Mulk today | 158 µs | 250 µs | 1.3 ms | 2.8 ms |
| Linux 1 CPU / 64 MB, idle — C `clock_nanosleep` | 164 µs | 265 µs | 0.7 ms | 1.1 ms |
| Linux 1 CPU / 64 MB **with a CPU hog** — Mulk today | 117 µs | 234 µs | 2.7 ms | 4.5 ms |
| Same, C | 160 µs | 1.2 ms | 8.1 ms | 10.1 ms |
| Same, Mulk + `SCHED_FIFO` (`std.robot.realtime`) | 106 µs | 198 µs | 5.4 ms | 7.4 ms |
| **Same, sleep-then-spin (300 µs) + `SCHED_FIFO`** (proposed, P1-34) | **0.0 µs** | **0.0 µs** | **16 µs** | **195 µs** |
| Same, sleep-then-spin **without** real-time priority | 0.0 µs | **31 ms** | 35 ms | 36 ms |

Linux runs were inside Docker Desktop's virtual machine on a non-real-time kernel, one run each, so treat them as indicative. A real board with `PREEMPT_RT` will do better.

**Findings:**
1. On a general-purpose kernel, Mulk and C are limited by the OS, not the language. Mulk is already as good as or better than C.
2. **The scheduler design is where Mulk can win.** Waking early and spinning to the deadline removes almost all jitter, **but only when the thread owns its CPU**. Spinning without real-time priority on a shared CPU is catastrophic (31 ms p99).
3. So the compiler should **choose the strategy**: spin only when the task runs with real-time priority on a reserved core, otherwise sleep. Because Mulk knows each task's period and WCET at compile time, it can pick this safely. C and Rust leave it to the developer.

### 5.2 Footprint

From `benchmarks/lang-suite` on macOS: a Mulk binary is ~33 KB with ~1.7 MB peak RSS, the same as C, against Rust ~450 KB and Go ~2.4 MB. Cold start is ~2.6 ms, the same as C. On hosted systems Mulk is already as frugal as C; the remaining gap is the microcontroller (§4).

## 6. The 30 strongest candidates

These are the native capabilities that, together, would make Mulk a "super system language" across the target fields. **Status:** ✅ exists · 🟡 partial · 🆕 new.

**Fields:** R = robotics and machines · A = AI and AI infrastructure · I = IoT and edge · C = cloud and infrastructure · G = general-purpose systems.

### Frugal by default (lowest hardware)

| # | Capability | Fields | Problem it solves | Status |
| ---: | :--- | :--- | :--- | :---: |
| 1 | **Freestanding profile:** a pay-for-what-you-import runtime, so a no-heap program emits only the code it uses | R I | Mulk cannot build for MCUs today; the hosted prelude is linked into every program | 🟡 |
| 2 | **Bundled cross toolchain** (clang + lld + a small C library, or `zig cc`) so every advertised target builds out of the box | All | Cross builds need a manual linker and sysroot | 🆕 |
| 3 | **Compile-time memory budgets:** `memory: budget(48.KB)` checked against static data, arenas and stack | R I A | RAM is the scarce, expensive resource; overruns are found in the field | 🆕 |
| 4 | **Stack-depth proof per task** alongside WCET | R I | Stack overflow is a classic silent MCU failure | 🟡 |
| 5 | **Energy budgets:** `power:` clauses and event-driven duty cycling (sleep until interrupt, wake the NPU only when needed) | I R | Battery devices and power-capped data centres both pay per joule | 🆕 |
| 6 | **Low-bit kernels:** INT8/INT4/ternary matrix-vector with guaranteed SIMD lowering (NEON, AVX2/512, RISC-V V) | A I | CPU inference on cheap hardware is now viable with 1–2-bit models | 🟡 |
| 7 | **MCU NPU offload** through `on: npu0` to Arm Ethos-U, TI TinyEngine and similar | I A | NPUs arrive on $1–5 MCUs but need vendor tooling | 🟡 |
| 8 | **Static-size inference:** KV cache and activations in arenas sized at compile time, with a per-token time budget | A I R | Edge models need guaranteed memory and latency | 🆕 |

### Deterministic by default (control)

| # | Capability | Fields | Problem it solves | Status |
| ---: | :--- | :--- | :--- | :---: |
| 9 | **Ownership-aware scheduler:** sleep-then-spin only on reserved real-time cores; time-constraint policy on macOS; `SCHED_FIFO`/`SCHED_DEADLINE` on Linux | R I | Measured: jitter falls from hundreds of µs to ~0 (§5.1) | 🟡 |
| 10 | **Mixed-criticality partitioning:** the compiler places real-time tasks on reserved cores and best-effort work (AI, logging) elsewhere, and rejects shared locks between them | R A | Today teams hand-split a Python brain from a C++ spine | 🆕 |
| 11 | **Zero-copy typed local messaging** to replace DDS between processes on one robot | R | DDS serialization and discovery add latency and jitter | 🟡 |
| 12 | **Coordinate-frame types** (`Pose<world>` vs `Pose<base_link>`), extending units | R | Frame mix-ups are a common robotics bug; units already prove the approach | 🟡 |
| 13 | **`shield` runtime assurance:** a verified monitor that overrules a learned policy within one period (Simplex, control barrier functions) | R A | Learned controllers cannot be verified directly | 🆕 |
| 14 | **`deterministic` effect:** fixed-order reductions, no fast-math, seeded randomness only | A R | Run-to-run differences break evaluation, replay and audit | 🆕 |
| 15 | **Record and replay:** capture task inputs on a device, replay bit-exactly on a laptop | R A G | Field failures are hard to reproduce | 🟡 |
| 16 | **Error-bounded numeric types:** quantized values carry a proven error bound, like units | A R | Quantization is validated by testing, not reasoning | 🆕 |

### Trustworthy by default (security and compliance)

| # | Capability | Fields | Problem it solves | Status |
| ---: | :--- | :--- | :--- | :---: |
| 17 | **Parameterised capabilities and capability certificates** (`net("api.example.com")`; signed "this binary can only…") | A C G | AI-generated code is confined only by runtime sandboxes | 🆕 |
| 18 | **Integrity labels and `endorse`:** untrusted text (web, email, model output, MCP tool descriptions) cannot drive privileged capabilities | A C | Prompt injection and tool poisoning are now in production | 🆕 |
| 19 | **Label lattice for data:** `secret(tenant: acme)`, `pii`, `weights`, carried through storage and vector search | A C | Cross-tenant leaks in RAG and agent memory | 🟡 |
| 20 | **Capability-scoped MCP/A2A tools** generated from signatures, with the capability set in the schema | A C | Agents call tools with more power than needed | 🟡 |
| 21 | **CRA evidence by default:** SBOM, VEX, vulnerability-contact and support-period fields in `Mulk.toml`, signed updates and an evidence bundle per release | I C R | CRA obligations apply from 2026–2027 | 🟡 |
| 22 | **Signed A/B OTA with rollback and fleet canaries** | I R | Bricked or unpatched fleets | ✅ (`mulk ota`, preview) |
| 23 | **Post-quantum by default** for long-lived devices (ML-KEM / ML-DSA) | I R C | Devices shipped now must survive future quantum attacks | 🟡 (prototype only) |
| 24 | **Hardware capability targets** (CHERIoT, later CHERI on application cores) | I R | Memory safety enforced by silicon, matching Mulk's model | 🆕 |
| 25 | **Safety-certification path:** a qualified-toolchain programme, a coding profile, and traceability from `spec/` to tests | R I | Without it, cars, medical and industrial buyers cannot adopt Mulk | 🆕 |

### Everywhere (cloud and general purpose)

| # | Capability | Fields | Problem it solves | Status |
| ---: | :--- | :--- | :--- | :---: |
| 26 | **Correct WebAssembly components** (WASI 0.3) with capability imports mapped to `allow:` | C A I | Sandboxed plug-ins and edge functions; today's output is invalid | 🟡 (broken) |
| 27 | **Millisecond-start static services** (`mulk serve`, HTTP/1.1–3, WebSocket) with capability-scoped deployment manifests | C | Serverless cold starts and container sprawl | ✅ |
| 28 | **Production GPU backend** through MLIR (tiling, shared memory, tensor cores) instead of fixed PTX templates | A | Current PTX is a naive template | 🟡 |
| 29 | **Reproducible, self-hosted builds:** bit-identical compiler output, attested in a transparency log | All | Supply-chain trust in the compiler itself | 🟡 |
| 30 | **Proof-carrying code:** `requires:`/`ensures:` discharged by an SMT solver, with the proof shipped beside the binary | All | When AI writes most code, checking it becomes the bottleneck | 🆕 |

### Top 10 to build first

Ranked by unblocking power, then by market pull:

1. **#1 and #2, freestanding profile and bundled cross toolchain.** Without them, "microcontroller to cloud" is not true.
2. **#9, ownership-aware scheduler.** Measured wins of up to 1000×; small change; Mulk's best demo.
3. **#26, fix WebAssembly.** It is advertised and broken.
4. **#18, integrity labels.** The biggest live pain in AI agents, and a natural extension of `secret`.
5. **#17, parameterised capabilities and certificates.** Needs P1-27 (closure effects) first.
6. **#3, memory budgets.** Matches the hardware-cost trend directly.
7. **#21, CRA evidence bundle.** Regulatory deadlines create urgent buyers.
8. **#6, low-bit SIMD kernels.** Cheap-hardware inference, measured against llama.cpp and bitnet.cpp.
9. **#13, `shield`.** The flagship Physical AI safety feature.
10. **#10, mixed-criticality partitioning.** Removes the "Python brain / C++ spine" split.

## 7. Blockers found

| # | Blocker | Evidence | Fix | Tracked |
| ---: | :--- | :--- | :--- | :--- |
| B1 | Hosted runtime prelude in every program | 789-line C for a 20-line program; freestanding compile fails on `stdio.h` | Emit runtime pieces on demand; a `--profile=freestanding` that forbids hosted headers | P1-33 |
| B2 | No bundled cross toolchain | Every cross target fails without `--linker`/`--sysroot` | Ship clang/lld/picolibc, or drive `zig cc`, with target presets | P1-33 |
| B3 | Invalid WebAssembly output | `_start` calls a three-parameter function with none; `send` dropped | Lower WebAssembly from verified `MulkIR`; validate every module with a WebAssembly validator in CI | P1-32 |
| B4 | Scheduler leaves jitter on the table | §5.1 | Time-constraint policy on macOS; sleep-then-spin gated on real-time priority on Linux | P1-31, P1-34 |
| B5 | Benchmark claims that do not survive review | Atomics "2.4×", unmeasured real-time row, broken baselines | Method rules in §10 | P1-30 |
| B6 | Closures launder capabilities | `allow: []` can still do I/O through a closure | Effect rows on function types (RFC) | P1-27 |
| B7 | Naive GPU backend | Fixed matmul template | Lower through MLIR `linalg` to vendor backends | P1-35 |
| B8 | No certification story | Rust has a qualified compiler; Mulk has none | Start a qualification plan: coding profile, tool-qualification documents, traceability | Roadmap |

## 8. Positioning against established languages

| | C / C++ | Rust | Zig | Go | Mojo | Ada / SPARK | **Mulk (target)** |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Memory safety | ❌ | ✅ | ⚠️ | ✅ (GC) | ⚠️ | ✅ | ✅ |
| No GC, tiny binaries | ✅ | ✅ | ✅ | ❌ | ⚠️ | ✅ | ✅ |
| Capabilities checked at compile time | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ |
| Secret / integrity data flow | ❌ | ❌ | ❌ | ❌ | ❌ | ⚠️ (SPARK flow) | ✅ |
| Timing budgets (WCET) in the language | ❌ | ❌ | ❌ | ❌ | ❌ | ⚠️ | ✅ |
| Physical units | ❌ | crates | ❌ | ❌ | ❌ | ⚠️ | ✅ |
| SBOM / signed OTA from the compiler | ❌ | tools | ❌ | tools | ❌ | ❌ | ✅ |
| GPU kernels | CUDA | ⚠️ | ⚠️ | ❌ | ✅ | ❌ | ⚠️ |
| Qualified for safety standards | ✅ | ✅ (Ferrocene) | ❌ | ❌ | ❌ | ✅ | ❌ (B8) |
| Microcontroller targets that build | ✅ | ✅ | ✅ | ⚠️ (TinyGo) | ❌ | ✅ | ❌ (B1, B2) |

**Where Mulk wins:** no other language checks capabilities, data flow, timing, memory and units together. **Where Mulk loses today:** microcontroller builds, certification and GPU kernels. Close the first two; for GPUs, interoperate rather than compete.

## 9. Roadmap

| Horizon | Deliverables | Proof |
| :--- | :--- | :--- |
| **0–3 months** | P1-30 to P1-34; freestanding profile and a bundled toolchain for Cortex-M33 and RISC-V; a WebAssembly validator in CI; RFCs for integrity labels, parameterised capabilities and memory budgets | A blink + PID + CAN demo on a $5 RISC-V board; published jitter benchmark on a `PREEMPT_RT` board |
| **3–12 months** | Integrity labels and capability certificates (after P1-27); memory and stack budgets; low-bit SIMD kernels; `shield`; CRA evidence bundle; coordinate-frame types; mixed-criticality partitioning | Agent prompt-injection benchmark with zero attacks that compile; ternary model on a Raspberry Pi-class board vs bitnet.cpp |
| **12–36 months** | MCU NPU offload; `deterministic` effect; error-bounded numerics; MLIR GPU backend; CHERIoT target; qualification programme; SMT contracts with proof output | A certified-profile pilot with an industrial partner; end-to-end Physical AI reference (sensor → MCU → robot computer → cloud fleet) in Mulk |

**Candidate RFCs:**
- 0007 Parameterised capabilities and capability certificates
- 0008 Integrity labels, `endorse` and the label lattice
- 0009 `shield` runtime-assurance construct
- 0010 `deterministic` effect
- 0011 Error-bounded numeric types
- 0012 Static contracts and proof-carrying output
- 0013 Freestanding profile and on-demand runtime
- 0014 Memory, stack and energy budgets
- 0015 Mixed-criticality partitioning and the real-time scheduler contract

## 10. Benchmark program

**Hardware tiers.** Every result is reported per tier, because "fast on cheap hardware" is the claim:

| Tier | Example | Why |
| :--- | :--- | :--- |
| MCU | Cortex-M33 with 64–256 KB SRAM; RISC-V MCU (for example ESP32-C/S series) | Sensors, motor control, TinyML |
| Single-board computer | Raspberry Pi Zero 2 / Pi 5, Jetson Orin Nano | Robot computers, gateways |
| Laptop / desktop | 8–16 GB, 4–12 cores | Developers, small servers |
| Server | Multi-socket x86_64 and Arm | Cloud and AI infrastructure |

**Workloads against battle-tested tools:**

| Workload | Baseline | Metrics |
| :--- | :--- | :--- |
| Hard real-time loop, idle and under load | C and Rust on `PREEMPT_RT`; ROS 2 | p50 / p99 / p99.9 / max jitter, missed deadlines |
| Motor control and CAN-FD on an MCU | C (vendor HAL), Rust (Embassy) | Flash and RAM used, ISR latency |
| Low-bit LLM decode on CPU | llama.cpp, bitnet.cpp | Tokens/s, p99 per-token latency, peak memory, joules per token |
| TinyML inference on MCU + NPU | TensorFlow Lite Micro, vendor SDKs | Latency, RAM, energy per inference |
| Confined tool-call execution | Docker, gVisor, Firecracker, Wasmtime | Cold start, per-call overhead, escapes blocked |
| Approximate nearest-neighbour search | FAISS (HNSW), hnswlib | Recall@10 vs queries/s, memory |
| Agent gateway (TLS, JWT, JSON) | Go `net/http`, Rust `axum`, nginx | Requests/s and p99 under open-loop load |
| Deterministic reductions | Same kernel with unordered reductions | Bit-identical outputs across thread counts, overhead |

**Method rules (from the P1-30 audit):**
- Equal algorithms and memory orders across languages, or label rows "standard library only".
- Every program reports its own metric; the harness never fills one in.
- Workloads ≥ 200 ms; median with a 95% confidence interval over ≥ 20 runs.
- Pinned cores, a quiet machine; report energy where the hardware allows.
- Any baseline that errors is fixed or removed before publication.

## 11. References

**Markets, hardware and regulation (2025–2026)**
- Quartz, "The AI memory chip shortage has pushed up prices from PCs to cars" — https://qz.com/how-the-ai-memory-crunch-went-from-sold-out-chips-to-pricier-cars
- Tech Insider, "DDR5 RAM Prices Up 110% as AI Devours Memory" — https://tech-insider.org/ddr5-ram-prices-2026/
- Shattered, "Memory Chip Shortage 2026: PC Prices Up 17%, Gartner Says" — https://shattered.io/memory-chip-shortage-pc-prices-up-17-percent-2026/
- S&P Global, "AI's energy problem" — https://www.spglobal.com/en/research-insights/special-reports/ai-energy-problem-why-it-might-be-fine
- Computer Weekly, "The power crunch" — https://www.computerweekly.com/opinion/The-power-crunch-How-energy-constraints-reshape-datacentre-strategy
- All About Circuits, "4 Standout Microcontrollers From Embedded World 2026" — https://www.allaboutcircuits.com/news/4-standout-microcontrollers-from-embedded-world-2026/
- Octopart Pulse, "Your MCU got smarter" — https://octopart.com/pulse/p/your-mcu-got-smarter
- CISA, "The Case for Memory Safe Roadmaps" — https://www.cisa.gov/case-memory-safe-roadmaps
- TechTarget, "EU Cyber Resilience Act reporting: What CISOs need to know" — https://www.techtarget.com/cybersecurity/feature/EU-Cyber-Resilience-Act-reporting-What-CISOs-need-to-know
- Sonatype, "The CRA Reporting Deadline Is Almost Here" — https://www.sonatype.com/blog/the-cra-reporting-deadline-is-almost-here
- The Register, "Rust core library partly polished for industrial safety spec" — https://www.theregister.com/2025/12/04/rust_core_library_partly_polished/
- Simon Willison, "Mojo is now open source" — https://simonwillison.net/2026/Aug/18/mojo-is-now-open-source/
- CHERI project — https://cheri.cst.cam.ac.uk/

**AI systems and agent security**
- Wang, J. et al. "1-bit AI Infra: Part 1.1, Fast and Lossless BitNet b1.58 Inference on CPUs." 2024 — https://arxiv.org/html/2410.16144v2
- Intel, 2-bit inference on AI PCs, 2025 — https://arxiv.org/pdf/2508.06753v1
- Kaspersky, "Practical attacks on corporate AI agents" — https://www.kaspersky.com/blog/ai-agents-under-attack-2026-incidents/56169/
- OWASP GenAI, "Agentic AI exploit roundup Q3 2026" — https://genai.owasp.org/2026/10/08/genai-and-agentic-ai-exploit-roundup-q3-2026/
- "Are AI-assisted Development Tools Immune to Prompt Injection?" 2026 — https://arxiv.org/html/2603.21642
- Debenedetti, E. et al. "Defeating Prompt Injections by Design." 2025.
- Thinking Machines Lab. "Defeating Nondeterminism in LLM Inference." 2025.

**Robotics and real time**
- "LITHE: Bridging Best-Effort Python and Real-Time C++." 2026 — https://arxiv.org/pdf/2603.07442
- ROS 2 containerization and jitter, *Processes* 14(804), 2026 — https://mdpi-res.com/d_attachment/processes/processes-14-00804/article_deploy/processes-14-00804.pdf
- techUK, "Rethinking robotics infrastructure for Physical AI" — https://www.techuk.org/insights/guest-insights/rethinking-robotics-infrastructure-for-physical-ai

**Foundations**
- Alshiekh, M. et al. "Safe Reinforcement Learning via Shielding." AAAI 2018.
- Ames, A. D. et al. "Control Barrier Functions: Theory and Applications." ECC 2019.
- Denning, D. E. "A Lattice Model of Secure Information Flow." CACM, 1976.
- Goguen, J. A. and Meseguer, J. "Security Policies and Security Models." IEEE S&P, 1982.
- Miller, M. S. "Robust Composition." PhD thesis, Johns Hopkins University, 2006.
- Moore, R. E. *Interval Analysis.* Prentice-Hall, 1966.
- Myers, A. C. and Liskov, B. "Protecting Privacy Using the Decentralized Label Model." ACM TOSEM, 2000.
- Necula, G. C. "Proof-Carrying Code." POPL 1997.
- Sha, L. "Using Simplicity to Control Complexity." IEEE Software, 2001.
- Solovyev, A. et al. "Rigorous Estimation of Floating-Point Round-off Errors with Symbolic Taylor Expansions." FM 2015.
