# `03` — Zero-Trust Compilation & Security (`v0.1`)

## 1. Zero Ambient Authority (`allow`)

- Every `task` and `func` is **pure by default** (`allow: []`).
- Accessing any hardware peripheral, network socket, filesystem handle, environment variable, clock, or logging sink not explicitly listed in the enclosing `allow: [...]` header fails at compile time with `[E0501]`.
- **Capability Attenuation:** Calling a function `f` that declares `allow: [C]` from a caller `g` requires `C ⊆ g.allow`. Capabilities can only shrink across call boundaries, never widen.

## 2. Information-Flow & Constant-Time Safety (`secret`)

- The `secret` qualifier marks sensitive cryptographic keys, tokens, credentials, and private biometric/telemetry payloads.
- **Taint Propagation:** Any expression derived from a `secret` binding (arithmetic, copies, field projections, struct/list wrapping) inherits `secret` taint.
- **Sink Protection (`[E0510]`):** `secret` values cannot flow into `log`, `print`, `println`, `write`, or raw `send` statements unless passed through an explicit cryptographic sealing primitive (`encrypt`, `seal`, `hash`, `hmac`, `sha256`, `blake3`, `aeadSeal`).
- **Side-Channel Elimination (`[E0510]`):** Branching (`if`, `match`, `for` bounds) or memory indexing (`table[secretIdx]`) on a `secret` value is a compile-time error, guaranteeing branchless constant-time execution.

## 3. Supply-Chain Security (`Mulk.toml` & `mulk approve`)

- Third-party dependencies default to pure execution (`allow = []`).
- Build/install scripts are permanently disabled (`allowBuildScripts = false`).
- Release builds (`mulk build --release`) emit a CycloneDX SBOM and capability audit graph alongside the native binary.
