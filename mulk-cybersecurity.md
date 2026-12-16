# Mulk Defense-First Cybersecurity Architecture & Threat Report

> **Toolchain Baseline:** `mulk 0.1.0-alpha-4` (Edition `2027` preview) · **Scope:** Modern & Future Cyberattack Landscape, Defense-First Protocol, Verified Native Mulk Security Controls, and Built-In Compiler/Runtime Hardening Roadmap  
> **Transparency:** Claims below distinguish strictly between controls **verified in the repository today** and **proposed defense-first capabilities** on Mulk's security roadmap.

---

## Executive Summary

Cyberattacks are shifting from opportunistic, human-paced intrusions to **machine-speed, autonomous, multi-stage campaigns**. Threat actors combine:

1. **Autonomous AI Exploitation & Agentic Abuse** — LLM-driven vulnerability discovery, exploit synthesis, indirect prompt injection, and Model Context Protocol (MCP) / tool-permission hijacking.
2. **Software Supply-Chain Compromises** — dependency confusion, poisoned build scripts, hijacked maintainer tokens, and opaque transitive C/native dependencies.
3. **"Harvest Now, Decrypt Later" (HNDL)** — mass interception of encrypted traffic today for decryption once fault-tolerant quantum computers mature.
4. **Living-off-the-Land (LotL) & API Logic Abuse** — bypassing signature scanners through Broken Object Level Authorization (BOLA), Server-Side Request Forgery (SSRF), insecure deserialization, and credential/token replay across microservices.
5. **Microarchitectural & Physical-Cyber Attacks** — cache/timing side channels, speculative execution leaks, unverified MCU firmware flashing, and forged industrial fieldbus frames.

Traditional software stacks defend against these threats with **bolt-on tooling**: external SAST/DAST scanners, runtime WAFs, manual security checklists, and heavyweight container wrappers built on top of memory-unsafe C/C++ or ambient-authority dynamic runtimes (Python/Node.js). When every library inherits ambient access to the network, filesystem, environment, and raw pointers, a single compromised dependency or parsed payload can pivot across the process.

**Mulk adopts a Defense-First Compiler Architecture:** security invariants are lifted into the language grammar, static type/effect/taint system, verified intermediate representation (`MulkIR`), and build/package pipeline so that entire vulnerability classes fail to compile or fail closed at runtime before deployment.

---

## 1. Threat Landscape Research (2025–2035)

Grounded in **OWASP Top 10 (2025/2026)**, **OWASP Top 10 for Agentic Applications**, **MITRE ATT&CK / ATLAS**, **CISA Secure by Design**, **NIST SP 800-207 (Zero Trust)**, **NIST SSDF SP 800-218**, **NIST FIPS 202/203/204 & NSA CNSA 2.0**, **SLSA / VEX**, and the **EU Cyber Resilience Act (CRA) / NIS2**:

| Threat Domain | Modern & Emerging Attack Vectors | Industry Standards / Mandates | Why Bolt-On Defenses Fail |
| :--- | :--- | :--- | :--- |
| **1. Memory & Arithmetic Corruption** | Buffer over-reads/writes, use-after-free, double-free, data races, signed integer wrap leading to under-allocated buffers, ROP/JOP control-flow hijacking | **CISA Secure by Design**, CWE-119/125/416/190/787 | Sanitizers (`ASan`/`UBSan`) catch only exercised paths in QA; C/C++ exposes raw pointer aliasing and UB by default |
| **2. Software Supply Chain Failures** | Malicious install/build scripts, typosquatting, hijacked CI runners, transitive dependencies silently phoning home with `.env`/SSH keys, alert fatigue from unexploitable CVEs | **OWASP A03 (2025)**, **SLSA**, **EU CRA**, **SBOM + VEX**, **US EO 14028** | Lockfiles without capability sandboxing allow any "JSON helper" package to spawn shells or open sockets at build or runtime |
| **3. Quantum & Side-Channel Cryptography** | HNDL ciphertext capture targeting RSA/ECDH; Spectre/cache-timing probes (`Flush+Reload`), secret-dependent branch/index leakage, TLS 1.2 downgrade, missing hostname/IP SAN checks | **NIST FIPS 202 / 203 (`ML-KEM`) / 204 (`ML-DSA`)**, **NSA CNSA 2.0**, CWE-208/295 | Compilers optimize away naive secret zeroization or introduce branches; non-constant-time crypto leaks keys over network/local timing |
| **4. Ambient Authority, API & Logic Flaws** | Broken Access Control / BOLA, SSRF into cloud metadata (`169.254.169.254`), multi-tenant SQL data leakage, SQL injection, exception-handling fail-open states, mass assignment | **OWASP A01 / A02 / A10 (2025)**, **OWASP API Top 10**, **NIST SP 800-207** | Every dependency shares global `net`/`fs`/`env`; tenant predicates rely on developer memory on every query |
| **5. AI & Autonomous Agentic Attacks** | Indirect prompt injection & Logic-layer Prompt Control Injection (LPCI) hidden in docs/web/RAG chunks, MCP tool escalation ("God mode" agents), autonomous exploit chaining | **OWASP Agentic Top 10**, **MITRE ATLAS**, Zero-Trust AI | String concatenation blends system policies with untrusted data; unconstrained tool servers allow read+write+network pivoting |
| **6. Firmware, Fieldbus & Hardware** | Flashing unsigned or placeholder MCU images, missing vector-table fault handlers, forged CAN-FD / EtherCAT actuator commands, compromised VM hypervisors, unpinned physical units | **NIS2**, **IEC 62443 / ISO 26262**, **EU CRA**, **CHERI / CET / SEV-SNP / TDX** | Host/target mismatch silently builds wrong-arch artifacts; lack of physical-unit or WCET proofs enables physical damage |

---

## 2. The Defense-First Security Protocol

To withstand autonomous attackers and future cryptographic breakages, a platform must enforce **seven defense-first axioms** in depth—from source syntax down to hardware execution:

1. **Zero Ambient Authority (Default-Deny Capabilities):** Code—especially third-party packages and tool plugins—has **zero** access to OS resources (`net`, `fs`, `env`, `clock`, hardware buses, FFI) unless explicitly granted in both package manifest and function signature, attenuating strictly down call graphs.
2. **Information-Flow Separation (Confidentiality & Integrity Lattices):**
   - *Confidentiality (`secret` taint):* Sensitive values (keys, tokens, credentials, encrypted columns) never leave unsealed or enter branches/table lookups that leak timing.
   - *Integrity (`untrusted` taint — planned):* External bytes never reach SQL, shell, URL fetchers, deserializers, or AI prompts without passing through typed, validated parsers.
3. **Compile-Time & Hardware-Assisted Memory Safety:** Spatial bounds, temporal lifetimes (`Own<T>` / borrow exclusivity), data-race freedom, checked integer overflow, and hardware CFI / Shadow Stack / PAC-BTI.
4. **Fail-Closed Defaults Everywhere:** TLS enforces TLS 1.3+ and strict hostname/IP verification by default; missing modules, expired/self-signed certs, missing keys, invalid schemas, and unlinked firmware images fail loudly with zero silent fallback.
5. **Hermetic & Verifiable Supply Chain:** Banned build-time code execution, cryptographic lockfiles, Multi-BOM (SBOM, CBOM, ML-BOM, HBOM), VEX exploitability status, and signed build provenance (SLSA / Ed25519 + ML-DSA).
6. **Crypto Agility & Post-Quantum Readiness:** Side-by-side classical + NIST PQC primitives (`ML-KEM-768`, `ML-DSA-65`, `SHA3`/`SHAKE`) in zero-heap constant-time C/native implementations with explicit memory zeroization.
7. **Deterministic Resource & Real-Time Budgets:** Static heap prohibition (`noHeap`), bounded loops, explicit `limit a..b` invariants, and WCET ceilings defeat algorithmic complexity / DoS attacks and actuator runaway.

---

## 3. Mulk's Verified Native Defense Line Today (`v0.1.0-alpha-4`)

Every mechanism below exists and is verified across [`stage0/`](stage0/sema/src/lib.rs), [`compiler/`](compiler/README.md), [`std/`](std/), [`spec/03-zero-trust-security.md`](spec/03-zero-trust-security.md), and the 114-check suite in [`examples/guarantee_rover/verify.sh`](examples/guarantee_rover/verify.sh).

### 3.1 Zero Ambient Authority (`allow`, `[E0501]`, `[E0502]`)
- **Pure by Default:** Every `func`, `task`, and `test` without `allow: [...]` defaults to `allow: []`—blocked from `console`, `fs`, `net`, `env`, `clock`, `radio`, `canBus`, `npu0`, `gpu0`, and `ffi`.
- **Call-Graph & Closure Attenuation:** A caller must hold a superset of every callee's capabilities; capturing or passing capability-using closures to pure parameters fails `[E0501]` ([`spec/rfcs/0005-closures-and-effects.md`](spec/rfcs/0005-closures-and-effects.md)).
- **Single-Pass Auditability:** Declared in source headers and audited via `mulk audit --diag=json` and `mulk lint --strict`.

### 3.2 Information-Flow, Side-Channel & Post-Quantum Crypto (`secret`, `[E0510]`)
- **Static `secret` Taint Tracking:** Propagates across variables, return values (3-pass fixpoint declassification summary), `record` fields, generic enums/containers (`List`, `Map`, `Set`, `TextBuf`, `Lock`, `Atomic`), closures, `.env` secrets, and `@encrypted(.aead)` database fields.
- **Sink & Side-Channel Blocking (`[E0510]`):** Rejects unencrypted `send` to `console`/`radio`/`net`/`fs`, rejects `if`/`match`/loop-bound branching on secrets, and rejects secret-indexed lookups (`tbl[secretIdx]`). Constant-time primitives `ctSelectU64` and `ctDiffU64` ([`std/crypto/aead.mlk`](std/crypto/aead.mlk)) emit branchless arithmetic/selection.
- **Canonical `@declassifies` Trust Root:** Only modules inside the verified toolchain `std/` root (`MULK_STD`) may define `@declassifies`; user `std.*` / `mulk.*` spoofs fail `[E0510]` / `[E0290]`. Every `declassify(expr, "reason")` site is enumerated by `mulk audit --diag=json` and strips newlines to stop log injection.
- **AEAD & NIST FIPS 202 / 203 / 204 Crypto:**
  - [`std/crypto/aead.mlk`](std/crypto/aead.mlk): RFC 8439 ChaCha20-Poly1305 (`encrypt` / `chachaSealStr` with unique nonces), SHA-256, HMAC-SHA256, X25519.
  - [`std/crypto/pq.mlk`](std/crypto/pq.mlk), [`std/crypto/fips203_rt.h`](std/crypto/fips203_rt.h), [`std/crypto/fips204_rt.h`](std/crypto/fips204_rt.h): Constant-time, `-DMULK_NO_HEAP` C17 implementations of **NIST FIPS 202** (`SHA3-256`/`512`, `SHAKE128`/`256`), **NIST FIPS 203 (`ML-KEM-768`)**, and **NIST FIPS 204 (`ML-DSA-65`)** using OS CSPRNG (`arc4random_buf` / `getrandom`), `mulk_pq_zeroize` secret wipes, and `secret` keys (`MlKem768KeyPair.secretKey`, `MlDsa65KeyPair.secretKey`). *(Third-party formal cryptographic audit remains planned prior to `1.0.0`.)*

### 3.3 Memory, Ownership, Arithmetic & Concurrency Safety (`[E0301]`–`[E0320]`, `[E0401]`–`[E0408]`)
- **Ownership & Lifetimes (`stage0/sema/src/ownership.rs`):** Enforces `read` / `edit` / `take` exclusivity (`[E0301]` use-after-take, `[E0303]` conflicting mutable alias or shared write in `parallel`, `[E0304]` immutable mutation), lexical `Own<T>` tracking (`[E0302]` dangling `.asStr()` / escaped `Channel<T>`), and deterministic `always` / `onFail` cleanup ([`spec/rfcs/0004-heap-memory-and-own.md`](spec/rfcs/0004-heap-memory-and-own.md)).
- **Bounds & Arithmetic Traps (`spec/05-arithmetic-and-overflow.md`):** Signed/unsigned overflow (including `INT64_MIN / -1` and unary `-`), division/modulo by zero, fixed array/list/matrix indexing (`[E0316]`), `Bytes.addByte` (`0..255`), `Atomic.add` overflow, and runtime `limit a..b` bounds trap cleanly rather than corrupting memory; overflow traps report source line numbers across both C23 and `MulkIR-SSA` LLVM IR. Explicit wrap/saturate arithmetic (`wrappingAdd`, `saturatingAdd`) is opt-in.
- **No-GC Real-Time Isolation:** `memory: noHeap`, `StaticArena<N>`, lock-free `_Atomic` SPSC `Channel<T>`, `Lock<T>`/`ReadWrite<T>`/`Atomic<T>` ([`spec/rfcs/0006-containers-and-sync.md`](spec/rfcs/0006-containers-and-sync.md)), `process`-isolated `supervise` restarts, and the 7-rule `every:` verifier (`[E0401]`–`[E0408]`) eliminating allocation/recursion/unbounded loops/unannotated FFI WCET (`@wcet(ns: ...)`).

### 3.4 Supply-Chain Lockfiles, Multi-BOM & Signed Releases (`stage0/sema/src/manifest.rs`, `stage0/cli/src/tools.rs`)
- **Zero-Trust `Mulk.toml` Defaults:** `allowBuildScripts = false`, `requireSignedPackages = true`, and `allow = []` for dependencies (`mulk approve --lock/--check`, `[E0502]`–`[E0504]`).
- **Transitive Header Cache Pinning (`MULK_OBJ_CACHE_V2`):** Recursive SHA-256 hashing of `#include "..."` headers and compiler `-MD -MF` `.deps` verification prevents stale object cache poisoning.
- **Cryptographic Provenance & CycloneDX 1.6 Multi-BOM:** `mulk build --release --sign-key=...` emits Ed25519 `.provenance.json`, `.cdx.json` SBOM, capability `.audit.json`, and Multi-BOM (`sbom`, `cbom`, `mlbom`, `hbom`) + VEX (`mulk verify`, `mulk bundle`, `mulk keygen`).
- **Self-Hosting Determinism:** Pure-Mulk `compiler/` achieves byte-for-byte `stage2 == stage3` convergence (`mulk selfhost --diag=json`) and Stage-2 `E0308` parity for `void`/opaque C header returns (`compiler/cproto.mlk`, `compiler/sema_types.mlk`).

### 3.5 Transport, Auth, Identity, Schema & Relational DB Hardening
- **TLS 1.3 Default & Strict Identity Checks (`std/net/tls_rt.h`, `std/net/http.mlk`):** Enforces TLS 1.3 minimum by default across OpenSSL/LibreSSL (`MULK_TLS_MIN_VERSION=1.2` strictly opt-in); verifies hostname (`SSL_set1_host` with whole-label wildcards only) and IP literals (`X509_VERIFY_PARAM_set1_ip_asc`, RFC 6066 SNI omission); supports strict custom PEM/DER `MULK_TLS_CA` pinning; macOS SecureTransport fails closed unless TLS 1.2 is explicitly opted in.
- **Auth & Privacy-Preserving IDs:** Constant-time HS256 JWT + RS256/ES256 JWKS verification in [`std/net/auth.mlk`](std/net/auth.mlk); `std.id` `MUID-256 PQ` with keyed blinding (`muidMask` / `muidUnmask`, [`std/id/id.mlk`](std/id/id.mlk)).
- **SQLi, BOLA & Schema Guards (`stage0/sema/src/db.rs`, `std/db/db.mlk`):** Compile-time ORM passes (`[E0601]`–`[E0605]`) enforce parameterized queries, `@tenantScoped` tenant isolation, `@encrypted(.aead)` columns, `@version` optimistic locking, and table allowlisting (`db.only(tables: [...])`); `parse` traps on invalid input (`tryParse -> T?`) and enforces `limit a..b` (`[E0317]`) with secret redaction (`[REDACTED]`).

### 3.6 Firmware, Containers & WASI Isolation
- **Non-Root Containers (`mulk docker`):** Emits multi-stage least-privilege Dockerfiles and Compose/systemd units.
- **Freestanding MCU & Firmware Safety (`stage0/codegen/src/baremetal.rs`, `stage0/cli/src/tools.rs`):** `--profile=freestanding` strips libc/POSIX headers cleanly; `ELFCLASS32` images include fault-vector tables; non-dry-run `mulk flash` refuses unlinked placeholder images (`not-linked-refused`).
- **WASI Preview 1/2/3 (`stage0/codegen/src/wasm.rs`):** Compiles & validates `wasm32-wasip3` sandboxes cleanly (`node:wasi` verified).

---

## 4. Honest Gaps & Attack-Surface Boundaries Today

Before adding future defenses, defenders must recognize current boundaries honestly:
1. **Alpha Pre-`1.0.0` Status:** Mulk `0.1.0-alpha-4` is not yet formally certified (ISO 26262 / Common Criteria) or audited by an independent cryptography lab.
2. **Trusted `import c` FFI Boundary:** Once `import c "..."` satisfies typed return extraction (`c_proto.rs` / `cproto.mlk`), capability grants (`allow: [ffi]`), and `@wcet`, the linked C code shares the process address space and is trusted not to violate memory safety.
3. **No Static Integrity (`untrusted`) Lattice Yet:** `secret` blocks confidentiality leaks (`E0510`), but Mulk does not yet distinguish untrusted network/file/prompt strings from trusted internal SQL templates, shell arguments, or AI system prompts at the type level.
4. **Classical-Only Network TLS & Single-Algo Signatures:** `std.crypto.pq` exists at the library layer, while `std/net/tls_rt.h` currently negotiates OpenSSL/LibreSSL classical TLS 1.3 and `mulk verify` / `mulk ota` sign with Ed25519 rather than hybrid `X25519MLKEM768` + `ML-DSA-65`.
5. **Hardware Exploits / Speculation / Compiler-Enforced CFI Not Wired Yet:** Host compiler invocations do not yet mandate `-fcf-protection=full` / `-mbranch-protection=standard` / `-fzero-call-used-regs=used`, and `MulkIR-SSA` does not yet reject secret-dependent variable-latency instructions.
6. **Platform & Bundled Cross-Linker Gaps:** Windows Tier-1 / Schannel fallback is deferred; `P1-33` linker/startup/atomic flags and board memory maps are integrated, while bundling `ld.lld` + `compiler-rt`/sysroots inside release archives and live hardware GPU/Jetson/MCU CI runners remain open.

---

## 5. Strongest Defense Line: Proposed Native Mulk Security Roadmap

To make Mulk the premier **defense-first systems, cloud, and agentic-AI language**, the following six built-in compiler and runtime pillars close the remaining future attack surfaces:

### Pillar A — Dual Integrity Lattice: `untrusted` Input Taint (`[E0511]`)
- **Problem Defeated:** Injection (SQLi, Command Injection, XSS), SSRF, Path Traversal, Deserialization RCE, and Indirect Prompt Injection.
- **Design:** Mirror `secret` (confidentiality) with `untrusted` (integrity) in `stage0/sema` and `compiler/sema`:
  - All inputs from `net`, `fs`, HTTP headers/bodies, CLI args, `env`, or RAG vector stores return `untrusted` data by default.
  - Sensitive sinks (`dbSql`, `httpRequest` URL host, file paths outside rooted dirs, `spawn`, AI system instructions) reject `untrusted` arguments at compile time (`[E0511]`).
  - Only canonical validation boundaries (`parse(Schema, input)`, `tryParse`, parameterized `dbPrepare`/`dbBindStr`, allowlisted `safeUrl(hostAllowlist)`, or `@sanitizes` stdlib decoders) promote `untrusted T` to `validated T`.

### Pillar B — Built-In Agentic AI & MCP Security Guardrails (`[E0512]`, `mulk mcp`)
- **Problem Defeated:** OWASP Agentic AI Top 10 (Goal Hijack, MCP Tool Escalation, LPCI memory poisoning, runaway cost/action loops).
- **Design:**
  - Sub-scoped HAL & MCP capabilities: `allow: [mcp.readOnly, net.allowlist("api.internal")]` plus compile-time separation between `trusted policy` strings and `untrusted context` in `std.net.agent`.
  - Mandatory declarative limits on autonomous tasks: `maxCalls: N`, `maxBytes: N`, `within: <duration>`, and `@requiresHumanApproval` tokens for state-mutating tools (payments, IAM changes, DB DDL, firmware flash).
  - Signed tool manifests (`mulk mcp --verify-policy=...`) preventing rogue or mutated tool schemas at runtime.

### Pillar C — Hardware CFI, Stack/Register Scrubbing & SSA Constant-Time Proofs
- **Problem Defeated:** Spectre/Meltdown cache timing, ROP/JOP exploits inside linked C libraries, key material left in CPU registers/stack spills.
- **Design:**
  - Default release C/LLVM hardened flags: `-fstack-protector-strong`, `-D_FORTIFY_SOURCE=3`, `-fPIE` + full RELRO/`-Wl,-z,now,-z,noexecstack` on ELF, x86_64 `-fcf-protection=full` (CET Shadow Stack + IBT), and AArch64 `-mbranch-protection=standard` (PAC + BTI).
  - Emit `-fzero-call-used-regs=used` / explicit `zeroize_stack` barriers on any `func` handling `secret` parameters or locals.
  - Extend `stage0/codegen/src/ssa.rs` (`verify_ssa_module`) with a **Constant-Time Pass** rejecting variable-time operations (`sdiv`/`srem`, floating-point, secret-indexed loads, non-cmov branches) on `secret`-tainted SSA registers—guaranteeing invariance across C23, LLVM IR, and native objects.

### Pillar D — Zero-Trust Workload Identity, Attestation & SSRF Egress Firewalls (`std.net.attest`)
- **Problem Defeated:** SSRF (`169.254.169.254` / RFC 1918 lateral probing), static API-key theft, compromised VMs/nodes, BOLA cross-tenant leaks.
- **Design:**
  - **DNS/IP Egress Guard:** Built-in `net.publicOnly` capability modifier resolved inside `std/net/tls_rt.h` & `http_client_rt.h` right after `getaddrinfo()` and before `connect()`, blocking loopback, link-local metadata (`169.254.0.0/16`, `fe80::/10`), and private RFC 1918/4193 ranges (eliminating DNS rebinding TOCTOU).
  - **Native SPIFFE / mTLS:** Short-lived SVID auto-rotation and declarative peer policy (`allow: [net.mtls("spiffe://prod.org/billing/*")]`).
  - **Confidential Computing Attestation:** Standardized `std.os.attest` trait verifying TPM quotes, AMD SEV-SNP, and Intel TDX evidence before unsealing HSM/KMS keys.
  - **Mandatory Capability-Token BOLA Check in `mulk.web` + `mulk.db`:** Require every `@route` handler touching `@tenantScoped` records to bind an authenticated `Claims` / `Muid<Tenant>` capability proof so cross-tenant reads fail compilation (`[E0606]`).

### Pillar E — Hybrid Post-Quantum Crypto Agility & SLSA L3+ Provenance
- **Problem Defeated:** Harvest-Now-Decrypt-Later (HNDL) traffic interception, future quantum signature forgery, compromised CI release pipelines.
- **Design:**
  - Hybrid TLS 1.3 (`X25519MLKEM768`) opt-in/default policy once linked OpenSSL 3.5+ exposes it, plus dual-algorithm release/OTA signing (`Ed25519 + ML-DSA-65`) in `mulk keygen`, `mulk build --release --sign-key`, `mulk ota`, and `mulk verify`.
  - Hermetic source-date-epoch builds emitting SLSA v1.0 in-toto `.intoto.jsonl` predicates alongside `.cdx.json` + `.vex.json`.
  - Add `mulk audit --fail-on=reachable-cve` integrating VEX reachability with call-graph capability provenance.

### Pillar F — Isolated `import c` FFI Sandboxing (`sandboxed`) & Hermetic Bundled Toolchains
- **Problem Defeated:** Memory-corruption CVEs hidden inside third-party C libraries (`libsqlite3`, image/codec parsers, vendor SDKs); unlinked placeholder firmware.
- **Design:**
  - Introduce `import c sandboxed "vendor/parser.h"` compiling untrusted C dependencies into an isolated `wasm32-wasip3` in-process micro-sandbox (via `MulkIR` Wasm linear memory) or OS `seccomp`/`pledge` IPC worker with zero shared writable memory with `secret`-holding Mulk tasks.
  - Bundle `ld.lld`, per-target `compiler-rt` builtins, and `picolibc`/RV32IMAC sysroots in official releases for hermetic signed MCU images without system cross-toolchains.

---

## 6. Immediate Enterprise Defense-First Checklist (Using Mulk Today)

Teams deploying Mulk `0.1.0-alpha-4` today can lock down the strongest available baseline immediately:

```toml
# Mulk.toml — Defense-First Manifest Policy
[package]
name = "critical_service"
edition = "2027"

[security]
allowBuildScripts = false
requireSignedPackages = true

[realtime]
strictWcet = true

[dependencies]
# Every dependency defaults to zero ambient capabilities:
json_fast = { version = "1.0.0", allow = [] }
```

1. **Enforce CI Pre-Push Gate:** Run [`scripts/pre-push-check.sh`](scripts/pre-push-check.sh) and [`scripts/ci-deep.sh`](scripts/ci-deep.sh) (`approve --check`, recursive `mulk check`, `mulk lint --strict`, strict `-std=c17 -Werror` headers, 114-check [`examples/guarantee_rover/verify.sh`](examples/guarantee_rover/verify.sh), ASan/UBSan + TSan).
2. **Audit Every Release:**
   ```bash
   mulk keygen -o ops_release
   mulk build --release --sign-key=ops_release.key src/main.mlk -o dist/service
   mulk verify dist/service --pub-key=ops_release.pub
   mulk audit src/main.mlk --diag=json
   ```
3. **Never Lower TLS Floors Without Justification:** Keep default TLS 1.3 minimum (`MULK_TLS_CA` pinned to an explicit internal CA bundle for private services); verify all hostnames/IPs cleanly.
4. **Minimize `declassify(...)` & `allow: [...]` Scope:** Keep crypto, parsers, and business logic `allow: []` / `memory: noHeap`, isolating `net`/`fs`/`ffi` strictly to thin edge adapters; isolate sensitive queries behind `@tenantScoped` and `@encrypted(.aead)` ORM records.
5. **Isolate Containers & Firmware:** Generate non-root containers via `mulk docker src/main.mlk --compose --systemd`, verify `--profile=freestanding` ELF32 firmware with external cross-toolchains, and rely on `mulk flash` failing closed unless genuinely linked.

---

## References & Internal Evidence

- Normative Security & Arithmetic Specs: [`spec/00-constitutional-laws.md`](spec/00-constitutional-laws.md), [`spec/03-zero-trust-security.md`](spec/03-zero-trust-security.md), [`spec/05-arithmetic-and-overflow.md`](spec/05-arithmetic-and-overflow.md), [`spec/rfcs/0003-ffi-wcet-and-channels.md`](spec/rfcs/0003-ffi-wcet-and-channels.md)–[`0006`](spec/rfcs/0006-containers-and-sync.md)
- Compiler Enforcement: [`stage0/sema/src/`](stage0/sema/src/lib.rs), [`stage0/codegen/src/ssa.rs`](stage0/codegen/src/ssa.rs), [`stage0/codegen/src/baremetal.rs`](stage0/codegen/src/baremetal.rs), [`stage0/codegen/src/wasm.rs`](stage0/codegen/src/wasm.rs)
- Standard Library Security Primitives: [`std/crypto/aead.mlk`](std/crypto/aead.mlk), [`std/crypto/pq.mlk`](std/crypto/pq.mlk), [`std/net/tls_rt.h`](std/net/tls_rt.h), [`std/net/auth.mlk`](std/net/auth.mlk), [`std/id/id.mlk`](std/id/id.mlk), [`std/db/db.mlk`](std/db/db.mlk)
- Verification & Benchmarks: [`examples/guarantee_rover/verify.sh`](examples/guarantee_rover/verify.sh), [`docs/enterprise.md`](docs/enterprise.md), [`benchmarks/lang-suite/RESULTS.md`](benchmarks/lang-suite/RESULTS.md), [`SECURITY.md`](SECURITY.md)
