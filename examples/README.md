# Mulk Examples (Checked `.mlk` Files: Step-by-Step Curriculum, Domain Guides, Showcases & Multi-Module Projects)

Run every example individually, follow the 4-stage curriculum, inspect domain blueprints, or verify the entire suite (`mulk 0.1.0-alpha.6`, Edition `2027` preview):

```bash
mulk test examples/01_basics
mulk ci --diag=json examples
mulk run examples/first_loop.mlk
bash examples/guarantee_rover/verify.sh
```

---

## Step-by-Step Curriculum (Basic -> Intermediate -> Advanced -> Enterprise)

New to Mulk? Work through these four stages in order—every lesson includes both a runnable `task main` (`mulk run <file>`) and a native `test "..."` block (`mulk test <file>`).

### Stage 1: Basics ([01_basics/](01_basics/)) — Core Syntax & Purity

| Lesson | Concepts Taught | Command |
| :--- | :--- | :--- |
| [01_basics/01_hello_and_variables.mlk](01_basics/01_hello_and_variables.mlk) | `module`, `import hal.{console}`, `let` vs `var`, primitives, `send ... to console` | `mulk run examples/01_basics/01_hello_and_variables.mlk` |
| [01_basics/02_functions_and_purity.mlk](01_basics/02_functions_and_purity.mlk) | Pure-by-default `func` (`allow: []`) vs capability-bearing `task` | `mulk run examples/01_basics/02_functions_and_purity.mlk` |
| [01_basics/03_control_flow_and_loops.mlk](01_basics/03_control_flow_and_loops.mlk) | `if`/`else`, bounded `for i in 0..<N`, `while`/`break`/`continue`, `saturatingAdd` | `mulk run examples/01_basics/03_control_flow_and_loops.mlk` |
| [01_basics/04_records_and_methods.mlk](01_basics/04_records_and_methods.mlk) | `record` types, field access, `impl` methods on `read self` | `mulk run examples/01_basics/04_records_and_methods.mlk` |
| [01_basics/05_enums_optionals_and_match.mlk](01_basics/05_enums_optionals_and_match.mlk) | Unit & payload `enum`, exhaustive `match`, `T?`, `if let`, `latest ... or` | `mulk run examples/01_basics/05_enums_optionals_and_match.mlk` |

### Stage 2: Intermediate ([02_intermediate/](02_intermediate/)) — Ownership, Contracts, Units & Crypto

| Lesson | Concepts Taught | Command |
| :--- | :--- | :--- |
| [02_intermediate/01_ownership_read_edit_take.mlk](02_intermediate/01_ownership_read_edit_take.mlk) | Zero-lifetime-sigil ownership: shared `read`, mutable `edit`, move `take` (`[E0301]`) | `mulk run examples/02_intermediate/01_ownership_read_edit_take.mlk` |
| [02_intermediate/02_contracts_and_bounds.mlk](02_intermediate/02_contracts_and_bounds.mlk) | Deductive `requires:`/`ensures:`, bounded fixed arrays (`[E0316]`), `throws`/`or fail`/`??` | `mulk run examples/02_intermediate/02_contracts_and_bounds.mlk` |
| [02_intermediate/03_si_units_and_frames.mlk](02_intermediate/03_si_units_and_frames.mlk) | Compile-time SI unit physics (`[E0310]`) & `LidarFrame` -> `BodyFrame` transforms (`[E0313]`) | `mulk run examples/02_intermediate/03_si_units_and_frames.mlk` |
| [02_intermediate/04_generics_and_traits.mlk](02_intermediate/04_generics_and_traits.mlk) | Polymorphic generics `<T>` (zero turbofish) & `trait` / `impl Trait for Record` | `mulk run examples/02_intermediate/04_generics_and_traits.mlk` |
| [02_intermediate/05_secrets_and_aead.mlk](02_intermediate/05_secrets_and_aead.mlk) | `secret` taint (`[E0510]`), branchless `ctSelectU64`, `encrypt`/`decrypt`, SHA-256, `declassify` | `mulk run examples/02_intermediate/05_secrets_and_aead.mlk` |

### Stage 3: Advanced ([03_advanced/](03_advanced/)) — Real-Time WCET, Concurrency, Tensors & Schemas

| Lesson | Concepts Taught | Command |
| :--- | :--- | :--- |
| [03_advanced/01_realtime_control_wcet.mlk](03_advanced/01_realtime_control_wcet.mlk) | `every: 500.us`, `memory: noHeap`, `StaticArena<N>`, bounded PD control (`[E0401]`–`[E0407]`) | `mulk run examples/03_advanced/01_realtime_control_wcet.mlk` |
| [03_advanced/02_channels_and_concurrency.mlk](03_advanced/02_channels_and_concurrency.mlk) | Wait-free `Channel`, C11 atomic SPSC `std.sync` ring, `parallel`/`race`, `within: 50.ms` | `mulk run examples/03_advanced/02_channels_and_concurrency.mlk` |
| [03_advanced/03_tensors_and_edge_ai.mlk](03_advanced/03_tensors_and_edge_ai.mlk) | Shape-checked `Tensor<[R, C], f16>` `matmul` (`[E0312]`), `StaticArena`, `on: npu0` fallback | `mulk run examples/03_advanced/03_tensors_and_edge_ai.mlk` |
| [03_advanced/04_zero_heap_schemas.mlk](03_advanced/04_zero_heap_schemas.mlk) | Zero-heap `mulk.schema` validation, `ensure`, `toJsonSchema`, `[REDACTED]` errors | `mulk run examples/03_advanced/04_zero_heap_schemas.mlk` |

### Stage 4: Enterprise ([04_enterprise/](04_enterprise/)) — End-to-End Production Architectures

| Lesson | Concepts Taught | Command |
| :--- | :--- | :--- |
| [04_enterprise/01_zero_trust_api_gateway.mlk](04_enterprise/01_zero_trust_api_gateway.mlk) | `.env` config, strict JSON validation, HS256 JWT, blinded `Muid<T>`, AEAD sealing | `mulk run examples/04_enterprise/01_zero_trust_api_gateway.mlk` |
| [04_enterprise/02_multi_tenant_orm_service.mlk](04_enterprise/02_multi_tenant_orm_service.mlk) | `@tenantScoped`, `db.only(tables: [...])`, FK `RESTRICT`, `SAVEPOINT`, `@outbox`, `@encrypted(.aead)` | `mulk run examples/04_enterprise/02_multi_tenant_orm_service.mlk` |
| [04_enterprise/03_fleet_robotics_pipeline.mlk](04_enterprise/03_fleet_robotics_pipeline.mlk) | 2 kHz `noHeap` actuator + NPU + AEAD radio paired with SQLite WAL + `@outbox` + TOML/JSON | `mulk run examples/04_enterprise/03_fleet_robotics_pipeline.mlk` |

### Domain Blueprints ([05_domains/](05_domains/)) — Dedicated Platform & Protocol Guides

| Domain | Blueprint | Covered Stack & APIs |
| :--- | :--- | :--- |
| **Mulk Web Framework** | [05_domains/01_mulk_web_framework.mlk](05_domains/01_mulk_web_framework.mlk) | `mulk.web` `route` / `durable endpoint`, anti-smuggling HTTP/1.1, HPACK HTTP/2, CORS, RFC 6455 WS, SSE replay, SCITT & ALPN |
| **Databases** | [05_domains/02_databases_sql_nosql_vector.mlk](05_domains/02_databases_sql_nosql_vector.mlk) | `mulk.db` SQLite ORM (`SAVEPOINT`), PostgreSQL Wire v3 (`std.data.postgres`), MongoDB `OP_MSG` (`std.data.mongo`), `std.db.vector` |
| **Queues / BullMQ** | [05_domains/03_queues_bullmq_and_streams.mlk](05_domains/03_queues_bullmq_and_streams.mlk) | Redis/Valkey RESP3 (`std.data.redis`), `std.data.bullmq` priority queue & retry/DLQ, Kafka/ADBC/PG3 streams, `@outbox` |
| **IoT & Edge Telemetry** | [05_domains/04_iot_mqtt_quic_edge.mlk](05_domains/04_iot_mqtt_quic_edge.mlk) | MQTT 5 publish, POSIX UDP/QUIC transport (`std.net.quic`), `mulk.schema` validation & ChaCha20-Poly1305 `Sealed<T>` radio |
| **AI & Agents** | [05_domains/05_ai_npu_rag_and_agents.mlk](05_domains/05_ai_npu_rag_and_agents.mlk) | `Tensor<[R,C], f16>`, BF16/INT8/INT4 (`std.tensor`), Safetensors & Arrow IPC (`std.fmt.columnar`), VectorDB RAG, `std.net.agent` |
| **Infra & Runtime** | [05_domains/06_infra_reactor_supervisor_env.mlk](05_domains/06_infra_reactor_supervisor_env.mlk) | `kqueue`/`epoll` (`std.net.reactor`), POSIX worker supervisor (`std.robot.supervisor`), C11 SPSC ring, monotonic clock, `.env`/TOML |
| **Cloud Native** | [05_domains/07_cloud_sigv4_http3_pq.mlk](05_domains/07_cloud_sigv4_http3_pq.mlk) | DynamoDB PK/SK + change streams (`std.data.dynamo`), AWS SigV4, HTTP/3 `io_uring`, `MUID-256 PQ`, HS256 JWT, OpenAPI 3.1 |

---

## Domain Directory

| Category | Example | Highlights |
| :--- | :--- | :--- |
| **Basics & Systems** | [hello.mlk](hello.mlk) | Minimal one-sight task & `Console` capability |
| **Basics & Systems** | [modern_systems_showcase.mlk](modern_systems_showcase.mlk) | Record literals, `impl`, `while`/`break`/`continue`, polymorphic generics, `pthread` `parallel`/`race`, SPSC ring |
| **Basics & Systems** | [alpha3_concurrency_traits.mlk](alpha3_concurrency_traits.mlk) | Generics, `trait`/`impl`, `throws`/`or fail`, `if let`, `?.`, `Channel`, `within` |
| **Basics & Systems** | [checked_arithmetic_safety.mlk](checked_arithmetic_safety.mlk) | Checked overflow vs `wrappingAdd`/`saturatingAdd`/`checkedAdd`, narrow integers (`i8`..`u16`), `latest ... or` on Optionals & `Channel` |
| **Robotics & Control** | [first_loop.mlk](first_loop.mlk) | 2 kHz quadruped balance (`every: 500.us`, `memory: noHeap`, SI torque limits, NPU fallback, encrypted radio) |
| **Robotics & Control** | [drone_flight_controller.mlk](drone_flight_controller.mlk) | 1 kHz UAV attitude, coordinate frames, exhaustive `enum` state machine |
| **Robotics & Control** | [autonomous_braking_adas.mlk](autonomous_braking_adas.mlk) | 2 ms automotive ADAS AEB & `LidarFrame` -> `BodyFrame` transforms |
| **Robotics & Control** | [alpha4_fieldbus_npu.mlk](alpha4_fieldbus_npu.mlk) | SocketCAN-FD + EtherCAT PDO fieldbus, `on: npu0`, target WCET calibration |
| **Robotics & Control** | [robot_supervisor.mlk](robot_supervisor.mlk) | Shared-memory POSIX child supervisor + zero-heap C ABI |
| **Robotics & Control** | [robotics_state_machine.mlk](robotics_state_machine.mlk) | Unit & payload enum variants, block `match` arms, SI units across helpers & `edit` borrows |
| **Safety, Medical & Energy** | [industrial_plc_safety.mlk](industrial_plc_safety.mlk) | 500 µs PLC watchdog & bounded loops (`[E0402]`) |
| **Safety, Medical & Energy** | [medical_infusion_pump.mlk](medical_infusion_pump.mlk) | 1 kHz medical infusion pump, `requires:`/`ensures:` contracts, `DosePrescription` |
| **Safety, Medical & Energy** | [smart_grid_inverter.mlk](smart_grid_inverter.mlk) | 500 µs 3-phase smart-grid MPPT & breaker interlock |
| **Safety, Medical & Energy** | [satellite_obc_telemetry.mlk](satellite_obc_telemetry.mlk) | 100 Hz CubeSat OBC beacon, optional `T?`, SPSC wait-free ring |
| **Edge AI & Compute** | [edge_npu_inference.mlk](edge_npu_inference.mlk) | `Tensor<[2, 4], f16>` matmul, `StaticArena<512>`, INT8/FP16 quantization |
| **Edge AI & Compute** | [edge_robot_sqlite_sync.mlk](edge_robot_sqlite_sync.mlk) | Physical AI edge SQLite persistence (`libsqlite3`), `@outbox`, `SAVEPOINT`, Arrow batch & cosine distance |
| **Security, Crypto & Schema** | [zero_trust_vault.mlk](zero_trust_vault.mlk) | Constant-time `secret` tainting (`[E0510]`), SHA-256, X25519 ECDH, ChaCha20-Poly1305 AEAD |
| **Security, Crypto & Schema** | [aead_secret_gateway.mlk](aead_secret_gateway.mlk) | ChaCha20-Poly1305 `Sealed<T>` `encrypt`/`decrypt`, X25519 ECDH secret flow, HMAC-SHA256, audited `declassify` & typed sinks |
| **Security, Crypto & Schema** | [schema_api_gateway.mlk](schema_api_gateway.mlk) | Zero-heap `mulk.schema` validation, `toJsonSchema`, unknown field blocking, `[REDACTED]` |
| **Security, Crypto & Schema** | [financial_fix_validator.mlk](financial_fix_validator.mlk) | High-frequency FIX order gate & constant-time checks |
| **Security, Crypto & Schema** | [iot_mesh_gateway.mlk](iot_mesh_gateway.mlk) | SPSC shared-memory ring + `quic_rt.h` IoT gateway |
| **Security, Crypto & Schema** | [telemetry_quic.mlk](telemetry_quic.mlk) | Constant-time AEAD + QUIC packet framing |
| **Security, Crypto & Schema** | [alpha5_cloud_data_pq.mlk](alpha5_cloud_data_pq.mlk) | `io_uring` HTTP/3, ADBC/Kafka/RESP3/MQTT5/PG3 drivers, PQ AEAD, `ctSelect`, OpenAPI 3.1 & `@wire` |
| **Post-Quantum Identity (`std.id`)** | [muid_pq_identity.mlk](muid_pq_identity.mlk) | `MUID-256 PQ` monotonic Crockford Base32 + CRC-16, `Muid<T>` phantom safety, `muidFrom`, `muidMask`, `MUID-128s` UUIDv7 & `mulk.db` |
| **`mulk.db` ORM & `mulk.web`** | [commerce_order_hub.mlk](commerce_order_hub.mlk) | `.env` config + HS256 JWT + Redis/Valkey + PG + SQLite + BullMQ + PQ AEAD |
| **`mulk.db` ORM & `mulk.web`** | [orm_fullstack_app.mlk](orm_fullstack_app.mlk) | End-to-end `mulk.db` ORM: `libsqlite3` FK/CHECK/`SAVEPOINT`, fluent `.scoped/.from/.join/.select/.whereIf/.orderBy/.limit/.first()`, `sql(\())`, PG v3 binary, Arrow & C11 pool |
| **`mulk.db` ORM & `mulk.web`** | [multi_tenant_saas_ledger.mlk](multi_tenant_saas_ledger.mlk) | Multi-tenant FinTech SaaS ledger combining `mulk.schema`, composite `@primaryKey`, `db.only(...)`, `@systemAdmin` & AEAD encrypted columns |
| **`mulk.db` ORM & `mulk.web`** | [orm_web_fullstack.mlk](orm_web_fullstack.mlk) | `mulk.db` ORM + `mulk.web` 7-layer HTTP/MOQT/durable engine, `kqueue`/`epoll` reactor, POSIX supervisor & `bf16`/`int8`/`int4` |
| **`mulk.db` ORM & `mulk.web`** | [ws_sse_realtime_stream.mlk](ws_sse_realtime_stream.mlk) | Native RFC 6455 WebSocket (`Sec-WebSocket-Accept`, XOR masked frames, ping/pong, close) + Server-Sent Events (`text/event-stream`, `Last-Event-ID` replay) |
| **Compiler & Stage-2** | [alpha6_stage2_ecosystem.mlk](alpha6_stage2_ecosystem.mlk) | `@abi(stable)`, Edition 2027, `MulkDbg`/sim/ota/otel & Stage-2 bootstrap parity |
| **Industry Data Formats (`std.fmt`)** | [formats_polyglot_pipeline.mlk](formats_polyglot_pipeline.mlk) | Zero-heap JSON/JSONC/NDJSON, TOML v1.0, YAML 1.2, RFC 4180 CSV/TSV, XML, INI, MessagePack, CBOR, Protobuf wire, `MZCF` zero-copy frames, HuggingFace `safetensors` & Arrow IPC |

---

## Real-World Multi-File Demo Projects

| Domain | Project Folder | Architecture & Modules |
| :--- | :--- | :--- |
| **FinTech Clearing & Payments** | [examples/fintech_payment_clearing/](fintech_payment_clearing/README.md) | [fintech.env](fintech_payment_clearing/fintech.env) · [ledger_models.mlk](fintech_payment_clearing/ledger_models.mlk) · [main.mlk](fintech_payment_clearing/main.mlk) — `.env`, HS256 JWT, `Muid<T>` blinding, SQLite ACID/`SAVEPOINT`/AEAD, live HTTP/WS/SSE |
| **Autonomous Drone Fleet** | [examples/autonomous_drone_fleet/](autonomous_drone_fleet/README.md) | [kinematics.mlk](autonomous_drone_fleet/kinematics.mlk) · [main.mlk](autonomous_drone_fleet/main.mlk) — 2 kHz `noHeap` stabilizer, SI units, `int8`/`bf16` NPU scoring, CAN-FD/EtherCAT, SPSC ring, `@outbox`, WS/SSE |
| **AI Gateway & Vector RAG** | [examples/ai_gateway_rag_service/](ai_gateway_rag_service/README.md) | [embeddings.mlk](ai_gateway_rag_service/embeddings.mlk) · [main.mlk](ai_gateway_rag_service/main.mlk) — Cosine `<=>` search, Arrow rerank, Redis/BullMQ, OpenAPI/MCP/A2A routes, SCITT, SSE token streaming |
| **NoSQL + VectorDB Hybrid** | [examples/nosql_vector_hybrid_app/](nosql_vector_hybrid_app/README.md) | [catalog.mlk](nosql_vector_hybrid_app/catalog.mlk) · [main.mlk](nosql_vector_hybrid_app/main.mlk) — MongoDB `OP_MSG`/BSON catalog + DynamoDB PK/SK & AWS SigV4 carts + Native VectorDB filtered search |
| **Guarantee Verification Suite** | [examples/guarantee_rover/](guarantee_rover/verify.sh) | [link.mlk](guarantee_rover/link.mlk) · [nav.mlk](guarantee_rover/nav.mlk) · [main.mlk](guarantee_rover/main.mlk) · [vault.mlk](guarantee_rover/vault.mlk) · [thermal.mlk](guarantee_rover/thermal.mlk) · [registry.mlk](guarantee_rover/registry.mlk) · [buffers.mlk](guarantee_rover/buffers.mlk) · [fleet.mlk](guarantee_rover/fleet.mlk) · [verify.sh](guarantee_rover/verify.sh) — Multi-module rover telemetry + `114/114` positive, negative (`n01`–`n102`), ASan/UBSan & LLVM differential soundness proofs |
| **Web Search & Fetch Engine** | [examples/web_search_fetch_engine/](web_search_fetch_engine/README.md) | [crawler.mlk](web_search_fetch_engine/crawler.mlk) · [indexer.mlk](web_search_fetch_engine/indexer.mlk) · [main.mlk](web_search_fetch_engine/main.mlk) — Multi-version HTTP (`1.0`/`1.1`/`h2c`/`h2`/`h3` framing + custom ALPN), RFC 9309 `robots.txt` + URL resolver, HTML/snippet parser, DynamoDB frontier, MongoDB archive, Okapi BM25 + VectorDB ranking, HTTP/MCP/WS/SSE routes |
| **Request Intelligence System (RIS)** | [examples/request_intelligence_system/](request_intelligence_system/README.md) | [Mulk.toml](request_intelligence_system/Mulk.toml) · [ARCHITECTURE.md](request_intelligence_system/docs/ARCHITECTURE.md) · [INTEGRATION.md](request_intelligence_system/docs/INTEGRATION.md) · [models.mlk](request_intelligence_system/src/core/models.mlk) · [detectors.mlk](request_intelligence_system/src/engine/detectors.mlk) · [ledger.mlk](request_intelligence_system/src/storage/ledger.mlk) · [main.mlk](request_intelligence_system/src/main.mlk) — Standalone 5-layer zero-heap cyber & AI safety package (`src/`, `tests/`, `config/`, `deploy/`, `docs/`) |
| **Nexus Edge Telemetry & AI Gateway** | [examples/nexus_edge_gateway/](nexus_edge_gateway/README.md) | [Mulk.toml](nexus_edge_gateway/Mulk.toml) · [telemetry.mlk](nexus_edge_gateway/src/core/telemetry.mlk) · [crypto_gate.mlk](nexus_edge_gateway/src/security/crypto_gate.mlk) · [anomaly_pipeline.mlk](nexus_edge_gateway/src/engine/anomaly_pipeline.mlk) · [wal_ledger.mlk](nexus_edge_gateway/src/storage/wal_ledger.mlk) · [main.mlk](nexus_edge_gateway/src/main.mlk) · [verify.sh](nexus_edge_gateway/verify.sh) — Edition `2027` full-stack E2E gateway: SI units/frames, ML-KEM-768 + ML-DSA-65 + AEAD, SPSC/`parallel`/Tensors/VectorDB, SQLite WAL ORM (`SAVEPOINT`/Arrow/MZCF), ASan+UBSan, and live fail-closed HTTP routes |
