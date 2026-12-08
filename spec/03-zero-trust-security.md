# `03` — Zero-Trust Compilation & Security (`v0.1`)

> **Status:** Normative (`0.1.0-alpha-4`) · **Related:** [spec/02](02-ownership-and-mem.md) · [spec/05](05-arithmetic-and-overflow.md)

---

## 1. Zero Ambient Authority (`allow`)

- Every `task`, `func`, and `test` is **pure by default** (`allow: []`).
- Accessing any HAL sink or privileged subsystem (`console`, `fs`, `net`, `radio`, `canBus`, `npu0`, `gpu0`, `ffi`, `clock`) not listed in the enclosing `allow: [...]` header fails at compile time with `[E0501]`.
- **Transitive Attenuation:** Calling `f` (`allow: [C]`) from caller `g` requires `C ⊆ g.allow` across all reachable functions and modules (`[E0501]`). Capabilities can attenuate down a call graph, never amplify.

---

## 2. Information-Flow, AEAD Sealing & Constant-Time Safety (`secret`)

| Rule | Description | Diagnostic |
|---|---|---|
| **Taint propagation** | Any value derived from a `secret` binding, `secret` parameter, `@encrypted(.aead)` column, or `.env`/request secret inherits `secret` taint | — |
| **Sink protection** | `secret` values cannot flow into `console`, `radio`, `canBus`, `log`, `print`, `write`, `send`, or HTTP responses unless sealed with `encrypt`/`sha256`/`hmac`/`blake3`/`aeadSeal` or explicitly declassified (`declassify(expr, "reason")`) | `[E0510]` |
| **Side-channel elimination** | Conditional branching (`if secretFlag`), `match` on secrets, bounded `for` trips depending on secrets, and secret-dependent array indexing (`tbl[secretIdx]`) are rejected; use branchless `ctSelect` / `ctDiffU64` | `[E0510]` |
| **Return summary** | A function whose return paths all produce public values or explicitly `declassify`d expressions returns untainted values without double declassification (`P1-18`); otherwise the return remains tainted | — |

- `encrypt(val, using: key)` produces an authenticated `Sealed<T>` ciphertext (`RFC 8439` ChaCha20-Poly1305 with unique 96-bit nonce). Integer keys are rejected (`[E0308]`).

---

## 3. Canonical Toolchain Trust Root (`P0-9`, `[E0290]` / `[E0510]`)

- User modules declaring `module std.*` or `module mulk.*`, or annotating `@declassifies` outside the toolchain's verified `std/` root (`MULK_STD`, `MULK_HOME`, executable sysroot, or `~/.mulk`), are rejected at compile time with `[E0510]`.
- Imports fail closed (`[E0290]` / `[E0306]`): missing toolchain modules or unexported symbols never fall back silently.

---

## 4. Supply-Chain & Release Integrity (`Mulk.toml` / `Mulk.lock`)

- Dependencies default to `allow = []` and `allowBuildScripts = false` with `requireSignedPackages = true`. Enabling build scripts, disabling signature checks, widening dependency capabilities without approval, or using a stale/unverified `Mulk.lock` fails `[E0502]`–`[E0504]`.
- Release builds (`mulk build --release --sign-key=...`) generate CycloneDX SBOM (`.cdx.json`), capability audit (`.audit.json`), Multi-BOM (`.multi-bom.json`), and Ed25519 provenance (`.provenance.json`), verified via `mulk verify`.
