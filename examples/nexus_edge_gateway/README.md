# Nexus Edge Gateway (`examples/nexus_edge_gateway`)

End-to-end production Mulk (`edition = "2027"`) reference system combining zero-heap real-time physics, post-quantum cryptography (`FIPS 202 / 203 ML-KEM-768 / 204 ML-DSA-65`), ChaCha20-Poly1305 AEAD, multi-core SPSC + `parallel` workers, compile-time checked `Tensor` + VectorDB scoring, SQLite WAL ORM persistence (`SAVEPOINT`, `@tenantScoped`), and a fail-closed live HTTP API (`mulk serve`).

## Layout

- `Mulk.toml` & `Mulk.lock` — Edition `2027` manifest with zero-trust `[security]` policy (`allowBuildScripts = false`, `requireSignedPackages = true`).
- `src/core/telemetry.mlk` — Zero-heap SI units (`TempC`, `DeltaC`, `Radians`, `NewtonMeters`), spatial frame transforms (`LidarFrame` → `BodyFrame`), `requires`/`ensures` contracts, bounded arrays, and exhaustive `AlertState`.
- `src/security/crypto_gate.mlk` — Live `ML-KEM-768` + `ML-DSA-65` + ChaCha20-Poly1305 `Sealed<T>` + `Muid<T>` + HS256 JWT + `mulk.schema` validation + SSRF target guard.
- `src/engine/anomaly_pipeline.mlk` — Lock-free C11 SPSC ring (`std.sync`), `Channel`, `parallel` worker pool inside `within: 5000.ms`, `Tensor<[2, 4], f16>` `matmul`, `INT8`/`BF16`/Safetensors scoring, and cosine VectorDB lookup.
- `src/storage/wal_ledger.mlk` — Tenant-scoped SQLite WAL ORM (`@tenantScoped`, `@key`, `@version`, `SAVEPOINT`), Arrow IPC export/verify, MessagePack, and `MZCF` binary frames.
- `src/main.mlk` — Self-test & high-throughput pipeline entrypoint (`task main`) plus live HTTP routes (`GET /healthz`, `GET /v1/stats`, `POST /v1/telemetry/ingest`, `POST /v1/anomaly/score`) guarded by `task init`.
- `tests/e2e_test.mlk` — Native verification tests (`mulk test`).
- `verify.sh` — Full E2E runner: check, fmt, strict lint, docstring check, Stage-0 & Stage-2 tests, `--release` run, ASan+UBSan native check, live HTTP server probes (`200` / `400` / `401` / `403`), and OpenAPI/MCP projection checks.

## Quick Commands

```bash
mulk test examples/nexus_edge_gateway
mulk run --release examples/nexus_edge_gateway/src/main.mlk
bash examples/nexus_edge_gateway/verify.sh
```
