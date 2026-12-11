# Mulk for Enterprise Engineering & Critical Infrastructure

> **Toolchain:** `mulk 0.1.0-alpha-4` · **Edition:** `2027` preview · **License:** Apache-2.0 OR MIT

Enterprise teams evaluating **Mulk** across robotics, Physical AI, financial clearing, edge IoT, and regulated cloud infrastructure adopt one compiled toolchain to eliminate runtime fragmentation, ambient authority vulnerabilities, and GC tail latency.

---

## 1. Architectural Value Proposition

Modern production stacks split safety-critical control from application validation and cloud APIs—running C++/ROS 2 for actuators, Python/FastAPI for AI orchestration, and external scanners for compliance. Mulk replaces this split stack with **one ahead-of-time native compiler**:

1. **Deterministic Tail Latency (Zero GC):** Static borrow/move ownership (`read`, `edit`, `take`), lexical heap lifetimes (`Own<T>`), `StaticArena<N>`, and `memory: noHeap` abolish stop-the-world pauses. Verified in [`benchmarks/lang-suite/`](../benchmarks/lang-suite/RESULTS.md) (`~1.8 MB` RSS, zero-GC C23/LLVM native output).
2. **Default-Deny Supply Chain:** Third-party dependencies default to zero capabilities (`allow = []`), build-time scripts are banned (`allowBuildScripts = false`), and `Mulk.lock` binds SHA-256 content hashes and publisher provenance via `mulk approve`.
3. **Compile-Time Auditability ("One Sight"):** No preprocessor macros, no hidden allocations, and explicit `allow: [...]` + `memory:` + `every:` declarations visible on every `task`, `func`, and `route`.

```mlk
// Example: capability-bounded telemetry sealing under strict noHeap policy
module enterprise.gateway

import hal.{console, radio}
import std.units.{NewtonMeters}

func sealCommand(torque: NewtonMeters, secret key: Text) -> Text
    memory: noHeap
    allow: [radio]
{
    let sealed = encrypt(torque, using: key)
    send sealed to radio
    return declassify("telemetry sealed for downlink", "confirmation string contains no secret key")
}

task main
    memory: noHeap
    allow: [console, radio]
{
    let secret deviceKey = "prod-hsm-derived-key"
    let ack = sealCommand(12.5.Nm, deviceKey)
    send ack to console
}
```

---

## 2. Security, Provenance & Compliance Alignment

Mulk embeds supply-chain inventory and static security proofs directly into `mulk build --release` and `mulk audit --diag=json`.

| Control Area | Enforced Compiler / CLI Mechanism | Standards Alignment *(Software Patterns)* |
| :--- | :--- | :--- |
| **Artifact Provenance & BOMs** | `mulk build --release --sign-key=...` generates RFC 8032 Ed25519 `.provenance.json` + CycloneDX 1.6 Multi-BOM (`sbom`, `cbom`, `mlbom`, `hbom`) | **EU Cyber Resilience Act (CRA)**, **US EO 14028**, **SLSA**, **NTIA** |
| **Secret Flow & Side-Channel Safety** | Compile-time `secret` taint blocks unencrypted sinks/branches (`[E0510]`); stack secret buffers zeroized; branchless `ctSelect` + audited `@declassifies` restricted to canonical `std/` | **CWE-200**, **CWE-208**, **OWASP ASVS** |
| **Zero-Trust Least Privilege** | Pure functions (`allow: []`), attenuation down call graphs (`[E0501]`), table-scoped ORM (`db.only(tables: [...])`, `[E0601]`–`[E0605]`) | **NIST SP 800-207 (Zero Trust)**, **NIST SSDF SP 800-218** |
| **Real-Time & Physical Safety** | `every:` 7-rule static verifier (`[E0401]`–`[E0408]`), `@wcet(ns: ...)` on C FFI, 6D SI units & coordinate frames (`[E0310]`–`[E0313]`) | **ISO 26262**, **IEC 61508**, **DO-178C** engineering patterns |

> **Transparency Notice:** Mulk enforces deterministic compiler checks and emits auditable CycloneDX/provenance reports, but the toolchain itself is an early `0.1.0-alpha-4` project and is **not** a third-party certified compiler qualification suite. Additionally, host builds simulate CAN/NPU hardware when physical devices are absent (logged on `stderr`), `std.crypto.pq` provides constant-time zero-heap C17 implementations of NIST FIPS 202 (SHA3/SHAKE), FIPS 203 (`ML-KEM-768`), and FIPS 204 (`ML-DSA-65`) pending a formal third-party audit, and TLS connections enforce **TLS 1.3 minimum** uniformly by default (`TLS 1.2` opt-in). See [`ROADMAP.md`](../ROADMAP.md).

---

## 3. Production Deployment & Operations

- **Linux Packages (`.deb` / `.tar.gz`):** Install verified multi-arch (`x86_64` and `arm64` / AWS Graviton / Azure Cobalt) packages from [GitHub Releases](https://github.com/mulklang/mulk/releases) with mandatory SHA-256 verification.
- **Air-Gapped Environments:** Export reproducible source/dependency/binary bundles with `mulk bundle` + `mulk verify`.
- **Containers & Cloud Infrastructure:** Generate non-root multi-stage `Dockerfile`, `.dockerignore`, `compose.yml`, and `systemd` unit files directly from any Mulk service (`mulk docker app.mlk --compose --systemd`), and run cloud-agnostic Linux HTTP/HTTPS/WS/SSE servers (`mulk serve app.mlk --host=0.0.0.0 --port=8080`).
- **Observability:** Structured JSON diagnostics (`--diag=json`), `mulk audit --diag=json`, and OpenTelemetry export hooks (`mulk otel`).

---

## 4. Next Steps for Evaluation Teams

1. Verify the local compiler and guarantee suite: `./stage0/target/release/mulk doctor` and `bash examples/guarantee_rover/verify.sh` (must report 0 failed).
2. Inspect [Zero-to-Hero Handbook](../docs.md) for side-by-side comparisons against C++20, Rust, Zig, Go, Python, and TypeScript.
3. Review open engineering items and architectural transparency in [feedback.md](../feedback.md) and [SECURITY.md](../SECURITY.md).
