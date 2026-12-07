# FinTech Payment Clearing Hub (`examples/fintech_payment_clearing`)

Real-world zero-heap multi-tenant FinTech clearing platform written in Mulk (`.mlk`), demonstrating:

- **Zero-Trust Environment & Boundary Validation:** [fintech.env](fintech.env) loaded via `std.core.env` (`allow: [fs, env]`) and validated with `mulk.schema` (`Slug`, `Port`, `Email`, `secret str`).
- **Post-Quantum Identity (`std.id`):** Phantom-typed `Muid<Merchant>` and `Muid<LedgerTx>` preventing ID swaps at compile time (`[E0308]`) plus `muidMask` public API token blinding.
- **ACID Relational Ledger (`mulk.db`):** Embedded SQLite3 (`libsqlite3`) with `@tenantScoped`, `@encrypted(.aead)` webhooks, `@version` optimistic concurrency (`-2` conflict detection), `SAVEPOINT` rollback recovery, and `@outbox` event relay.
- **Live HTTP, WebSocket & SSE Endpoints (`mulk.web`):** Declarative `POST /v1/transfers` (`@receipt(.scitt)`), `WS /v1/ledger/ws`, and `SSE /v1/settlements/stream` (`Last-Event-ID` reconnect replay) + TLS 1.3 ALPN negotiation.

## Commands

```bash
# Run unit tests across all modules in the project
./stage0/target/debug/mulk test examples/fintech_payment_clearing

# Run the end-to-end payment clearing workflow
./stage0/target/debug/mulk run examples/fintech_payment_clearing/main.mlk

# Project OpenAPI 3.1 / MCP schemas and launch live HTTP + WS + SSE server
./stage0/target/debug/mulk web openapi examples/fintech_payment_clearing/main.mlk
./stage0/target/debug/mulk serve examples/fintech_payment_clearing/main.mlk --port=8080
```
