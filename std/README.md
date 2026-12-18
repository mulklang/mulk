# Mulk Standard Library (`std`)

Zero-GC `.mlk` standard library modules and strict ISO C17 (`-Wall -Wextra -Werror`, `-DMULK_NO_HEAP` compatible) runtime headers across 17 namespaces:

- [`core/`](core/) — string primitives (`std.core.str`), `.env` config (`std.core.env`), scalar conversions (`i64ToF64`/`f64ToI64`), and hosted/freestanding compiler runtime glue
- [`crypto/`](crypto/) — SHA-256, XChaCha20-Poly1305 AEAD, X25519 ECDH, NIST FIPS 202 (SHA3/SHAKE), FIPS 203 `ML-KEM-768`, and FIPS 204 `ML-DSA-65`
- [`data/`](data/) & [`db/`](db/) — SQLite WAL & parameterized `SELECT` cursors (`std.data.sqlite`), PostgreSQL Wire v3 + SCRAM-SHA-256, Redis, BullMQ, MongoDB, DynamoDB, vector similarity search, and compile-time ORM
- [`fmt/`](fmt/) — JSON, Markdown GFM (`std.fmt.markdown`), CSV/columnar, and binary wire codecs
- [`fs/`](fs/) & [`os/`](os/) — capability-gated filesystem I/O, `readLineStdin()`, and process/platform utilities
- [`id/`](id/) — `MUID-256 PQ` typed identifiers and masking declassifiers
- [`math/`](math/), [`time/`](time/), [`units/`](units/), [`tensor/`](tensor/), [`schema/`](schema/), and [`sync/`](sync/) — pure math, monotonic clocks/timers, 6D SI + affine temperature algebra, INT8/FP16 tensors, zero-heap schema validation, and atomics/locks/SPSC channels
- [`net/`](net/) & [`web/`](web/) — HTTP/1.1, TLS 1.3-default clients/servers (OpenSSL & SecureTransport), QUIC, OpenTelemetry, auth/JWT, reactor, and web search/fetch
- [`robot/`](robot/) — hard real-time OS scheduler controls (`std.robot.realtime`), SocketCAN-FD, EtherCAT PDO, shared-memory rings, and actuator limits

See the auto-generated API reference in [docs/std-reference.md](../docs/std-reference.md).
