---
name: mulk-l4-enterprise
level: L4 (Mulk Enterprise Architect)
owner: Mulk Docs & Course
---

# SKILLS — L4: Enterprise Zero-Trust, Multi-Tenant ORM, Web & Release Supply Chain

Use this guide for multi-tenant `mulk.db` schemas, HTTP/WebSocket security (`mulk.web`), cross-target builds, and signed `--release` supply chains ([L4-01](../labs/L4-01-tenant-isolation/starter.mlk.lab), [L4-02](../labs/L4-02-supply-chain-policy/lab.directives)).

## Core L4 Rules

1. **Multi-Tenant ORM (`mulk.db`, `E0601`–`E0605`, `DB01`–`DB02`):**
   - Always scope `@tenantScoped` queries with `.scoped(to: org)` (`E0602`) and enforce least-privilege table access with `db.only(tables: [...])` / `dbReadOnly` (`E0603`).
   - Never interpolate raw SQL strings or unvalidated identifiers — use prepared `dbPrepare` / `dbBind*` or sanitized savepoints (`E0601`).
   - Eager-load relations with `.join(...)` (`E0605`), and keep `@encrypted(.aead)` columns sealed until authorized boundaries (`E0510`).
   - Ensure safe migrations (`NOT NULL` with `DEFAULT`, concurrent indexes) via `mulk db verify`.
2. **Zero-Trust Web & NoSQL/Vector Services (`mulk.web`, `E0701`–`E0702`):**
   - Reject HTTP smuggling (`obs-fold`, duplicate/invalid `Content-Length`, whitespace before `:`).
   - Keep deny-all CORS by default unless explicit trusted origins are registered; enforce `@idempotent` on 0-RTT mutating routes (`E0702`).
   - JSON-escape dynamic route paths, WebSocket echoes, and vector IDs before serializing JSON responses.
3. **Supply-Chain & Signed Release Policy (`E0502`–`E0504`):**
   - Keep `allowBuildScripts = false` and `requireSignedPackages = true` in `Mulk.toml`.
   - Never widen a dependency's `allow = [...]` to resolve an advisory; upgrade the dependency cleanly and update `Mulk.lock` via `mulk approve --lock`.
   - Ship with `mulk build --release --sign-key=...` and verify deliverables using `mulk verify <bin> --pub-key=...` and `mulk audit --diag=json`.
4. **Cross-Target Builds (`--target=`, `--linker=`, `--sysroot=`):**
   - Cross-link Darwin arch targets natively via `mulk build --target=x86_64-macos` (or `--target=aarch64-macos`), or supply `--linker=<tool> --sysroot=<dir>` / `-o <name>.o` for Linux targets.
   - `--emit-llvm`, `wasm32-wasip3` and `--emit-standalone-elf` refuse unsupported code with `E0801`. Never combine them with `--compiler=stage2` (`P0-28`, [docs.md §5.2a](../../docs.md#52a-backend-support-read-before-shipping-a-non-c-build)).
5. **Post-Quantum Crypto (`std.crypto.pq`):**
   - Handle the `throws(str)` result of key generation, `Encaps`, `Decaps` and `Sign`; never replace a failure with an empty key ([docs.md §5.4a](../../docs.md#54a-post-quantum-keys-and-signatures-stdcryptopq)).
6. **Security Gateways and Sidecars:**
   - Fail closed: allow only an explicit `ALLOW`. Treat a missing verdict, a parse error, a timeout or a bare `200` as a block.
   - Test the running server with real attack requests, not only the detector functions.
   - Never reuse an AEAD nonce, and reset per-request arenas for every request.
   - Treat a missing `Authorization` header as unauthenticated, and decode JSON and URLs before you match on them.

## Minimal Reference Program

```mlk
module course.l4_skill_ref

import mulk.web.{webValidateHttp1, webCorsCheckOrigin}
import hal.{console}

task main
    allow: [console]
{
    let framing = webValidateHttp1("GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
    let cors = webCorsCheckOrigin("https://evil.example")
    send framing to console
    send cors to console
}
```
