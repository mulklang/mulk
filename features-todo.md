# Mulk Features TODO and Deep Prioritization

Last updated: 2026-12-18  
Source: static audit in `docs.md` §11 plus the current repository state  
Purpose: turn the feature inventory into an execution order focused on the highest-demand production capabilities first.

> Scope note: this is a planning document, not a release certification. “Completed” means implemented in the repository, not automatically production-ready. “Pending” means partial, prototype, preview, or local-only. “Proposed” means missing or roadmap-only. Re-verify all claims with live-service tests before release.

## 0. How To Read This File

### Status labels

- `COMPLETED` — implemented in the current repository; keep and regression-test.
- `PENDING` — real code exists, but important production pieces are missing.
- `PROPOSED` — no working implementation found; needs design and implementation.

### Priority labels

- `P0` — production blocker or trust/security gate. Must be closed before claiming production readiness for that domain.
- `P1` — major production capability. Needed for common real-world deployments and ecosystem growth.
- `P2` — scale, advanced protocol, or platform breadth. Valuable after P0/P1.
- `P3` — research, speculative, or standards work that should not distract from P0/P1.

### Effort scale

- `S` — under 1 week
- `M` — 1–3 weeks
- `L` — 3–8 weeks
- `XL` — more than 8 weeks, or needs multiple people/services

### Execution rule

`P0-01` and `P0-02` are gates. Do not add new “production” integration claims until they are satisfied. Other P0 workstreams can run in parallel once the gates are in place.

## 1. Executive Priority Stack

This is the recommended implementation order. It puts broad industry demand, security/trust, and dependency leverage above interesting but non-blocking features.

| Rank | ID | Workstream | Priority | Industry demand | Trust/risk | Leverage | Effort |
|---:|---|---|---|---:|---:|---:|---|
| 1 | P0-01 | Production-mode integrity, fail-closed behavior, and truth-in-labeling | P0 | 5 | 5 | 5 | M |
| 2 | P0-02 | Live-service conformance harness and local service dev environment | P0 | 5 | 5 | 5 | L |
| 3 | P0-03 | Auth and identity production stack | P0 | 5 | 5 | 5 | XL |
| 4 | P0-04 | PostgreSQL, ORM, migrations, transactions, encryption, and outbox | P0 | 5 | 4 | 5 | XL |
| 5 | P0-05 | Web framework production completeness | P0 | 5 | 4 | 5 | XL |
| 6 | P0-06 | Redis production subset and real queue/job system | P0 | 5 | 4 | 5 | XL |
| 7 | P0-07 | S3/object storage and real DynamoDB/SigV4/cloud credentials | P0 | 5 | 3 | 4 | L/XL |
| 8 | P0-08 | Production observability: OTel traces, metrics, logs, context | P0 | 4 | 3 | 4 | L |
| 9 | P0-09 | Real-time/robotics hardware validation and firmware maturity | P0 | 4 | 4 | 4 | XL |
| 10 | P1-01 | Package registry, dependency solver, publishing, provenance | P1 | 4 | 4 | 4 | L |
| 11 | P1-02 | HTTP client production completeness | P1 | 4 | 3 | 4 | M/L |
| 12 | P1-03 | MongoDB production path | P1 | 3 | 3 | 3 | L |
| 13 | P1-04 | Messaging and IoT: MQTT5, Kafka/Redpanda, NATS, AMQP, SQS/SNS | P1 | 4 | 3 | 4 | XL |
| 14 | P1-05 | VectorDB and search productionization plus external adapters | P1 | 4 | 2 | 3 | L/XL |
| 15 | P1-06 | Email and payments | P1 | 4 | 3 | 3 | L |
| 16 | P1-07 | Real HTTP/2, gRPC, and GraphQL | P1 | 3 | 2 | 3 | L/XL |
| 17 | P1-08 | Service-adapter SDK and official package template | P1 | 3 | 2 | 4 | M |
| 18 | P2-01 | Durable workflow engine and durable actors | P2 | 2 | 2 | 2 | XL |
| 19 | P2-02 | Real HTTP/3 and QUIC via a vetted implementation | P2 | 2 | 2 | 2 | XL |
| 20 | P2-03 | Backend/platform breadth: LLVM, WASM, standalone ELF, firmware, Windows | P2 | 3 | 2 | 3 | XL |
| 21 | P2-04 | Standards: SCITT, RFC 9421, MOQT/MoQ | P2 | 2 | 2 | 2 | L |
| 22 | P2-05 | Additional SaaS, agent, and platform services | P2 | 3 | 2 | 2 | L/XL |
| 23 | P3-01 | Research and speculative features | P3 | 1 | 1 | 1 | TBD |

## 2. Why This Order

The highest-demand production stack in 2026 is not “one impressive demo”; it is a small set of capabilities that every serious deployment needs:

1. **Trustworthy behavior:** live connections must never silently degrade to local simulation; security defaults must fail closed.
2. **Verifiable integrations:** every claimed service adapter needs a real conformance test against a real service.
3. **Identity and access:** JWT validation, sessions, CSRF, OAuth2/OIDC, password hashing, RBAC, and API keys are baseline requirements.
4. **Reliable relational data:** PostgreSQL, transactions, migrations, pooling, encryption, and outbox delivery are the backbone of enterprise applications.
5. **A complete web framework:** streaming requests, multipart, cookies/sessions, static files, compression, middleware, rate limits, TLS WebSocket, and long-lived SSE.
6. **Async work:** a real queue with locks, retries, delayed jobs, dead-letter handling, and recovery.
7. **Cloud storage and credentials:** S3-compatible storage, real SigV4, and real DynamoDB behavior.
8. **Operational visibility:** production OTel traces/metrics/logs and context propagation.
9. **Mulk’s differentiator:** real-time/robotics behavior must be validated on real hardware, not only in host simulation.
10. **Ecosystem:** a trusted registry and dependency solver turn a language into a platform.

HTTP/3, durable actors, SCITT, RFC 9421, MOQT, WebRTC, and similar advanced features are valuable, but they should not delay the production baseline.

## 3. P0 Workstreams

### P0-01 — Production-Mode Integrity, Fail-Closed Behavior, and Truth-in-Labeling

Status: `PENDING` (cross-cutting)  
Priority: P0, rank 1  
Effort: M  
Dependencies: none; this is the first gate.

**Why this is first**

Mulk’s strongest promise is zero-trust, explicit capabilities, and deterministic behavior. Silent fallbacks and simulated “live” integrations directly undermine that promise. This is both a security issue and a credibility issue. It must be fixed before any other integration is marketed as production-ready.

**Current state**

- Redis can silently fall back to local KV when a server is unreachable.
- MongoDB can use local storage when no URI/`memory://` is supplied.
- DynamoDB is local-only simulation; `endpoint` is ignored.
- BullMQ is an in-process queue with Redis key mirroring.
- Kafka/ADBC/MQTT5/PG3 helpers are arithmetic/frame simulations.
- SCITT, RFC 9421, MOQT, durable steps, actors, TLS 1.3 handshake, and HTTP/3 helpers are simulated or in-memory.
- `mulk add` can fall back to unsigned `1.0.0` metadata for arbitrary specs.
- Some docs/comments imply live protocol support that does not exist.

**TODO**

- [ ] Add explicit connection modes: `live`, `local-sim`, `replay`, or equivalent typed modes.
- [ ] Remove silent local fallback in live mode for Redis, PostgreSQL, MongoDB, DynamoDB, and package resolution.
- [ ] Require explicit `memory://`, `local://`, `--dev`, or `local-sim` opt-in for simulations.
- [ ] Default Redis/Mongo TLS peer verification to on; require explicit unsafe flag to disable.
- [ ] Remove or rename simulated APIs so names cannot imply live protocol compliance.
- [ ] Mark experimental/simulated helpers in module docs and generated docs.
- [ ] Gate unsigned registry fallback behind an explicit unsafe/dev flag.
- [ ] Add fail-closed tests: a live URL must error, not fall back, when the service is down.
- [ ] Add a security review checklist for every new integration.
- [ ] Update examples/README claims to match implementation maturity.

**Acceptance criteria**

- A test starts with an unreachable `redis://`, `postgres://`, or `mongodb://` URL and asserts a clear failure, not local fallback.
- `mulk add` fails closed for unverified packages unless the user passes an explicit unsafe flag.
- Every simulated helper is either renamed, namespaced as a simulator, or documented as non-production.
- CI fails if a “live” integration test uses local fallback.

**Evidence**

`std/data/redis_rt.h`, `std/data/nosql_rt.h`, `std/data/bullmq_rt.h`, `std/data/drivers.mlk`, `std/web/web_rt.h`, `std/net/http3_uring_rt.h`, `stage0/cli/src/alpha6.rs`, `docs.md` §11.

---

### P0-02 — Live-Service Conformance Harness and Local Service Dev Environment

Status: `PENDING`  
Priority: P0, rank 2  
Effort: L  
Dependencies: P0-01 for fail-closed semantics.

**Why this is second**

Without a repeatable way to run real services, every integration claim is unverifiable. This harness is the foundation for PostgreSQL, Redis, MongoDB, S3, DynamoDB, MQTT, Kafka, OTel, vector, and auth testing. It also prevents regressions and makes “production-ready” meaningful.

**Current state**

- Tests use `:memory:`, loopback, `local://mongodb`, `local://dynamodb`, and offline Redis fallback.
- CI does not start real PostgreSQL, MongoDB, Redis, Kafka, or cloud services.
- Network TLS checks are env-gated; there is no service compatibility matrix.
- No `mulk dev services` command or documented compose profiles for the full stack.

**TODO**

- [ ] Add `mulk dev services` or documented compose profiles for PostgreSQL, Redis/Valkey, MongoDB, DynamoDB Local/LocalStack, MinIO, Kafka/Redpanda, NATS/RabbitMQ, MQTT, Qdrant, OpenSearch, and OTel Collector.
- [ ] Add health/wait helpers and deterministic startup/shutdown.
- [ ] Add a test framework for live-service suites with env-gated opt-in.
- [ ] Add per-service conformance tests for protocol, auth, TLS, limits, and error paths.
- [ ] Add fault injection: connection refused, timeout, TLS failure, malformed frames, disconnect/reconnect, crash recovery.
- [ ] Add queue/backpressure/pool exhaustion tests.
- [ ] Publish a compatibility matrix with tested service versions.
- [ ] Store protocol captures/replays for offline CI where possible.
- [ ] Add a nightly or label-gated live integration job.
- [ ] Add test artifacts/reports for release evidence.

**Acceptance criteria**

- One command brings up the full local service stack.
- Every live adapter has at least one passing test against a real service.
- CI can run a P0 service matrix on demand and nightly.
- A service outage produces a clear test failure, not a local fallback.
- Release notes can state exactly which service versions were tested.

**Evidence**

`tests/db_orm_test.mlk`, `tests/db_web_test.mlk`, `tests/net_auth_data_test.mlk`, `tests/nosql_vector_db_test.mlk`, `tests/ws_sse_test.mlk`, `.github/workflows/ci.yml`, `scripts/ci-deep.sh`.

---

### P0-03 — Auth and Identity Production Stack

Status: `PENDING` / `PROPOSED`  
Priority: P0, rank 3  
Effort: XL  
Dependencies: P0-01 for secure defaults; P0-02 for OIDC/provider tests.

**Why this is high demand**

Every web, cloud, enterprise, and IoT control plane needs identity. Mulk currently has useful JWT/JWKS primitives, but not a safe application identity stack. The current HS256 bearer path checks only the signature, which is not sufficient for production.

**Current state**

- HS256 signing and constant-time verification exist.
- RS256/ES256 inline JWK and JWKS-by-URL verification exist.
- HS256 bearer verification does not enforce `exp`/`nbf`/`iss`/`aud`.
- Asymmetric verification has partial claim checks; no `nbf`/`iat`/leeway policy.
- JWKS cache has no observed TTL/rotation policy.
- No OAuth2/OIDC authorization-code flow, PKCE, refresh, revocation, or introspection.
- No sessions, secure cookies, CSRF, password hashing, RBAC/ABAC, API keys, TOTP/WebAuthn, SAML/SCIM, mTLS, JWE, EdDSA, or PS256.

**TODO**

- [ ] Define a strict JWT validation profile: algorithm allow-list, required claims, `exp`, `nbf`, `iat`, `iss`, `aud`, leeway, clock skew.
- [ ] Add JWKS cache TTL, rotation, retry, and `kid`-miss reload.
- [ ] Add token revocation/introspection hooks.
- [ ] Implement OAuth2/OIDC authorization-code flow with PKCE, state, and nonce.
- [ ] Add client-credentials and device flows.
- [ ] Add refresh-token lifecycle.
- [ ] Add session storage, secure cookie flags, rotation, and revocation.
- [ ] Add CSRF protection primitives and middleware integration.
- [ ] Add Argon2id password hashing (or vetted bindings).
- [ ] Add RBAC/ABAC policy primitives.
- [ ] Add API key creation, rotation, revocation, and scoping.
- [ ] Add TOTP and WebAuthn/FIDO2.
- [ ] Add mTLS authentication support.
- [ ] Add JWE and EdDSA/PS256.
- [ ] Add SAML/SCIM only after the core stack is stable.
- [ ] Add security tests: expired tokens, wrong audience, alg confusion, key rotation, revoked tokens, CSRF, session fixation.
- [ ] Document that JWT helpers are not a complete identity system.

**Acceptance criteria**

- A production JWT profile rejects missing/expired/wrong-audience/wrong-issuer tokens by default.
- OIDC login works against a real test provider with PKCE/state/nonce.
- Sessions and CSRF are covered by integration tests.
- Password hashing uses a memory-hard algorithm.
- RBAC and API-key scopes are enforced in a reference app.
- Threat model and security review are published.

**Evidence**

`std/net/auth.mlk`, `std/net/jwks_rt.h`, `docs.md` §11.4.

---

### P0-04 — PostgreSQL, ORM, Migrations, Transactions, Encryption, and Outbox

Status: `PENDING`  
Priority: P0, rank 4  
Effort: XL  
Dependencies: P0-01, P0-02.

**Why this is high demand**

PostgreSQL is the default relational database for serious cloud and enterprise applications. Mulk’s current PostgreSQL path is useful for a demo but not for production: prepared statements are stubbed, typed hydration is limited, versioned updates are no-ops, and migrations do not support PostgreSQL.

**Current state**

- Real TCP/TLS startup and SCRAM-SHA-256.
- Simple Query protocol with small fixed caps.
- `mulk_db_prep_query` returns `-1`.
- `mulk_db_update_versioned` returns `expected_rev+1` without SQL.
- `mulk_db_find_val` returns `""`; `mulk_db_count` returns `0`.
- Result hydration is overwritten per query.
- Some helpers are fixed ledger-schema operations rather than general query APIs.
- The legacy SQLite `_mulk_kv` SQL mapping is a narrow parser, not general SQLite SQL.
- pgvector parameters use string interpolation.
- Pool has no health checks/reconnect.
- `dbTransaction` can emit `BEGIN`/`COMMIT` without guaranteed rollback.
- `@encrypted(.aead)` is compile-time taint tracking only; no automatic column encryption/decryption.
- `@outbox` has no relay/worker and has a duplicate-write path.
- `mulk db migrate/rollback` uses the external `sqlite3` CLI and is SQLite-only.
- Arrow helpers are demo structs, not full Arrow C Data Interface.

**TODO**

- [ ] Implement PostgreSQL extended query protocol: Parse/Bind/Describe/Execute.
- [ ] Implement real prepared statements and statement caching.
- [ ] Implement typed result decoding: ints, floats, bool, text, bytea, UUID, timestamps, numeric, JSON/JSONB, arrays, intervals.
- [ ] Implement `RETURNING`, `COPY`, `LISTEN/NOTIFY`, cancellation, and timeouts.
- [ ] Implement transaction/savepoint state tracking with automatic rollback on error.
- [ ] Implement configurable pool with health checks, reconnect, acquisition timeouts, and metrics.
- [ ] Fix `@version` for PostgreSQL with real conditional updates.
- [ ] Lower `@encrypted(.aead)` into automatic column encryption/decryption with key-provider capability and metadata binding.
- [ ] Implement transactional outbox relay with claim/ack, retries, dead-lettering, and idempotent consumers.
- [ ] Remove the duplicate outbox write path.
- [ ] Implement in-process migrations for SQLite and PostgreSQL; remove the external `sqlite3` dependency.
- [ ] Generate PostgreSQL-aware DDL: types, `RETURNING`, partial indexes, concurrent indexes, extensions.
- [ ] Implement pgvector parameter binds instead of string interpolation.
- [ ] Replace or deprecate the legacy `_mulk_kv` SQL mapping; avoid dual SQL semantics.
- [ ] Complete `mulk db pull`/`seed` and schema-drift detection.
- [ ] Implement real Arrow batch hydration/export or remove Arrow claims.
- [ ] Add live PostgreSQL integration tests, fault injection, and migration tests.
- [ ] Add a reference multi-tenant SaaS app with migrations, auth, transactions, encryption, and outbox.

**Acceptance criteria**

- A multi-tenant reference app runs against real PostgreSQL with migrations, transactions, rollback, encrypted columns, versioned updates, and outbox delivery.
- Prepared statements and typed results pass conformance tests.
- Failed transactions never leave partial commits.
- `@version` rejects stale writes against PostgreSQL.
- `@outbox` delivers at least once with retry and dead-letter behavior.
- `mulk db migrate` works without an external `sqlite3` binary.

**Evidence**

`std/data/pg_rt.h`, `std/db/db_rt.h`, `std/db/db.mlk`, `std/db/sqlite_driver_rt.h`, `std/db/pool_rt.h`, `std/db/arrow_rt.h`, `compiler/sema_rt_db.mlk`, `compiler/backends/c_lower.mlk`, `compiler/backends/c_types.mlk`, `stage0/cli/src/db_cli.rs`.

---

### P0-05 — Web Framework Production Completeness

Status: `PENDING`  
Priority: P0, rank 5  
Effort: XL  
Dependencies: P0-01 for secure defaults; P0-03 for auth middleware; P0-02 for conformance/fuzz tests.

**Why this is high demand**

Mulk has a real HTTP/1.1 server, but a production web framework needs much more than routing and security headers. Missing uploads, sessions, CSRF, static files, compression, middleware, rate limits, streaming requests, and long-lived real-time behavior block most real applications.

**Current state**

- Real live HTTP/1.1 server with workers, limits, route matching, CORS deny-by-default, seven security headers, JSON access logs, TLS cert/key support, `/health`, `/ready`.
- Request validation against malformed framing/smuggling.
- Missing: streaming request bodies, multipart, cookies, sessions, CSRF, static files, compression, redirects, middleware, route groups, per-request rate limiting, auth integration, OpenAPI runtime validation.
- WebSocket live path is non-TLS single-message echo.
- SSE live helper sends a snapshot then closes.
- HTTP/2 is partial; HTTP/3/QUIC are simulated.
- SCITT/RFC 9421/MOQT/durable/actors are in-memory helpers.

**TODO**

- [ ] Add streaming request-body APIs with bounded memory/backpressure.
- [ ] Add multipart/form-data parsing and safe file upload limits.
- [ ] Add cookie parsing and secure cookie helpers.
- [ ] Add session storage (memory and pluggable backend) with rotation/revocation.
- [ ] Add CSRF tokens and middleware.
- [ ] Add static file serving with MIME types, range requests, cache headers, and path traversal protection.
- [ ] Add response compression (gzip/br where available).
- [ ] Add redirects and error pages.
- [ ] Add middleware/route-group framework.
- [ ] Add per-request rate limiting and connection limits.
- [ ] Add request timeouts/cancellation and graceful shutdown.
- [ ] Integrate auth/JWT/session middleware.
- [ ] Add runtime OpenAPI request/response validation.
- [ ] Add long-lived WebSocket sessions with TLS, auth, subprotocols, heartbeat, backpressure, and pub/sub.
- [ ] Add long-lived SSE stream registry with heartbeats, per-client queues, reconnect, and Last-Event-ID.
- [ ] Replace the `MULK_SERVE_PROBE` environment-flag probe with a real readiness/HTTP probe.
- [ ] Add fuzz/smuggling/header-limit tests.
- [ ] Add a browser-like fullstack reference test.
- [ ] Either implement or clearly demote SCITT/RFC 9421/MOQT/durable/actor helpers.

**Acceptance criteria**

- A reference app supports login, sessions, CSRF, file upload, static assets, gzip, rate limits, and graceful shutdown.
- WebSocket and SSE stay open, handle reconnects, and pass load/fuzz tests.
- OpenAPI validation rejects invalid requests/responses in runtime tests.
- No simulated protocol helper is presented as production-compliant.

**Evidence**

`std/web/web_rt.h`, `std/web/web.mlk`, `std/web/ws_sse_rt.h`, `std/web/http_multi_rt.h`, `std/net/http_client_rt.h`.

---

### P0-06 — Redis Production Subset and Real Queue/Job System

Status: `PENDING`  
Priority: P0, rank 6  
Effort: XL  
Dependencies: P0-01, P0-02.

**Why this is high demand**

Queues, caching, pub/sub, and rate limits are standard production needs. The current Redis client is useful for a local demo but lacks AUTH/ACL, pub/sub, streams, pipelining, and safe TLS defaults. BullMQ is an in-process simulation, not a distributed queue.

**Current state**

- Real RESP3 TCP for `redis://`, `rediss://`, `valkeys://`, `memory://`.
- PING, set/get/incr/close plus internal list operations.
- 80ms connect/150ms timeouts; 8 connections, 128 KV entries, 16 lists × 64 items × 256B.
- TLS verification off by default.
- Local fallback when unreachable.
- No AUTH/ACL, pub/sub, MULTI, streams, cluster, pipelining.
- BullMQ jobs live in 4 in-process queues; Redis only mirrors keys/lists.
- No distributed fetch/ack, locks, delayed/repeat jobs, stalled recovery, events, or schedulers.

**TODO**

- [ ] Implement AUTH/ACL and TLS verification defaults.
- [ ] Add pub/sub.
- [ ] Add streams and consumer groups.
- [ ] Add pipelining and MULTI/EXEC/Lua.
- [ ] Add reconnect/backoff and error semantics.
- [ ] Add TTL, sorted sets, and expiration.
- [ ] Add cluster/sentinel support or explicitly document single-node scope.
- [ ] Implement a real BullMQ-compatible distributed worker or a clearly named native queue.
- [ ] Add visibility timeouts/locks, retries/backoff, delayed jobs, repeat jobs, stalled recovery, dead-letter, scheduler, and events.
- [ ] Add worker supervision, metrics, and graceful shutdown.
- [ ] Add crash/restart and duplicate-delivery tests.
- [ ] Add interoperability tests with a real BullMQ producer/consumer if compatibility is claimed.

**Acceptance criteria**

- Redis works against a real authenticated TLS server with verification on.
- Pub/sub, streams, and pipelining pass conformance tests.
- A queue survives worker crash/restart without losing or duplicating jobs beyond documented semantics.
- BullMQ compatibility is proven by interop tests, or the API is renamed to avoid false compatibility.

**Evidence**

`std/data/redis_rt.h`, `std/data/bullmq_rt.h`, `std/data/drivers.mlk`, `std/data/data_rt.h`.

---

### P0-07 — S3/Object Storage and Real DynamoDB/SigV4/Cloud Credentials

Status: `PENDING`  
Priority: P0, rank 7  
Effort: L/XL  
Dependencies: P0-01, P0-02.

**Why this is high demand**

Object storage and managed NoSQL are common cloud requirements. Mulk currently has no S3 client, and DynamoDB is a local simulation with a fixed-input SigV4 digest that never sends HTTP. This is a major gap for cloud-native applications.

**Current state**

- No S3/object storage client.
- No multipart uploads, presigned URLs, object checksums, or retries.
- DynamoDB is 8 in-process tables, 128 items, 512B attributes, 32-entry stream ring.
- `endpoint` is stored but ignored.
- `dynamoSignSigV4` computes a fixed digest; no HTTP request.
- No credential provider chain (env/profile/IMDS/roles).
- No pagination, GSI/LSI, transactions, batch operations, TTL, throttling/retry semantics.

**TODO**

- [ ] Implement S3-compatible client with dynamic SigV4.
- [ ] Add multipart upload, presigned URLs, checksums, retries, and pagination.
- [ ] Add MinIO integration tests.
- [ ] Implement real DynamoDB HTTP client with dynamic SigV4.
- [ ] Add credential provider chain: env, profile, instance metadata, role credentials.
- [ ] Add retries/backoff, error mapping, throttling, pagination, `LastEvaluatedKey`.
- [ ] Add GSI/LSI, batch operations, transactions, TTL, and streams.
- [ ] Add DynamoDB Local/LocalStack conformance tests.
- [ ] Add capability policy for cloud service access.
- [ ] Add SQS/SNS only after S3/DynamoDB are stable, or track under P1-04.

**Acceptance criteria**

- S3 upload/download/multipart/presigned URL tests pass against MinIO.
- DynamoDB CRUD/query/scan/conditional writes/pagination pass against DynamoDB Local or LocalStack.
- SigV4 is generated from real method/path/query/headers/body/date/region/credentials.
- Credentials are never logged or leaked.
- Live mode fails closed without credentials/endpoint.

**Evidence**

`std/data/nosql_rt.h`, `std/net/http_client_rt.h`, `docs.md` §11.2.3.

---

### P0-08 — Production Observability: OTel Traces, Metrics, Logs, Context

Status: `PENDING`  
Priority: P0, rank 8  
Effort: L  
Dependencies: P0-01, P0-02; instrumentation hooks from P0-04/P0-05/P0-06.

**Why this is high demand**

Enterprises require observability. Current OTel support is two fixed JSON POST helpers, not an SDK. Without traces/metrics/logs and context propagation, Mulk services are hard to operate and debug in production.

**Current state**

- One fixed span shape with a hardcoded span ID and status OK.
- Three fixed metrics: overruns, HTTP p99, DB pool active.
- OTLP/HTTP JSON only, 2500ms timeout.
- No batching, queue, retry, sampling, logs, trace context, gRPC/protobuf, or instrumentation.

**TODO**

- [ ] Implement an OTel SDK-style API for spans, metrics, logs, attributes, events, and links.
- [ ] Add batched, retried, bounded-queue OTLP export.
- [ ] Add OTLP/HTTP protobuf and optional OTLP/gRPC.
- [ ] Add W3C trace-context propagation.
- [ ] Add instrumentation for HTTP server/client, DB pool/queries, queue/jobs, vector search, and auth.
- [ ] Add sampling and cardinality limits.
- [ ] Add resource attributes and service metadata.
- [ ] Add collector integration tests and overhead benchmarks.
- [ ] Add exporter health/error metrics.

**Acceptance criteria**

- Traces for an HTTP request include DB/queue calls and propagate context across services.
- Metrics include HTTP latency, DB pool, queue depth, and errors.
- Logs are exportable and correlated with traces.
- Collector receives valid OTLP data in integration tests.
- Overhead stays within a documented budget.

**Evidence**

`std/net/otel.mlk`, `std/net/otel_rt.h`, `docs.md` §11.5.

---

### P0-09 — Real-Time/Robotics Hardware Validation and Firmware Maturity

Status: `PENDING`  
Priority: P0, rank 9  
Effort: XL  
Dependencies: hardware access; P0-02 for HIL test harness.

**Why this is high demand for Mulk’s market**

Mulk’s differentiator is deterministic real-time and robotics. Host simulation is not enough to claim production readiness. The compiler and WCET verifier are strong, but firmware, fieldbus, and accelerator behavior need real hardware validation.

**Current state**

- SocketCAN-FD/EtherCAT APIs with host loopback/simulation.
- Firmware linker/startup generation for several boards.
- QEMU boot support.
- `mulk flash` is preview and refuses unlinked images.
- No real-board validation; NPU/GPU execution beyond emitted kernels is not verified.
- `mulk debug`, `mulk sim`, `mulk flash`, `mulk play` are preview.
- Windows support experimental; macOS Intel no prebuilt release.

**TODO**

- [ ] Validate firmware on real boards: STM32U575, STM32F4, RP2350, nRF5340, ESP32-C3, SiFive E, and supported memory maps.
- [ ] Add hardware-in-the-loop tests for control loops, fieldbus, and timing.
- [ ] Validate SocketCAN-FD and EtherCAT against physical hardware.
- [ ] Validate NPU/GPU runtime execution, not only kernel emission.
- [ ] Add WCET measurements on target hardware.
- [ ] Add crash/restart and watchdog tests.
- [ ] Document board support and known limitations.
- [ ] Keep simulation notices visible in logs.
- [ ] Add a hardware compatibility matrix.

**Acceptance criteria**

- At least one supported board runs a real control loop with measured timing.
- Fieldbus tests run on physical CAN/EtherCAT hardware.
- NPU/GPU execution is validated against a real device or clearly marked experimental.
- WCET estimates match measured bounds within documented tolerance.
- Simulation is always visibly labeled.

**Evidence**

`std/robot/canfd_ecat_rt.h`, `std/hal/canbus_rt.h`, `std/tensor`, `stage0` firmware/flash paths, `docs.md` §5.4.

## 4. P1 Workstreams

### P1-01 — Package Registry, Dependency Solver, Publishing, Provenance

Status: `PENDING` / `PROPOSED`  
Priority: P1, rank 10  
Effort: L  
Dependencies: P0-01 fail-closed policy.

**Why**

A language ecosystem needs trustworthy package distribution. The current local registry is useful, but there is no hosted/self-hosted registry, no dependency solver, no semver resolution, no publish workflow, and an unsigned fallback risk.

**TODO**

- [ ] Remove unsigned `1.0.0` fallback from normal operation.
- [ ] Implement a hosted or self-hostable registry service.
- [ ] Implement transitive dependency resolution.
- [ ] Implement semantic-version range solving and conflict resolution.
- [ ] Add publish/upload/yank workflows.
- [ ] Add provenance, attestations, and revocation.
- [ ] Add registry mirroring and air-gapped package bundles.
- [ ] Add package signature policy for transitive dependencies.
- [ ] Add package extraction hardening and resource limits.
- [ ] Add registry conformance tests.

**Acceptance criteria**

- A project can resolve and install transitive dependencies deterministically.
- Signatures and checksums are verified for every package.
- Publishing and yanking work against a test registry.
- Unsigned/unknown packages fail closed by default.
- Air-gapped install works from a signed bundle.

### P1-02 — HTTP Client Production Completeness

Status: `PENDING`  
Priority: P1, rank 11  
Effort: M/L  
Dependencies: P0-01, P0-02.

**TODO**

- [ ] Add connection pooling and keep-alive.
- [ ] Add redirects with policy controls.
- [ ] Add cookie jar.
- [ ] Add proxy support.
- [ ] Add gzip/deflate/br decompression.
- [ ] Add retries/backoff/idempotency policy.
- [ ] Add request streaming and chunked uploads.
- [ ] Add mTLS/client certificates.
- [ ] Add per-request cancellation/deadlines.
- [ ] Add HTTP client metrics/tracing.
- [ ] Add real HTTPS and local test-server conformance tests.
- [ ] Keep HTTP/1.1 as the documented default until HTTP/2 is real.

**Acceptance criteria**

- Client passes redirects, cookies, compression, retries, timeouts, and mTLS tests.
- Connections are reused under load.
- Requests can stream bodies without unbounded memory.
- Failures are explicit and observable.

### P1-03 — MongoDB Production Path

Status: `PENDING`  
Priority: P1, rank 12  
Effort: L  
Dependencies: P0-01, P0-02.

**TODO**

- [ ] Add auth (SCRAM/X.509) and secure TLS defaults.
- [ ] Add SRV discovery and replica-set topology.
- [ ] Add richer query/update operators.
- [ ] Add real index DDL and management.
- [ ] Add cursors, pagination, bulk operations, and retryable writes.
- [ ] Add connection pool health/server selection.
- [ ] Add compression and sessions/transactions where supported.
- [ ] Add MongoDB integration tests with auth/TLS.

**Acceptance criteria**

- Real MongoDB CRUD/query/index/cursor tests pass with auth and TLS.
- SRV and replica-set connections work.
- TLS verification is on by default.
- Pool failover/reconnect is tested.

### P1-04 — Messaging and IoT: MQTT5, Kafka/Redpanda, NATS, AMQP, SQS/SNS

Status: `PENDING`  
Priority: P1, rank 13  
Effort: XL  
Dependencies: P0-02, P0-07 for AWS auth.

**TODO**

- [ ] Implement a real MQTT 5 client: CONNECT/AUTH, publish/subscribe, QoS 0/1/2, retain, sessions, keepalive.
- [ ] Implement Kafka/Redpanda producer/consumer with bounded queues.
- [ ] Implement NATS client.
- [ ] Implement AMQP/RabbitMQ client.
- [ ] Implement SQS/SNS clients using real SigV4.
- [ ] Add broker conformance tests and fault injection.
- [ ] Add backpressure, reconnect, and offset/ack semantics.
- [ ] Remove or rename simulated Kafka/ADBC/MQTT/PG3 drivers.

**Acceptance criteria**

- Each protocol passes interoperability tests with a real broker.
- Reconnect and at-least-once/at-most-once semantics are documented and tested.
- Backpressure prevents unbounded memory.
- No simulated driver is exposed as a live client.

### P1-05 — VectorDB and Search Productionization Plus External Adapters

Status: `PENDING`  
Priority: P1, rank 14  
Effort: L/XL  
Dependencies: P0-02; P0-04 for pgvector.

**TODO**

- [ ] Add crash-safe vector persistence: atomic snapshots, checksums, locking, recovery.
- [ ] Validate HNSW recall/latency and improve pruning.
- [ ] Implement true Int8 quantized storage/search or remove the claim.
- [ ] Add structured metadata filters.
- [ ] Add concurrency/thread-safety tests.
- [ ] Add benchmark gates for recall, latency, and memory.
- [ ] Add Qdrant HTTP client.
- [ ] Add pgvector production adapter.
- [ ] Add Elasticsearch/OpenSearch/Meilisearch adapters.
- [ ] Replace the web-search libcurl `dlopen` dependency with the native HTTP/TLS client.
- [ ] Add persistent/incremental local search indexing.
- [ ] Decide embedded vector/search scope versus external service adapters.

**Acceptance criteria**

- Vector index survives crash/restart without corruption.
- Recall/latency benchmarks pass documented thresholds.
- Concurrent reads/writes are safe.
- Qdrant/pgvector/OpenSearch tests pass against real services.
- Search indexing persists and updates incrementally.

### P1-06 — Email and Payments

Status: `PROPOSED`  
Priority: P1, rank 15  
Effort: L  
Dependencies: P0-02.

**TODO**

- [ ] Add minimal SMTP client.
- [ ] Add provider adapters: SES, Resend, SendGrid.
- [ ] Add templates, escaping, bounce handling, and webhook verification.
- [ ] Add Stripe client.
- [ ] Add PayPal or secondary payment adapter.
- [ ] Add webhook signature verification.
- [ ] Add idempotency keys and retry-safe requests.
- [ ] Add refund/status flows.
- [ ] Keep raw card data out of Mulk; document PCI boundaries.

**Acceptance criteria**

- Email sends through a test SMTP/provider with verified webhooks.
- Payment webhooks reject invalid signatures.
- Duplicate requests are idempotent.
- No card data is stored by Mulk examples.

### P1-07 — Real HTTP/2, gRPC, and GraphQL

Status: `PENDING` / `PROPOSED`  
Priority: P1, rank 16  
Effort: L/XL  
Dependencies: P0-05; real HTTP/2 before gRPC.

**TODO**

- [ ] Implement a real HTTP/2 client/server or clearly mark experimental.
- [ ] Add h2spec/conformance tests.
- [ ] Add multiplexing, flow control, HPACK tables, CONTINUATION, GOAWAY/RST_STREAM.
- [ ] Implement gRPC over HTTP/2 with protobuf.
- [ ] Add GraphQL parser/server/client or a documented adapter.
- [ ] Add streaming RPC tests.
- [ ] Add load/backpressure tests.

**Acceptance criteria**

- HTTP/2 passes h2spec or documented equivalent.
- gRPC unary and streaming calls work against a real server.
- GraphQL queries/mutations validate and execute.
- HTTP/1.1 remains stable.

### P1-08 — Service-Adapter SDK and Official Package Template

Status: `PROPOSED`  
Priority: P1, rank 17  
Effort: M  
Dependencies: P0-01/P0-02.

**TODO**

- [ ] Define the adapter contract: connect/ping/query/close, health, retries, timeouts, metrics.
- [ ] Define capability manifests for network/fs/env/secrets.
- [ ] Provide a package template.
- [ ] Provide a conformance test kit.
- [ ] Provide compatibility-matrix metadata.
- [ ] Publish official examples for SQL, queue, object storage, auth, and observability.

**Acceptance criteria**

- A new adapter can be created from the template and pass the shared test kit.
- Capabilities and failure modes are explicit.
- Adapters report health/metrics consistently.

## 5. P2 and P3 Workstreams

### P2-01 — Durable Workflow Engine and Durable Actors

Status: `PROPOSED`  
Priority: P2, rank 18  
Effort: XL  
Dependencies: P0-04, P0-06.

- [ ] Persistent journal with crash recovery.
- [ ] Idempotency keys, retries, timers, and compensation.
- [ ] Workflow versioning.
- [ ] Durable actor mailboxes, supervision, and recovery.
- [ ] Distributed execution and exactly/at-least-once semantics documentation.
- [ ] Replace static in-memory durable-step/actor helpers or label them as demos.

### P2-02 — Real HTTP/3 and QUIC via a Vetted Implementation

Status: `PROPOSED`  
Priority: P2, rank 19  
Effort: XL  
Dependencies: P1-07 or a separate QUIC integration.

- [ ] Do not hand-roll QUIC; integrate a vetted implementation.
- [ ] Add QUIC transport, TLS, streams, flow control, congestion control.
- [ ] Add HTTP/3 client/server and Alt-Svc.
- [ ] Add interop tests.
- [ ] Keep `udp*` helpers clearly separate from QUIC.
- [ ] Remove or rename simulated HTTP/3 dispatch and the simulated TLS 1.3 handshake helper.

### P2-03 — Backend and Platform Breadth

Status: `PENDING`  
Priority: P2, rank 20  
Effort: XL.

- [ ] Full LLVM backend coverage; eliminate silent zero/drop behavior.
- [ ] Full wasm32-wasip3 coverage.
- [ ] Full standalone ELF coverage.
- [ ] Real NPU/GPU runtime validation.
- [ ] Firmware support on more boards and real hardware.
- [ ] Windows production support.
- [ ] macOS Intel prebuilt release.
- [ ] More target WCET calibration tables.
- [ ] Formal compliance evidence for ISO 26262/IEC 61508/DO-178C patterns.

### P2-04 — Standards: SCITT, RFC 9421, MOQT/MoQ

Status: `PENDING` / `PROPOSED`  
Priority: P2, rank 21  
Effort: L.

- [ ] Implement real SCITT/COSE transparency receipts or rename the helper.
- [ ] Implement real RFC 9421 HTTP Message Signatures or rename the helper.
- [ ] Implement MoQ transport or rename the MOQT helper.
- [ ] Add interoperability tests.
- [ ] Keep demos clearly separated from standards-compliant APIs.

### P2-05 — Additional SaaS, Agent, and Platform Services

Status: `PROPOSED`  
Priority: P2, rank 22  
Effort: L/XL.

- [ ] Feature flags/configuration service.
- [ ] Secrets manager/Vault integration.
- [ ] CDN/cache integration.
- [ ] Image/video processing.
- [ ] Push notifications.
- [ ] WebRTC.
- [ ] Service discovery and health orchestration.
- [ ] Multi-cloud storage adapters: GCS, Azure Blob.
- [ ] Full search crawler/scheduler if Mulk wants a search product.
- [ ] Full MCP policy/auth gateway beyond the fixed stdio tools.
- [ ] Full A2A protocol implementation beyond the static agent-card projection.
- [ ] Real agent tool dispatch/transport to replace the placeholder arithmetic implementation.

### P3-01 — Research and Speculative Features

Status: `PROPOSED`  
Priority: P3, rank 23  
Effort: TBD.

- [ ] Advanced AI-agent federation.
- [ ] Real-time collaboration.
- [ ] Full GraphQL federation.
- [ ] Formal certification programs.
- [ ] Experimental hardware targets.
- [ ] Other ideas only after P0/P1/P2 are stable.

## 6. Completed Baseline — Do Not Rebuild

These features are implemented and should be protected by regression tests. “Completed” still does not mean every production edge case is covered.

### Language and type system

- [x] Frozen 29-keyword language surface
- [x] Modules and imports, including grouped imports
- [x] Functions, tasks, records, enums, and tests
- [x] Deterministic ownership: read, edit, take
- [x] No garbage collector and explicit memory policies: noHeap, arena, heap
- [x] Explicit capability security and attenuation
- [x] Secret taint tracking, constant-time ctSelect, declassify, zeroization
- [x] ChaCha20/XChaCha20-Poly1305 and HKDF-SHA256
- [x] SHA-256, X25519, Ed25519
- [x] FIPS 202/203/204: ML-KEM-768 and ML-DSA-65
- [x] SI units and dimensional checking
- [x] Spatial coordinate frames and transform checks
- [x] Checked arithmetic, wrapping/saturating/checked variants, overflow traps
- [x] Literal range checks and bounds checks
- [x] Optionals, optional chaining, and null-coalescing
- [x] Generics, traits, impls, where bounds, and monomorphization
- [x] Typed errors with throws(E), or fail, and Result<T, E>
- [x] always/onFail cleanup and Own<T>
- [x] List, Map, Set, Text/TextBuf, and Bytes
- [x] Capturing callbacks and closures
- [x] Exhaustive enum matching
- [x] Bounded for loops and general while loops
- [x] StaticArena<N> and static bounds checking
- [x] requires/ensures contracts
- [x] Hard real-time verifier and WCET checks
- [x] Structured concurrency: parallel, race, supervise, within
- [x] SPSC channels, Atomic<T>, Lock<T>, ReadWrite<T>
- [x] latest ... or fallback dataflow
- [x] Fixed-shape tensors and tensor operations
- [x] mulk.schema validation and JSON Schema generation
- [x] Linear-time validators and secret redaction
- [x] Native test blocks and assertions
- [x] Nested comments and UTF-8 identifiers

### Compiler and toolchain

- [x] Stage-0 Rust compiler
- [x] Stage-2 pure-Mulk self-hosted compiler
- [x] Triple-stage bootstrap convergence
- [x] C23 backend covering the full language
- [x] Structured diagnostics and JSON diagnostics
- [x] Canonical formatter
- [x] Linter
- [x] Doc-comment checks and example tests
- [x] Bindgen for C, Python, and TypeScript
- [x] Debug builds and .mlk line mapping
- [x] DAP debug server
- [x] Profiling and benchmark harness
- [x] SIL/HIL simulation command
- [x] Self-host verification command
- [x] Quantization command
- [x] MLIR, PTX, and SPIR-V emission
- [x] LLVM IR emission
- [x] Native object emission
- [x] Standalone ELF64 emission
- [x] wasm32-wasip3 subset
- [x] Firmware linker/startup generation in dry-run mode
- [x] C FFI with ffi capability and WCET annotations
- [x] MCP stdio JSON-RPC server
- [x] VS Code/Cursor extension and tree-sitter grammar
- [x] LSP support
- [x] Docker/compose/systemd generation
- [x] Core CLI commands and local install/uninstall
- [x] macOS arm64, Linux x86_64, and Linux arm64 releases

### Security and supply chain

- [x] Ed25519 release signing and verification
- [x] Mulk.toml and Mulk.lock
- [x] SHA-256 integrity checks
- [x] Capability policy checks
- [x] Build-script blocking and signed-package policy checks
- [x] CycloneDX SBOM, CBOM, ML-BOM, and HBOM
- [x] Provenance metadata
- [x] Air-gapped bundle generation
- [x] Capability audit reports
- [x] Secret-safe debugger evaluation
- [x] Canonical std.*/mulk.* namespace enforcement

### Data

- [x] Embedded SQLite through libsqlite3
- [x] Prepared statements, binds, transactions, savepoints, FK, CHECK
- [x] In-memory and on-disk SQLite
- [x] Compile-time ORM checks
- [x] Fluent ORM and tenant filtering
- [x] Parameterized SQL lowering
- [x] Schema diff and DB01/DB02 guardrails
- [x] SQLite migration checksums
- [x] MUID-256, UUIDv7, phantom types, masking
- [x] JSON/JSONC/NDJSON/TOML/YAML/CSV/TSV/XML/INI codecs
- [x] MessagePack, CBOR, Protobuf framing, FlatBuffers-style codecs
- [x] Safetensors helpers
- [x] Arrow IPC-style export helpers
- [x] Local KV/list fallback API

### Web and networking

- [x] HTTP/1.1 client
- [x] HTTPS with TLS 1.3 minimum
- [x] OpenSSL dlopen and SecureTransport fallback
- [x] Certificate verification, CA pinning, insecure override
- [x] Chunked decoding and response limits
- [x] Streaming/SSE client helper
- [x] Live HTTP/1.1 server
- [x] Routing and path patterns
- [x] Request validation and smuggling defenses
- [x] CORS deny-by-default
- [x] Seven security headers
- [x] JSON access logs
- [x] TLS server via cert/key
- [x] /health and /ready
- [x] RFC 6455 WebSocket codecs
- [x] WebSocket masking/close/ping/pong
- [x] Loopback WebSocket channels
- [x] SSE formatting and Last-Event-ID replay
- [x] POSIX TCP/TLS sockets
- [x] Reactor: kqueue, epoll, IOCP, poll
- [x] io_uring ABI polling path
- [x] HTTP/2 frame/header/h2c helpers
- [x] HTTP/3 QPACK/header helpers
- [x] Alt-Svc emission
- [x] Protocol negotiation registry
- [x] Static OpenAPI/MCP/A2A projections
- [x] Serve command environment wiring

### Observability and tooling

- [x] OTLP/HTTP JSON span helper
- [x] OTLP/HTTP JSON metric helper
- [x] Local BM25 search prototype
- [x] Robots matching
- [x] HTML extraction helpers
- [x] .env loading
- [x] Filesystem helpers
- [x] Monotonic clock
- [x] Process supervision
- [x] Docker/CI workflows
- [x] Guarantee Rover proofs
- [x] C-versus-LLVM differential tests
- [x] ASan/UBSan paths
- [x] Multi-platform release workflow

## 7. Dependency and Sequencing Map

- `P0-01` must land before any live integration can be called production-ready.
- `P0-02` should run in parallel with `P0-01`; it provides the proof.
- `P0-03` depends on `P0-01`/`P0-02` for secure defaults and provider tests.
- `P0-04` depends on `P0-01`/`P0-02`; it unlocks most enterprise use cases.
- `P0-05` depends on `P0-03` for auth middleware and `P0-02` for fuzz/conformance.
- `P0-06` depends on `P0-01`/`P0-02`.
- `P0-07` depends on `P0-01`/`P0-02`.
- `P0-08` depends on `P0-02`; instrumentation hooks come from `P0-04`/`P0-05`/`P0-06`.
- `P0-09` depends on hardware access and `P0-02` for HIL harness.
- `P1-01` depends on `P0-01` fail-closed policy.
- `P1-02` depends on `P0-01`/`P0-02`.
- `P1-03` depends on `P0-01`/`P0-02`.
- `P1-04` depends on `P0-02`; AWS pieces depend on `P0-07`.
- `P1-05` depends on `P0-02`; pgvector depends on `P0-04`.
- `P1-06` depends on `P0-02`.
- `P1-07` depends on `P0-05`; gRPC depends on real HTTP/2.
- `P1-08` depends on `P0-01`/`P0-02`.
- `P2-01` depends on `P0-04`/`P0-06`.
- `P2-02` should use a vetted QUIC implementation.
- `P2-03` can run as a parallel platform track.
- `P2-04`/`P2-05`/`P3-01` are deferred until P0/P1 are stable.

## 8. Milestones

### M0 — Foundation and Trust (0–2 months)

- P0-01 fail-closed modes and truth-in-labeling
- P0-02 service harness and conformance baseline
- Security defaults and registry fail-closed

Exit criteria: no silent fallbacks; real-service test harness exists; docs/API labels match reality.

### M1 — Production Core (2–6 months)

- P0-03 auth/identity
- P0-04 PostgreSQL/ORM/migrations/outbox
- P0-05 web framework completeness
- P0-06 Redis/queue
- P0-07 S3/DynamoDB
- P0-08 OTel
- P0-09 real-time hardware validation

Exit criteria: a production-like multi-tenant app, queue worker, object storage, observability, and one real robotics target pass conformance tests.

### M2 — Ecosystem and Scale (6–12 months)

- P1-01 registry
- P1-02 HTTP client
- P1-03 MongoDB
- P1-04 messaging/IoT
- P1-05 vector/search
- P1-06 email/payments
- P1-07 HTTP/2/gRPC/GraphQL
- P1-08 adapter SDK

Exit criteria: common cloud/IoT/SaaS integrations work against real services; package ecosystem is trusted and deterministic.

### M3 — Advanced and Standards (12+ months)

- P2-01 durable workflows/actors
- P2-02 HTTP/3/QUIC
- P2-03 backend/platform breadth
- P2-04 standards
- P2-05 additional SaaS, agent, and platform services
- P3-01 research

Exit criteria: advanced protocols/standards have interop tests; no experimental feature is marketed as production-ready.

## 9. Global Definition of Done

Every P0/P1 integration item is done only when:

- [ ] It works against a real service in live mode.
- [ ] Live mode fails closed when the service is unavailable.
- [ ] Auth/TLS/credential handling is secure by default.
- [ ] Limits, timeouts, retries, and backpressure are documented and tested.
- [ ] Metrics/traces/logs are emitted.
- [ ] Integration and fault-injection tests pass in CI.
- [ ] The public API and docs carry the correct maturity label.
- [ ] No simulated helper is presented as a standards-compliant or production protocol implementation.
- [ ] A compatibility matrix entry lists the tested service/version.
- [ ] Security review is complete for credential/secret handling.
- [ ] Examples use the live path or explicitly opt into local simulation.

## 10. Risks To Avoid

- Silent fallback hiding production outages.
- Calling a simulation a driver.
- Claiming BullMQ/DynamoDB/Kafka/HTTP2/HTTP3/SCITT/RFC 9421/MOQT compatibility without interop tests.
- Building advanced protocols before auth, sessions, PostgreSQL, and queue correctness.
- Adding integrations without live-service tests.
- Expanding the surface area faster than the conformance matrix.
- Letting “completed” in docs mean “production-certified.”
- Shipping default-off TLS verification or unsigned package fallback.
- Treating a local demo app as an end-to-end production proof.

## 11. Review Questions

- Which P0 workstreams are staffed first: auth, PostgreSQL, web, queue, or hardware?
- Is Mulk’s 1.0 market primarily robotics/edge or cloud/web? The answer changes P0-09 versus P0-03/P0-04 ordering.
- Should Mulk build its own queue or be strictly BullMQ-compatible?
- Should Mulk build a hosted registry or only a self-hosted one?
- Is HTTP/2 required for 1.0, or can HTTP/1.1 be the documented production server while HTTP/2 remains experimental?
- Is HTTP/3/QUIC a product requirement or a research track?
- Which hardware boards are mandatory for 1.0?
- Which cloud providers are mandatory: AWS only, or AWS/GCP/Azure?
- Is SAML/SCIM required for enterprise 1.0, or can OIDC cover the first release?
- Should vector/search be embedded-first or adapter-first?
