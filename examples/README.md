# Mulk Examples (`27` Runnable Workspace Showcases)

Run every example at once or verify individually:

```bash
./stage0/target/debug/mulk ci --diag=json examples
./stage0/target/debug/mulk run examples/first_loop.mlk
```

## Domain Directory

| Category | Example | Highlights |
| :--- | :--- | :--- |
| **Basics & Systems** | [hello.mlk](file:///Users/mac/Desktop/mulk/examples/hello.mlk) | Minimal one-sight task & `Console` capability |
| **Basics & Systems** | [modern_systems_showcase.mlk](file:///Users/mac/Desktop/mulk/examples/modern_systems_showcase.mlk) | Record literals, `impl`, `while`/`break`/`continue`, polymorphic generics, `pthread` `parallel`/`race`, SPSC ring |
| **Basics & Systems** | [alpha3_concurrency_traits.mlk](file:///Users/mac/Desktop/mulk/examples/alpha3_concurrency_traits.mlk) | Generics, `trait`/`impl`, `throws`/`or fail`, `if let`, `?.`, `Channel`, `within` |
| **Robotics & Control** | [first_loop.mlk](file:///Users/mac/Desktop/mulk/examples/first_loop.mlk) | 2 kHz quadruped balance (`every: 500.us`, `memory: noHeap`, SI torque limits, NPU fallback, encrypted radio) |
| **Robotics & Control** | [drone_flight_controller.mlk](file:///Users/mac/Desktop/mulk/examples/drone_flight_controller.mlk) | 1 kHz UAV attitude, coordinate frames, exhaustive `enum` state machine |
| **Robotics & Control** | [autonomous_braking_adas.mlk](file:///Users/mac/Desktop/mulk/examples/autonomous_braking_adas.mlk) | 2 ms automotive ADAS AEB & `LidarFrame` -> `BodyFrame` transforms |
| **Robotics & Control** | [alpha4_fieldbus_npu.mlk](file:///Users/mac/Desktop/mulk/examples/alpha4_fieldbus_npu.mlk) | SocketCAN-FD + EtherCAT PDO fieldbus, `on: npu0`, target WCET calibration |
| **Robotics & Control** | [robot_supervisor.mlk](file:///Users/mac/Desktop/mulk/examples/robot_supervisor.mlk) | Shared-memory POSIX child supervisor + zero-heap C ABI |
| **Safety, Medical & Energy** | [industrial_plc_safety.mlk](file:///Users/mac/Desktop/mulk/examples/industrial_plc_safety.mlk) | 500 µs PLC watchdog & bounded loops (`[E0402]`) |
| **Safety, Medical & Energy** | [medical_infusion_pump.mlk](file:///Users/mac/Desktop/mulk/examples/medical_infusion_pump.mlk) | 1 kHz medical infusion pump, `requires:`/`ensures:` contracts, `DosePrescription` |
| **Safety, Medical & Energy** | [smart_grid_inverter.mlk](file:///Users/mac/Desktop/mulk/examples/smart_grid_inverter.mlk) | 500 µs 3-phase smart-grid MPPT & breaker interlock |
| **Safety, Medical & Energy** | [satellite_obc_telemetry.mlk](file:///Users/mac/Desktop/mulk/examples/satellite_obc_telemetry.mlk) | 100 Hz CubeSat OBC beacon, optional `T?`, SPSC wait-free ring |
| **Edge AI & Compute** | [edge_npu_inference.mlk](file:///Users/mac/Desktop/mulk/examples/edge_npu_inference.mlk) | `Tensor<[2, 4], f16>` matmul, `StaticArena<512>`, INT8/FP16 quantization |
| **Edge AI & Compute** | [edge_robot_sqlite_sync.mlk](file:///Users/mac/Desktop/mulk/examples/edge_robot_sqlite_sync.mlk) | Physical AI edge SQLite persistence (`libsqlite3`), `@outbox`, `SAVEPOINT`, Arrow batch & cosine distance |
| **Security, Crypto & Schema** | [zero_trust_vault.mlk](file:///Users/mac/Desktop/mulk/examples/zero_trust_vault.mlk) | Constant-time `secret` tainting (`[E0510]`), SHA-256, X25519 ECDH, ChaCha20-Poly1305 AEAD |
| **Security, Crypto & Schema** | [schema_api_gateway.mlk](file:///Users/mac/Desktop/mulk/examples/schema_api_gateway.mlk) | Zero-heap `mulk.schema` validation, `toJsonSchema`, unknown field blocking, `[REDACTED]` |
| **Security, Crypto & Schema** | [financial_fix_validator.mlk](file:///Users/mac/Desktop/mulk/examples/financial_fix_validator.mlk) | High-frequency FIX order gate & constant-time checks |
| **Security, Crypto & Schema** | [iot_mesh_gateway.mlk](file:///Users/mac/Desktop/mulk/examples/iot_mesh_gateway.mlk) | SPSC shared-memory ring + `quic_rt.h` IoT gateway |
| **Security, Crypto & Schema** | [telemetry_quic.mlk](file:///Users/mac/Desktop/mulk/examples/telemetry_quic.mlk) | Constant-time AEAD + QUIC packet framing |
| **Security, Crypto & Schema** | [alpha5_cloud_data_pq.mlk](file:///Users/mac/Desktop/mulk/examples/alpha5_cloud_data_pq.mlk) | `io_uring` HTTP/3, ADBC/Kafka/RESP3/MQTT5/PG3 drivers, PQ AEAD, `ctSelect`, OpenAPI 3.1 & `@wire` |
| **Post-Quantum Identity (`std.id`)** | [muid_pq_identity.mlk](file:///Users/mac/Desktop/mulk/examples/muid_pq_identity.mlk) | `MUID-256 PQ` monotonic Crockford Base32 + CRC-16, `Muid<T>` phantom safety, `muidFrom`, `muidMask`, `MUID-128s` UUIDv7 & `mulk.db` |
| **`mulk.db` ORM & `mulk.web`** | [commerce_order_hub.mlk](file:///Users/mac/Desktop/mulk/examples/commerce_order_hub.mlk) | `.env` config + HS256 JWT + Redis/Valkey + PG + SQLite + BullMQ + PQ AEAD |
| **`mulk.db` ORM & `mulk.web`** | [orm_fullstack_app.mlk](file:///Users/mac/Desktop/mulk/examples/orm_fullstack_app.mlk) | End-to-end `mulk.db` ORM: `libsqlite3` FK/CHECK/`SAVEPOINT`, fluent `.scoped/.from/.join/.select/.whereIf/.orderBy/.limit/.first()`, `sql(\())`, PG v3 binary, Arrow & C11 pool |
| **`mulk.db` ORM & `mulk.web`** | [multi_tenant_saas_ledger.mlk](file:///Users/mac/Desktop/mulk/examples/multi_tenant_saas_ledger.mlk) | Multi-tenant FinTech SaaS ledger combining `mulk.schema`, composite `@primaryKey`, `db.only(...)`, `@systemAdmin` & AEAD encrypted columns |
| **`mulk.db` ORM & `mulk.web`** | [orm_web_fullstack.mlk](file:///Users/mac/Desktop/mulk/examples/orm_web_fullstack.mlk) | `mulk.db` ORM + `mulk.web` 7-layer HTTP/MOQT/durable engine, `kqueue`/`epoll` reactor, POSIX supervisor & `bf16`/`int8`/`int4` |
| **`mulk.db` ORM & `mulk.web`** | [ws_sse_realtime_stream.mlk](file:///Users/mac/Desktop/mulk/examples/ws_sse_realtime_stream.mlk) | Native RFC 6455 WebSocket (`Sec-WebSocket-Accept`, XOR masked frames, ping/pong, close) + Server-Sent Events (`text/event-stream`, `Last-Event-ID` replay) |
| **Compiler & Stage-2** | [alpha6_stage2_ecosystem.mlk](file:///Users/mac/Desktop/mulk/examples/alpha6_stage2_ecosystem.mlk) | `@abi(stable)`, Edition 2026 LTS, `MulkDbg`/sim/ota/otel & Stage-2 bootstrap parity |
