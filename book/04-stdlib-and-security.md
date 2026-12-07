# Chapter 4: Standard Library, Cryptography, Secret Taint & Zero-Trust Supply Chain

## Zero Ambient Authority (`allow: [...]`)

Every `task` and `func` starts pure (`allow: []`). Using `console`, `fs`, `env`, `clock`, `net`, `canBus`, `npu0`, or `radio` without listing the capability in `allow`—directly or transitively across module imports—fails compilation with `[E0501]`.

## Secret Taint & Constant-Time Cryptography (`[E0510]`)

- Values marked `secret` cannot be passed unencrypted to `send`/`log`, used as array indices, or branched on via `if` (`[E0510]`).
- Use hardware branchless `ctSelect` (`CSEL` / `CMOV`), `encrypt(..., using: secret key)`, or `std.crypto`:
  - `sha256Hex` (FIPS 180-4 SHA-256)
  - `chachaSealStr` / `chachaOpenVerifyStr` (RFC 8439 ChaCha20-Poly1305 AEAD)
  - `x25519PublicHex` / `x25519SharedHex` (RFC 7748 Curve25519 ECDH)
- `std.net.auth` provides genuine cryptographic RFC 7519 `signJwtHs256` & constant-time `verifyBearerToken`.

## Core Standard Library Modules

| Module | Highlights | Capabilities |
| :--- | :--- | :--- |
| `std.math` | `abs`, `min`, `max`, `clamp`, `sqrt`, `sin`, `cos`, `atan2`, `pow`, `exp`, `log` | Pure (`[]`) |
| `std.core.str` | `strLen`, `strEq`, `strContains`, `strStartsWith`, `parseI64`, `parseF64` | Pure (`[]`) |
| `std.core.env` | Zero-heap `.env` file loading + `envString` / `envInt` | `fs`, `env` |
| `std.time.clock` | `monotonicNs`, `unixMs`, `sleepMs` | `clock` |
| `std.fs.file` | Rotating-slot `readFileStr`, `writeFileStr`, `appendFileStr`, `fileExists`, `fileSize`, `deleteFile` | `fs` |
| `std.sync` | C11 `_Atomic` acquire/release SPSC ring (`ringOpen`, `ringPush`, `ringPop`, `ringLen`) | Pure (`[]`) |
| `std.net.http` / `quic` | Loopback POSIX TCP HTTP (`httpListenLocal`, `httpServeOnce`, `httpGetLocal`) & UDP sockets | `net` |
| `std.data.*` | `redis`, `postgres` (Wire v3 + strict connect), `sqlite` (`SELECT`/`UPDATE`/`DELETE`), `bullmq` | `fs` / `net` |

## Zero-Trust Supply Chain (`Mulk.toml`, `Mulk.lock`, `MulkHub`)

- `allowBuildScripts = false`: build-time arbitrary script execution is banned.
- `mulk new` / `mulk add <pkg>`: verifies SHA-256 checksums, Ed25519 package signatures (`MULK_REGISTRY_DIR`), and CycloneDX 1.6 VEX advisories (`[E0503]`, `[E0504]`), updating `Mulk.lock` deterministically.
- `mulk build --release` emits CycloneDX 1.5 SBOM, 1.6 Multi-BOM, capability audit JSON, and Ed25519 provenance.
