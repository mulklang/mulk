# MulkSchema Specification (`mulk-schema.md`)

* **Package:** `mulk.schema` (`org.mulk/schema`)
* **Design Model:** **Type-First** (like Pydantic) + **Strict Parse-First** (like Zod) + **Zero-GC Ahead-of-Time Compilation**
* **Core Philosophy:** **Parse, Don't Validate.** Transform untrusted external bytes (JSON, HTTP, queues, telemetry, env vars) into mathematically guaranteed, typed Mulk `record` values once at the system boundary—with zero duplicate schema definitions and zero runtime reflection overhead.

---

## 1. Why `mulk.schema` Beats Separate Validation DSLs

Legacy ecosystems suffer from a split-brain problem:
* **Zod (TypeScript):** TypeScript erases types at runtime, forcing developers to write a separate `z.object(...)` DSL and infer types backward (`z.infer`).
* **Pydantic (Python):** Retains type annotations at runtime, but relies on a dynamic interpreter bridged to a separate Rust core (`pydantic-core`) and coerces types loosely by default.

Because **Mulk** compiles ahead of time, `mulkc` treats your plain-English `record` as the **single source of truth**—compiling inline `limit` and `ensure` rules directly into branch-optimized, zero-GC SIMD machine code.

| Capability | Zod (TypeScript) | Pydantic (Python) | Mulk (`mulk.schema`) |
| :--- | :--- | :--- | :--- |
| **Direction of Truth** | Schema $\rightarrow$ Type (`z.object` $\rightarrow$ `z.infer`) | Type $\rightarrow$ Schema (annotations $\rightarrow$ Rust core) | **Type $\rightarrow$ Compiled Parser** (one `record`, zero duplication) |
| **Unknown Fields** | Stripped silently by default | Ignored silently by default | **Rejected by default** (prevents mass-assignment attacks) |
| **Type Coercion** | Opt-in | Coerces loosely unless strict mode is set | **Strict by default** (explicit coercion only when requested) |
| **Runtime Speed** | JS runtime / compiled closures | Python $\leftrightarrow$ Rust FFI bridge | **Pure native zero-GC machine code** (SIMD format checks) |
| **Secret Safety** | Manual redaction required | Manual `SecretStr` wrapping | **Native `secret` taint** (auto-redacted in all validation errors) |
| **AI & API Schemas** | Runtime `toJSONSchema()` | Runtime `model_json_schema()` | **Compile-time `toJsonSchema(T)`** (zero runtime cost) |

---

## 2. One-Sight Syntax & Data Models

Validation rules live directly on the `record` definition using everyday English keywords (`limit`, `ensure`, `secret`, `or fail`):

```swift
module api.agents

import mulk.schema.{Email, Uuid, Url, parse, check, toJsonSchema}
import std.units.{NewtonMeters}

record CreateAgentRequest {
    id:        Uuid
    email:     Email
    webhook:   Url?
    maxRate:   Int          limit 1..1000
    torqueCap: NewtonMeters limit 0.0.Nm..40.0.Nm
    apiKey:    secret Text  limit 32..128   // Automatically masked if validation fails

    // Cross-field invariant checked atomically during parsing
    ensure webhook != nil or maxRate <= 100
        error: "High-rate agents require a webhook URL"
}
```

### Boundary Ingestion (`parse` vs. `check`)
* **`parse(T, from: ...)`:** Parses, validates, and constructs a guaranteed-valid instance of `T` inside an explicit arena or stack buffer.
* **`check(T, from: ...)`:** Zero-allocation boolean gatekeeper—verifies that raw bytes conform to `T` without allocating or constructing the object (ideal for edge proxies, firewalls, and rate-limiters).

```swift
task handleCreateAgent
    allow: [net]
    within: 5.s
{
    let req = parse(
        CreateAgentRequest,
        from: rawBody,
        maxBytes: 64.KiB,
        maxDepth: 16
    ) or fail(err) {
        return http.badRequest(err.flatFields())
    }

    // From this line forward, `req` is guaranteed valid, bounded, and safe.
    registerAgent(req)
}
```

---

## 3. Built-In Formats & Domain Types

All built-in formats compile down to zero-allocation, SIMD-accelerated state machines with zero regular-expression backtracking (eliminating ReDoS vulnerabilities).

| Category | Built-In Types | Guarantee |
| :--- | :--- | :--- |
| **Identity & Web** | `Email`, `Uuid` (v4/v7), `Url`, `Hostname`, `Slug` | RFC-compliant, zero-regex linear-time verification |
| **Networking** | `Ipv4`, `Ipv6`, `Cidr`, `MacAddress`, `Port` | Parses directly into compact binary representations |
| **Time & Finance** | `IsoDate`, `IsoDateTime`, `Iban`, `CurrencyCode`, `SemVer` | Strict calendar/checksum validation |
| **Physical AI & Units** | Any `std.units` type (`NewtonMeters`, `Radians`, `Microseconds`) | Enforces dimensional ranges (`limit -40.0.Nm..40.0.Nm`) at the boundary |
| **AI Tensors** | `Tensor<[M, N], f16>` | Verifies exact array rank, dimensions, and finite (non-NaN/Inf) bounds |

---

## 4. Security & DoS Protection by Default

External input is the #1 entry point for cyberattacks. `mulk.schema` hardens every boundary automatically:

1. **Strict Unknown-Field Rejection:** Extra JSON/form fields not declared on the `record` trigger an immediate parse failure unless explicitly opted out via `@allowUnknownFields`. This eliminates mass-assignment and parameter-pollution bugs.
2. **Built-In DoS Caps (`maxBytes`, `maxDepth`):** Every `parse` and `check` call enforces hard byte-size and nesting-depth ceilings *before* allocating memory, neutralizing deeply nested JSON bomb attacks.
3. **Automatic `secret` Redaction:** If a field marked `secret` (e.g., `apiKey`, `password`, `token`) fails validation, `mulk.schema` emits the rule violation (e.g., `"length must be between 32 and 128"`) while **guaranteed-masking the raw input value**—preventing accidental credential leaks into HTTP 400 responses or observability logs.
4. **Zero ReDoS:** Pattern matching uses deterministic finite automata (DFA) guaranteed to execute in $O(n)$ linear time.

---

## 5. Multi-Format Ingestion (One API, Every Transport)

The same `record` definition validates data across every layer of your infrastructure without rewriting schemas:

* **JSON (`from: jsonBytes`):** Streaming zero-copy parser for REST APIs, webhooks, and LLM outputs.
* **HTTP Forms & Query Strings (`from: formParams`):** Explicit opt-in string-to-primitive parsing for web endpoints.
* **Environment & Config (`from: env`, `from: toml`):** Startup configuration validation with `secret` tainting for keys.
* **Queues & Brokers (`mulk.data`):** Direct boundary parsing for **BullMQ**, **Kafka**, **NATS**, and **MQTT 5** message payloads.
* **Binary Wire Packets (`@wire`):** Zero-serialization validation of fixed-layout network packets and CAN-FD / shared-memory robot frames.

---

## 6. AI Agents, MCP & OpenAPI Interop

`mulk.schema` is built natively for the **Human + AI parallel workflow**:

* **Compile-Time JSON Schema (`toJsonSchema(T)`):** `mulkc` generates a static, strict JSON Schema string at compile time—zero runtime reflection cost. Use it directly for:
  * **LLM Structured Outputs** (forcing models to return exact valid JSON).
  * **MulkMCP Tool Definitions** (advertising exact tool input/output contracts to AI agents).
  * **OpenAPI 3.1 Specs** (auto-generated API documentation).
* **AI Self-Correction Loop:** When an AI agent returns malformed JSON or violates a `limit`/`ensure` rule, `err.toAgentHint()` emits a compact, structured diagnostic telling the model the exact field, violated constraint, and expected type so it can self-correct in one retry.

```swift
// Compile-time static constant — zero runtime generation overhead
const AGENT_TOOL_SCHEMA = toJsonSchema(CreateAgentRequest)
```

---

## 7. Hard Real-Time & Robotics Boundary Protection

In autonomous robotics, untrusted fleet commands or noisy neural-network outputs must never corrupt a 2 kHz `@realtime` motor loop:

* **Zero-Heap Boundary Gate:** `parse` and `check` work directly on stack buffers or pre-pinned `StaticArena` slices (`memory: noHeap`).
* **Physical Unit Clamping:** Commands entering from cloud telemetry or an AI policy are parsed into unit-safe, range-checked records (`torqueCap: NewtonMeters limit 0.0.Nm..40.0.Nm`) *before* being pushed onto the wait-free SPSC ring feeding the servo controller.

---

## 8. Error Formatting

Validation errors are computed lazily—if parsing succeeds (the 99.9% hot path), zero error structures are allocated. On failure, `mulk.schema` provides three clean views:

* **`err.flatFields()`:** Flat key-value map (`{ "email": ["Invalid email format"], "maxRate": ["Must be between 1 and 1000"] }`) ready for frontend UI forms and HTTP 400 responses.
* **`err.tree()`:** Nested path structure preserving exact object/array indices (`items[2].torqueCap`).
* **`err.toAgentHint()`:** Compact JSON proof-violation summary formatted for LLM/MCP self-correction.

---

## 9. Implementation Roadmap (Aligned to `ROADMAP.md`)

| Milestone | `mulk.schema` Deliverable |
| :--- | :--- |
| **`v0.1-alpha-1` (Shipped)** | Compile-time `record` parser generation for JSON, `limit` range checks (`[E0317]`), `check`/`parse` with `maxBytes`/`maxDepth` DoS caps, `Email`/`Uuid`/`Url`/`Ipv4` formats, `ensure` cross-field invariants, `[REDACTED]` `secret` masking, and compile-time `toJsonSchema(T)`. |
| **`v0.1-alpha-2` (Shipped)** | Extended linear-time formats (`Hostname`, `Slug`, `MacAddress`, `IsoDate`, `SemVer`, `Port`), `allowUnknownFields` record modifier (`additionalProperties: true`), and `schemaAgentHint()` structured JSON self-correction hints. |
| **`v0.1-alpha-5` (Shipped)** | Zero-heap `@wire` binary validation (`MWIR:`), `from: env` / `from: form`, OpenAPI 3.1 export (`toOpenApiSchema`), `mulk.data` drivers, and `MulkMCP` native schema tooling. |