# Mulk ORM & Compile-Time Relational Layer (`mulk-orm.md`)

* **Package:** `mulk.db` (`org.mulk/db`, built directly atop `mulk.data` and `mulk.schema`)
* **CLI Commands:** `mulk db diff`, `mulk db migrate`, `mulk db rollback`, `mulk db pull`, `mulk db verify`, `mulk db seed`
* **Design Model:** **Type-First Schema** (like Prisma/Pydantic) + **SQL-Transparent Queries** (like Drizzle/sqlc) + **Offline Compile-Time Verification** + **Zero-GC Arena Hydration**
* **Core Philosophy:** **Zero Hidden Queries, Zero Magic Reflections.** Traditional OOP ORMs hide SQL behind mutable object graphs and lazy loading—causing silent N+1 storms, unpredictable query plans, and heap churn. `mulk.db` turns plain-English `table record` definitions into a compile-time-verified relational engine with bare-metal speed and Zero-Trust data isolation.

---

## 1. Why Mulk Rejects Traditional OOP ORMs

Legacy ORMs (Hibernate, Django ORM, ActiveRecord, GORM) were built for dynamic runtimes where runtime reflection, mutable entity caches, and implicit lazy loading were acceptable trade-offs. In high-throughput cloud infrastructure, AI pipelines, and edge robotics, those patterns break tail latency and security guarantees.

`mulk.db` synthesizes what modern data layers proved right while eliminating their remaining friction:

| Ecosystem Approach | Proven Strength | Trade-Off Eliminated by `mulk.db` |
| :--- | :--- | :--- |
| **Traditional ORMs** *(Hibernate, ActiveRecord, GORM)* | Fast CRUD prototyping and relation navigation | Runtime reflection, hidden N+1 lazy loading, GC pressure, and opaque SQL |
| **Prisma** *(External Schema DSL)* | Single-source-of-truth schema and clean migrations | Separate `.prisma` DSL and code-generation step that can drift from app code |
| **Drizzle** *(Code-First TS)* | SQL-like clarity, tiny footprint, zero codegen | Weaker compile-time SQL verification and runtime validation boilerplate |
| **Diesel / SQLx / sqlc** *(Systems)* | Compile-time type safety and predictable SQL plans | Diesel's noisy dynamic-filter generics; SQLx requiring a live DB or cached `.sqlx/` metadata to compile |
| **Mulk (`mulk.db`)** | **Native `table record` + Dual-Mode Builder & Verified Raw SQL** | **Zero codegen, offline compile-time SQL verification, zero lazy loading, zero GC, and compile-time tenant & `secret` safety** |

---

## 2. Five Core Architectural Pillars

1. **Single Source of Truth (`table record`):** Tables, columns, indexes, foreign keys, `mulk.schema` validation limits, and `secret` qualifiers are declared once in pure `.mlk`. That single definition drives database migrations, query type-checking, HTTP boundary validation, and JSON Schema / OpenAPI / MCP generation.
2. **Offline Compile-Time SQL Verification:** Because `mulkc` sees every `table record` in the project graph, it validates both query builders and raw `sql` strings **offline during `mulk build`**—catching typos, wrong column types, missing joins, and invalid casts without needing a live Postgres server running in CI.
3. **Zero-GC Binary & Arrow Arena Hydration:** Results decode directly from PostgreSQL v3 binary protocol frames or Apache Arrow ADBC columnar batches into the active `RequestArena` or `StaticArena` in $O(1)$ bump-allocation time. No reflection, no intermediate maps, and no GC pauses.
4. **No N+1 Queries by Construction:** Implicit lazy loading on relation fields is **banned**. Related rows are loaded strictly through explicit `.join(...)` or batched `.include(...)` clauses visible at one sight.
5. **Colorless Concurrency & Hard Timeouts:** Every database call integrates cleanly with `parallel`, `within:`, and `allow: [db]`—eliminating `async`/`await` coloring and automatically cancelling in-flight queries on HTTP disconnect or timeout.

---

## 3. Schema Definition (`table record`)

Database models reuse Mulk's standard `record` syntax with declarative relational annotations, native SI physical units, AI `Tensor` vector columns, and built-in security policies:

```swift
// data/schema.mlk
module app.data

import mulk.db.{table, key, unique, index, foreign, defaultNow, version, tenantScoped}
import mulk.schema.{Uuid, Email, Money}
import std.units.{NewtonMeters}

enum OrderStatus {
    pending
    confirmed
    shipped
    cancelled
}

table record Organizations {
    @key    id:        Uuid
    @unique slug:      Text limit 3..64
            name:      Text limit 1..120
            createdAt: Timestamp = defaultNow()
}

// @tenantScoped forces every query on this table to supply a verified OwnerScope
@tenantScoped(orgId)
table record Orders {
    @key     id:            Uuid
    @index   orgId:         Uuid        @foreign(Organizations.id, onDelete: .restrict)
             customerEmail: Email
             status:        OrderStatus = .pending
             total:         Money
             notes:         secret Text?                  // Tainted: blocked from logs & plain errors
             apiWebhookKey: secret Text @encrypted(.aead) // Transparently encrypted at rest
    @version rev:           u64 = 1                       // Built-in optimistic concurrency lock
             createdAt:     Timestamp = defaultNow()
}

// Physical AI & Vector Search table (maps directly to pgvector / TimescaleDB / DuckDB)
@tenantScoped(orgId)
table record RobotMemories {
    @key   id:         Uuid
    @index orgId:      Uuid
           robotId:    Uuid
           peakTorque: NewtonMeters              // Stored cleanly as f64 with compile-time SI unit safety
    @index embedding:  Tensor<[1536], f32>       // Native vector column (HNSW / IVF index)
           recordedAt: Timestamp = defaultNow()
}
```

### Supported Schema Features
* **Primary & Composite Keys:** `@key` on single columns or `@primaryKey(orgId, externalId)` at the record level.
* **Referential Integrity:** `@foreign(Target.col, onDelete: .cascade | .restrict | .setNull)`.
* **Indexes & Constraints:** `@unique`, `@index`, composite `@index(orgId, createdAt: .desc)`, partial indexes (`where: "status = 'pending'"`), and vector indexes (`@index(using: .hnsw, metric: .cosine)`).
* **Inline Validation (`mulk.schema`):** `limit` and `ensure` rules compile both into Mulk runtime checks *and* SQL `CHECK` constraints in migrations.

---

## 4. Dual-Mode Query Engine (One-Sight Examples)

Developers never have to fight an ORM when a query gets complex, and never have to write boilerplate SQL for simple CRUD. `mulk.db` ships **two seamless modes** backed by one compiler verifier.

### Mode 1: Typed Query Builder (CRUD, Dynamic Filters & Explicit Eager Joins)

Handles 80% of application queries with clean dynamic optional filters (`whereIf`), compile-time column projections, cursor pagination, and zero lazy-loading surprises:

```swift
// services/orders.mlk
module app.services

import mulk.db.{Db, OwnerScope, DbError}
import app.data.{Orders, OrderStatus}

record OrderSummary {
    id:            Uuid
    customerEmail: Email
    total:         Money
    status:        OrderStatus
}

task listOrders
    allow:  [db.only(tables: ["orders"])]
    within: 2.s
    org:    OwnerScope
    status: OrderStatus?
    minAmt: Money?
    cursor: Uuid?
    ->      List<OrderSummary> or DbError
{
    // Dynamic filters skip cleanly when nil — zero generic type-gymnastics
    return db.scoped(to: org)
        .from(Orders)
        .select(OrderSummary)                              // Fetches ONLY the 4 columns in OrderSummary
        .whereIf(status != nil) { row in row.status == status }
        .whereIf(minAmt != nil) { row in row.total >= minAmt }
        .whereIf(cursor != nil) { row in row.id > cursor } // Keyset / cursor pagination
        .orderBy(.id, .asc)
        .limit(50)
        .all()
}
```

#### Explicit Eager Relations (Zero N+1)
```swift
task getOrderWithOrg
    allow: [db.only(tables: ["orders", "organizations"])]
    org:   OwnerScope
    id:    Uuid
    ->     { order: Orders, organization: Organizations }? or DbError
{
    return db.scoped(to: org)
        .from(Orders)
        .join(Organizations, on: { o, orgRow in o.orgId == orgRow.id })
        .where { o, _ in o.id == id }
        .first()
}
```

### Mode 2: Offline-Verified Raw SQL (`sql`)

For window functions, recursive CTEs, complex reporting, or AI vector similarity search, drop directly into raw SQL. `mulkc` parses the SQL AST at compile time against your `table record` schemas, binds every `\(var)` strictly as a binary protocol parameter, and infers the exact return record shape:

```swift
task searchSimilarRobotEvents
    allow:  [db.only(tables: ["robot_memories"])]
    within: 1.s
    org:    OwnerScope
    query:  Tensor<[1536], f32>
    ->      List<{ robotId: Uuid, peakTorque: NewtonMeters, distance: f32 }> or DbError
{
    // Verified offline at compile time: column names, Tensor<[1536], f32> rank, and return types
    return db.scoped(to: org).sql(
        """
        SELECT
            robot_id,
            peak_torque,
            (embedding <=> \(query)) AS distance
        FROM robot_memories
        WHERE org_id = \(org.id)
        ORDER BY embedding <=> \(query)
        LIMIT 10
        """
    )
}
```

---

## 5. Zero-Trust Data Security & Anti-BOLA Guarantees

Databases are the crown jewel of every breach. `mulk.db` enforces four security invariants directly in the compiler:

1. **SQL Injection Impossible by Construction:**
   * All interpolated values (`\(userInput)`) inside `sql` blocks and query builders compile exclusively to typed binary protocol parameters (`$1`, `$2`).
   * Passing an arbitrary runtime `Text` string as a SQL command is a **hard compile error**. Dynamic table/column identifiers must come from compile-time `enum` or schema tokens.
2. **Compile-Time Multi-Tenant Isolation (Anti-BOLA):**
   * Any `table record` annotated `@tenantScoped(orgId)` **cannot be queried** without passing a verified `OwnerScope` (produced by `mulk.auth` or an explicit `@systemAdmin` capability).
   * `mulkc` injects and verifies the tenant predicate automatically—eliminating cross-tenant data leaks even in AI-generated code.
3. **Table-Level & Read-Only Capability Attenuation (`allow`):**
   * A reporting endpoint declares `allow: [db.readOnly(tables: ["orders"])]`. Attempting an `INSERT`, `UPDATE`, `DELETE`, or reading the `users` table anywhere in its call graph fails compilation.
   * Third-party libraries remain pure (`allow = []`) and can never touch your database unless explicitly handed a narrowed capability.
4. **`secret` Column Tainting & Transparent Envelope Encryption:**
   * Columns marked `secret` retain taint after `SELECT`—accidentally logging a row or returning it directly in an HTTP error triggers a compile error.
   * Columns marked `@encrypted(.aead)` are encrypted/decrypted transparently using Mulk's constant-time `mulk.crypto` (ChaCha20-Poly1305 / AES-GCM with rotatable KMS keys), ensuring raw database dumps never expose sensitive fields.

---

## 6. Transactions, Optimistic Locking & NUMA Pooling

### Lexical Transactions & Savepoints
No manual `BEGIN` / `COMMIT` / `ROLLBACK` leaks. Exiting a `db.transaction` block via `or fail`, an early error, or a `within:` timeout automatically rolls back the transaction and releases the connection cleanly:

```swift
task confirmOrder
    allow:  [db.only(tables: ["orders", "inventory"])]
    within: 3.s
    org:    OwnerScope
    id:     Uuid
    ->      Orders or DbError
{
    return db.scoped(to: org).transaction(isolation: .serializable) { tx in
        let order = tx.from(Orders).where { o in o.id == id }.forUpdate().first()
            or fail DbError.notFound("Order missing")

        // Nested savepoint for optional sub-operation
        tx.savepoint { sp in
            sp.update(Inventory).decrement(.stock, by: 1).where { i in i.orderId == id }
        }

        // @version rev is automatically checked & incremented; concurrent edits fail with DbError.conflict
        return tx.update(order, set: { status: .confirmed })
    }
}
```

### Share-Mostly-Nothing Connection Pooling
Integrated natively with `mulk.web`'s hybrid runtime:
* **NUMA / CCD-Shared Lock-Free Pool (Pingora Model):** Shares warm TLS/TCP connections per CPU die rather than duplicating pools per core—dramatically reducing PostgreSQL backend memory overhead and TLS handshake latency.
* **Automatic Prepared Statement Caching:** Named binary prepared statements are cached per connection automatically with zero manual bookkeeping.
* **Transparent Read-Replica Routing:** `db.readOnly(...)` operations automatically route to healthy read replicas while transactions and read-after-write scopes stick to the primary writer.
* **Colorless Parallel Queries:** Independent queries execute concurrently over separate pooled connections with `parallel { ... }`, cancelling sibling queries cleanly if any branch fails.

---

## 7. Multi-Backend Coverage & Physical AI / Edge Sync

Because `mulk.db` sits atop `mulk.data`'s **3-Tier Connectivity Stack**, one relational API adapts seamlessly from bare-metal edge hardware to analytical cloud clusters:

| Target Backend | Transport Driver (`mulk.data`) | Primary Use Case |
| :--- | :--- | :--- |
| **PostgreSQL / pgvector / TimescaleDB / CockroachDB / Neon / Supabase** | Pure-Mulk **PostgreSQL v3 Binary** (Tier 2) | Primary cloud OLTP, vector search, time-series, and zero-dependency single binaries |
| **SQLite / Embedded Mulk WAL** | Local C ABI / Pure-Mulk WAL (Tier 2) | Offline robot & IoT edge persistence, zero-setup local `mulk test` |
| **ClickHouse / DuckDB / MySQL / SQL Server / Flight SQL** | **Apache Arrow ADBC** (Tier 1) | Analytical OLAP queries streaming zero-copy Arrow batches directly into `Tensor` memory |

### Edge-to-Cloud Offline Resilience (Robotics & IoT)
Robots and industrial IoT gateways lose connectivity routinely. `mulk.db` supports **local-first SQLite / WAL tables** using the exact same `table record` definitions, paired with an optional `@outbox` annotation that logs mutations durably on the edge node and streams them cleanly to cloud Postgres or Kafka via `mulk.web` / MQTT 5 once connectivity returns.

---

## 8. Built-In Migrations & `mulk db` CLI

`mulk.db` treats schema evolution as a first-class, human-auditable workflow—generating plain `.sql` migration files stored directly in Git (`migrations/0001_init.sql`):

| Command | Action |
| :--- | :--- |
| **`mulk db diff --name add_orders`** | Diffs your `.mlk` `table record` definitions against the migration history and writes a clean, reviewable `.sql` migration file. |
| **`mulk db migrate`** | Applies pending migrations atomically inside a migration lock with SHA-256 checksum verification. |
| **`mulk db rollback --steps 1`** | Executes the paired down-migration safely for local development or staged rollbacks. |
| **`mulk db pull`** | Introspects an existing legacy Postgres/MySQL/SQLite database and generates idiomatic `.mlk` `table record` files for instant adoption. |
| **`mulk db verify`** | CI check verifying that `.mlk` schemas, migration history, and compiled queries are 100% in sync (runs completely offline). |
| **`mulk db seed`** | Runs deterministic, capability-checked `.mlk` seed scripts for dev and staging environments. |

### Production Migration Guardrails (Zero-Downtime Safety)
During `mulk db diff` and `mulk db verify`, `mulk` automatically flags hazardous schema changes before they hit production:
* **Destructive Action Lock:** Blocks `DROP TABLE`, `DROP COLUMN`, or narrowing type casts unless explicitly signed off with `--allow-destructive` and an inline comment.
* **Lock-Free Index Linting:** Warns when creating indexes on large production tables without `CONCURRENTLY`, or adding `NOT NULL` columns without a safe default / expand-and-contract two-step rollout.

---

## 9. Zero-Setup Deterministic Testing (`mulk test`)

Testing database code in `mulk.db` requires zero Docker containers for fast unit suites and zero test-pollution leaks for full Postgres integration suites:
* **In-Memory Embedded Mode:** Inject an in-memory SQLite-backed `db` capability for sub-millisecond service unit tests.
* **Auto-Rollback Integration Harness:** Wrap real PostgreSQL integration tests in `db.testTransaction { tx in ... }`, which executes full queries, constraints, triggers, and `pgvector` checks against real Postgres and rolls back instantaneously when each test exits.

---

## 10. Internal Package Architecture (`org.mulk/db`)

```text
org.mulk/db/
├── schema/          # `table record` compiler plugin, AST metadata, constraint & tenant verifier
├── dialect/
│   ├── postgres.mlk # PostgreSQL v3 binary encoder/decoder, pgvector, TimescaleDB extensions
│   ├── sqlite.mlk   # Embedded local/edge SQLite & WAL dialect
│   ├── mysql.mlk    # MySQL / TiDB SQL dialect over ADBC
│   └── arrow.mlk    # Zero-copy Apache Arrow ADBC -> Record / Tensor columnar hydrator
├── query/
│   ├── builder.mlk  # Typed query builder, dynamic `whereIf`, eager joins, cursor pagination
│   └── sqlcheck.mlk # Offline compile-time SQL parser, type checker, & binary param binder
├── runtime/
│   ├── pool.mlk     # NUMA/CCD-shared lock-free connection pool + prepared statement cache
│   ├── tx.mlk       # Lexical transactions, savepoints, & `@version` optimistic locking
│   └── crypto.mlk   # `@encrypted(.aead)` transparent column encryption + `secret` taint bridge
├── migrate/
│   ├── diff.mlk     # Schema-to-SQL diff engine & zero-downtime migration linter
│   ├── runner.mlk   # Advisory-locked checksummed migration executor
│   └── pull.mlk     # Legacy DB introspector -> `.mlk` `table record` generator
└── testing/         # Auto-rollback transaction harness & mockable capability provider
```

---

## 11. Phased Implementation Roadmap (Aligned to `ROADMAP.md`)

| Milestone | `mulk.db` Deliverables | Exit Proof Point |
| :--- | :--- | :--- |
| **`v0.3` (Foundation)** | `table record` syntax, `mulk.schema` constraint integration, SQLite embedded + ADBC Tier 1 adapter, parameterized raw `sql`, lexical `db.transaction`, basic `mulk db migrate`. | Compile-time parameterized queries running with zero GC overhead and automatic rollback tests. |
| **`v0.5` (Production Core)** | Pure-Mulk **PostgreSQL v3 binary** driver, typed query builder (`whereIf`, eager `join`, projections), offline SQL checker (`sqlcheck`), `@tenantScoped` anti-BOLA enforcement, `secret` column tainting, NUMA connection pool, and `mulk db diff` / `pull`. | Full production `mulk.web` + `mulk.db` backend running cleanly against Postgres with zero N+1 queries and compile-time tenant safety. |
| **`v1.0` (Enterprise & Physical AI)** | Native `Tensor` / `pgvector` indexing, Arrow ADBC zero-copy analytics, `@encrypted(.aead)` column encryption, `@version` optimistic locking, read-replica routing, edge `@outbox` offline sync, and zero-downtime migration linter (`mulk db verify`). | End-to-end Robot Edge SQLite $\rightarrow$ Cloud Postgres + Vector AI pipeline compiled from one `.mlk` schema. |