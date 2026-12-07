# Mulk Web & Continuum Fabric (`mulk-web-framework.md`)

* **Package Family:** `mulk.web` (`org.mulk/web`) and `mulk.http` (`org.mulk/http`)
* **Core Mission:** One unified, zero-GC, zero-trust web and network application framework engineered to run for decades (2027 to 2050+), seamlessly carrying data across **Physical AI, Autonomous Machines, IoT Nodes, Edge Relays, Cloud Infrastructure, and AI Data Pipelines**.
* **Design Lineage:** Fuses **FastAPI's** type-first developer ergonomics, **Fiber's** zero-allocation request recycling, **Axum's** macro-free extractors, **Cloudflare Pingora's** shared upstream pools and zero-downtime upgrades, and **Restate/Temporal's** durable execution—powered by Mulk's **Colorless Structured Concurrency** and **Zero-Trust Compilation**.

---

## 1. Why Mulk Needs a Unified Web Framework (Not Just Another REST Library)

Modern systems suffer from a costly **Protocol Tower of Babel**. Today, a single Physical AI or industrial company must stitch together five incompatible software stacks just to move one decision from a sensor to the cloud and back:

1. **On the Robot / Machine:** C++ and ROS 2 over DDS / CAN-FD.
2. **On IoT Gateways:** Embedded C or Go pushing MQTT / CoAP telemetry.
3. **For Live Video, Audio, and LiDAR:** Separate RTMP, HLS, or fragile WebRTC SFU meshes.
4. **In Cloud APIs & Data Pipelines:** Python (FastAPI), Go (Fiber), or Rust (Axum) glued to Redis, BullMQ, Kafka, and Postgres.
5. **For Autonomous AI Agents & Workflows:** Separate Temporal/Celery orchestrators plus hand-maintained MCP, A2A, and OpenAPI schemas.

Every boundary between those stacks adds serialization overhead, duplicated validation logic, security blind spots, and operational fragility.

**`mulk.web` collapses the entire Physical-to-Cloud continuum onto one semantic model.** Whether a payload originates from a 2 kHz robotic actuator ring, a battery-powered IoT gateway, a browser WebTransport session, an autonomous AI agent, or a cloud microservice, it uses the exact same Mulk `record`, `mulk.schema` validation rules, `allow:` capability sandbox, and `secret` taint guarantees.

| Legacy Stack Fragmentation | Unified `mulk.web` Solution |
| :--- | :--- |
| FastAPI (ergonomic, slow runtime, reflection overhead) | **Type-first `record` syntax** compiled ahead of time to zero-GC native code |
| Fiber (fast recycled context, GC pauses, slice-escape bugs) | **Per-Request Scratch Arena** with $O(1)$ reset and compile-time borrow safety |
| Axum (macro-free extractors, `async`/`Send` trait friction) | **Colorless structured concurrency** (`parallel`, `within`) with readable frontend errors |
| Separate WebRTC / RTMP / HLS media servers | **Native WebTransport & Media over QUIC (MOQT)** pub/sub tracks |
| Separate Temporal / BullMQ / Cron / Redis Lock plumbing | **Built-in `durable` endpoints & per-key virtual `actor`s** |
| Bolted-on WAF, Helmet, JWT, and OpenAPI plugins | **Secure-by-default engine**, post-quantum crypto agility, and build-time OpenAPI / MCP / A2A |

---

## 2. The Multi-Decade Survival Architecture (2027 to 2050+)

Frameworks like POSIX, SQL, and Erlang/OTP survive for 30+ years because they **freeze clean semantics and keep transports, cryptography, and compute hardware pluggable**. Web frameworks die every 5 to 8 years when they hardwire user code to one wire protocol (HTTP/1.1), one concurrency syntax (`async`/`await`), or one deployment model (long-lived Linux VMs).

`mulk.web` enforces strict separation across **three independent planes**:

* **Plane A — Frozen Semantic Core (`mulk.web.core`):** Tiny, zero-dependency abstractions for `endpoint`, `track`, `durable`, `actor`, `Message`, `Stream`, and `Capability`. Frozen at `v1.0` with a 20-year compatibility commitment.
* **Plane B — Pluggable Wire Projectors (`mulk.web.proto`):** Compiles the exact same Mulk handler into **HTTP/1.1**, **HTTP/2**, **HTTP/3 (QUIC)**, **WebTransport**, **Media over QUIC (MOQT)**, **MQTT 5 / CoAP**, **gRPC**, **MCP**, or **A2A** without duplicating business logic.
* **Plane C — Pluggable Compute Targets (`mulk.targets`):** Because Mulk concurrency is colorless and all I/O flows through explicit `allow:` tokens, one codebase compiles cleanly to four infrastructure eras:
  * **`--target=linux-native`:** Hybrid `io_uring` + NUMA shared pools for bare-metal cloud and telecom cores.
  * **`--target=wasm32-wasip3`:** WASI 0.3 / 0.3.1 Component Model (`wasi:http/service` and `middleware` worlds) for sub-millisecond edge functions and untrusted multi-tenant plugins.
  * **`--target=tee-enclave`:** Attested confidential computing enclaves for regulated finance, healthcare, and private AI.
  * **`--target=edge-robot`:** Static-arena, zero-heap embedded HTTP/MOQT server (`memory: noHeap`) for onboard robots, drones, and industrial IoT gateways.

---

## 3. Deep-Dive Systems Architecture (7-Layer Wire-to-Handler Engine)

Every request or stream flows through seven deterministic layers engineered for flat P99/P99.9 tail latency and zero garbage collection.

### Layer 1: Hybrid "Share-Mostly-Nothing" Execution Engine
Rigid thread-per-core designs (like classic NGINX) suffer from two real-world flaws: **"noisy neighbor" core skew** when heavy multiplexed streams pin to one core, and **fragmented upstream pools** forcing every worker core to open duplicate TLS/TCP connections to databases.

`mulk.web` adopts a three-plane hybrid runtime:

| Execution Plane | Architecture | Benefit |
| :--- | :--- | :--- |
| **Ingress I/O & Parsing** | **Executor-Per-Core** (pinned core, local scratch arena, local timer wheel) | Zero locks on socket framing, routing, and `mulk.schema` validation; maximum L1/L2 cache locality. |
| **Upstream Connection Pools** | **NUMA / CCD-Shared Lock-Free Pool** (Cloudflare Pingora model) | Maximizes TCP/TLS reuse to Postgres, Redis, Kafka, and upstream APIs while cutting CPU and RAM footprint. |
| **Heavy CPU / Compression / AI** | **Bounded Offload Pool** (explicit work-stealing queue) | Prevents a 20 MB streaming upload, Brotli compression job, or NPU inference call from stalling hundreds of sibling sockets. |

### Layer 2: `io_uring` Multishot & Linear Kernel Buffer Ownership
On Linux, `mulk.net` uses `io_uring` **multishot accept**, **multishot receive**, and **Provided Buffer Rings** (`PBUF_RING`) to eliminate per-packet syscall overhead:

* **Linear `@linear KernelBuf` Handles:** Kernel-provided buffer IDs are recycled continuously. In Mulk, incoming kernel buffers arrive as linear handles. Zero-copy header and body slices borrow lexically from that handle; once `returnToRing(take buf)` runs, `mulkc` proves at compile time that zero dangling references survive—eliminating cross-request data leaks.
* **Explicit Multishot Completion State:** Tracks `IORING_CQE_F_MORE` and `IORING_CQE_F_BUF_MORE` independently so overlapping reads and `ENOBUFS` truncation bugs are structurally prevented.
* **Automatic Seccomp & OS Fallback:** Hardened container profiles sometimes block `io_uring` syscalls. `mulk.net` probes kernel support at startup and falls back transparently to `epoll` (Linux), `kqueue` (macOS/BSD), or `IOCP` (Windows) with zero code changes.

### Layer 3: Per-Request Scratch Arena (Zero-GC Memory Model)
Each worker core owns a pre-allocated ring of fixed **Request Scratch Arenas** (default 64 KiB, configurable per route):

* Parsed headers, query slices, decoded `mulk.schema` records, and outbound response buffers allocate in $O(1)$ pointer-bump time.
* When the response flushes to the kernel, the arena resets in a single CPU instruction.
* Mulk's borrow checker (`read` / `edit`) guarantees no pointer into the Request Arena can ever escape into global state, caches, or background actors.

### Layer 4: Dual-Tier Compile-Time Router
Because `mulkc` inspects the complete route table at build time, routing incurs zero heap allocations and zero startup panics:

1. **Tier 1 — Compile-Time Minimal Perfect Hash:** Static routes (`/health`, `/v1/orders`, `/v1/auth/login`) compile into an $O(1)$ hash lookup plus constant-time byte check.
2. **Tier 2 — `.rodata` Compressed Radix Tree:** Dynamic routes (`/v2/fleet/{robotId}/live`, `/assets/{*path}`) compile into a read-only, cache-aligned radix tree baked directly into binary `.rodata` memory.
3. **Compile-Time Soundness:** Overlapping ambiguous routes and invalid extractor types fail during `mulk build` with plain-English fix suggestions.

### Layer 5: Composable Middleware & Capability Attenuation
* **Infrastructure Middleware:** Request IDs, zero-overhead OpenTelemetry spans (`mulk.otel`), compression, security headers, CORS, and token-bucket rate limiting run cleanly ahead of route dispatch.
* **Shrink-Only Capabilities (`allow:`):** Each route declares the exact resources it can touch (`allow: [db.only(tables: ["orders"]), net.only(host: "api.partner.com")]`). A public status route receives `allow: []` (pure compute). Undeclared I/O anywhere in the transitive call graph is a hard compile error.

### Layer 6: Macro-Free Extractors, `mulk.schema` & Compile-Time DI
* Route signatures declare typed inputs (`path`, `query`, `headers`, `body`, `auth`) backed directly by **`mulk.schema`**—compiling inline `limit` and `ensure` rules into branch-optimized SIMD parsers inside the Request Arena.
* **Compile-Time Dependency Injection & Lifespan:** Startup hooks open DB/broker pools once, request-scoped dependencies share transactions cleanly per request, circular dependencies fail at compile time, and `SIGTERM` drains in-flight tasks deterministically.

### Layer 7: Zero-Runtime-Cost Codegen Projections
From the exact same verified compiler AST, `mulk build` emits static artifacts with zero reflection cost:
* **OpenAPI 3.1** specifications (interactive `/docs` disabled by default in `--release` builds to prevent attacker reconnaissance).
* **Typed Client SDKs** for TypeScript, Dart/Flutter, Python, and Mulk.
* **MCP Tool Schemas** and **A2A Agent Cards** for autonomous AI interoperability.

---

## 4. Protocol Hardening: Killing Modern Zero-Day Classes by Construction

Recent protocol exploits—including HTTP/1.1 **"Funky Chunks"** smuggling, HTTP/2 **Rapid Reset** / **MadeYouReset**, and the **HTTP/2 Bomb** (`CVE-2026-49975`)—crippled legacy servers built on permissive parsers and decoupled stream lifecycles. `mulk.web` eliminates all four classes structurally:

### 4.1 Strict SIMD HTTP/1.1 Framing (Anti-Smuggling)
* Rejects duplicate `Content-Length`, simultaneous `Content-Length` + `Transfer-Encoding`, `obs-fold`, whitespace before colons, and bare CR/LF inside quoted chunk extensions with immediate `400 Bad Request`.
* Never assumes `GET`/`HEAD` requests lack a body (`CL.0` immunity).
* Immediately disables keep-alive and closes the TCP socket on any framing error to prevent connection poisoning.

### 4.2 HTTP/2 Phantom-Stream & Memory-Bomb Immunity
* **Lexical Concurrency Slot Accounting:** Every HTTP/2 stream owns its Mulk handler lexically. Receiving or emitting `RST_STREAM` cancels the handler and downstream DB queries immediately, **and the `SETTINGS_MAX_CONCURRENT_STREAMS` slot is not released until the backend task unwinds and drops its Request Arena**—making Rapid Reset and MadeYouReset Phantom Streams impossible.
* **Bounded Connection & HPACK Arenas:** Hard static memory ceilings (e.g., 64 KiB decompressed headers, max 100 headers) abort HPACK compression bombs with `ENHANCE_YOUR_CALM` before allocating extra memory.
* **Zero-Window Stall Watchdog:** Tears down Slowloris-style connections holding zero-byte receive windows past a strict timeout (default `5.s`).

### 4.3 HTTP/3 & QUIC Safety
* **Compiler-Gated 0-RTT Replay Protection:** QUIC 0-RTT early data is rejected (`425 Too Early`) on all mutating routes (`POST`, `PUT`, `PATCH`, `DELETE`) unless explicitly annotated `@idempotent` with an active anti-replay filter.
* **BBRv3 Congestion Control & CID Routing:** Encodes worker routing hints inside QUIC Destination Connection IDs so mobile robots, drones, and cellular IoT nodes migrate seamlessly between Wi-Fi, 5G, and satellite links without dropping sessions.
* **Mandatory TCP Fallback & ECH:** Automatically advertises `Alt-Svc` alongside HTTP/2 and HTTP/1.1 for UDP-blocked enterprise networks, with native Encrypted Client Hello (ECH) support.

---

## 5. Five Long-Horizon Capabilities (2027 to 2050+)

### 5.1 Post-Quantum & Crypto-Agile by Birth (NIST IR 8547 Ready)
With NIST IR 8547 (October 2026) formalizing the deprecation of RSA, ECDSA, and EdDSA after 2030 and prohibition after 2035, `mulk.web` decouples business code from cryptographic algorithms:

* Routes declare a **trust profile** (`crypto: .pqcHybrid` or `.cnsa2`), never raw hardcoded curves.
* `mulk.crypto` negotiates NIST-standardized **ML-KEM (FIPS 203)** for key establishment and **ML-DSA (FIPS 204)** / **SLH-DSA (FIPS 205)** for signatures—with zero-code fleet rotation via `Mulk.toml` when future standards arrive.
* Constant-time branchless verification (`secret` taint) blocks timing side-channels and harvest-now-decrypt-later exposure.

### 5.2 Real-Time Physical AI, Media & Multimodal Streams (`track` / MOQT)
Built natively on **WebTransport** and **IETF Media over QUIC Transport (MOQT)**—the content-agnostic pub/sub standard replacing fragmented RTMP + HLS + WebRTC stacks:

* **Four Native I/O Primitives:** Request/Response, Bidirectional Streams, Unreliable Datagrams (for real-time joystick/servo teleop), and **Named MOQT Tracks** (immutable cached objects forwarded by generic CDN relays).
* **One Pipe for Everything:** Carries live robot camera feeds, compressed LiDAR point clouds, IoT time-series telemetry, live voice/video, and **multimodal AI discrete token and continuous embedding streams** across browsers, edge relays, and cloud GPUs with sub-second latency and zero head-of-line blocking.

### 5.3 The Agent-Native Web Stack
Serves human browsers and autonomous AI agents as equal first-class citizens:

| Agent-Web Layer | Standard Alignment | Native `mulk.web` Feature |
| :--- | :--- | :--- |
| **Cryptographic Agent Auth** | **RFC 9421** HTTP Message Signatures & IETF **Web Bot Auth** | Built-in `AgentIdentity` extractor verifying signed requests and delegated owner scopes (replacing spoofable `User-Agent` and static API keys). |
| **Multi-Protocol Projection** | **MCP** (tools), **A2A** (Agent Cards), `Accept: text/markdown` | One `endpoint` definition serves JSON REST, MCP tools, A2A capabilities, and token-compact Markdown automatically. |
| **Tamper-Evident Receipts** | **SCITT** transparency logs | `@receipt` emits cryptographically signed execution receipts for high-stakes actions (payments, medical dispatch, robot actuation). |
| **Programmatic Metering** | **HTTP 402** budget negotiation | Declarative `price:` metadata returns machine-readable quotes so autonomous agents enforce spend limits before execution. |

### 5.4 Built-In Durable Execution & Virtual Actors
Eliminates fragile external chains of queues, distributed locks, cron daemons, and workflow orchestrators:

* **`durable endpoint`:** Every `step("name") { ... }` is journaled deterministically. If a node crashes mid-workflow, another server replays completed steps from storage and resumes without duplicating payments, emails, or robot commands.
* **Zero-RAM Hibernation (`waitSignal`):** Waiting hours or weeks for a human approval webhook, scheduled timer, or offline robot reconnection serializes state to disk with zero resident RAM/CPU and wakes instantly on arrival.
* **Per-Key Virtual `actor`:** Serializes concurrent updates for a single entity (a robot digital twin, an AI agent session, a tenant rate-limiter, or a customer ledger) with strongly consistent local storage.

### 5.5 Closing the 60% AI Security Gap (Non-Optional Secure Defaults)
Empirical 2026 security benchmarks demonstrated that AI coding agents generating Express, FastAPI, and Axum backends consistently omit headers, strict validation, CORS restrictions, and error sanitization—failing over 60% of production security checks. `mulk.web` flips every default so even minimal AI-generated services ship hardened:

* **7 Strict Security Headers** (`HSTS`, `CSP`, `X-Content-Type-Options`, `Frame-Options`, etc.) active automatically.
* **Deny-All CORS** by default; explicit origin allowlists required.
* **Strict `mulk.schema` Parsing:** Rejects unknown fields, enforces `maxBytes` and `maxDepth` DoS caps.
* **Mandatory `within:` Deadlines & Built-In Rate Limits** on every route.
* **`secret` Taint Through HTTP Boundaries:** Cookies, `Authorization` headers, and keys are typed `secret Text`; logging or leaking them in HTTP responses is a **compile error**.
* **Anti-BOLA Tenant Scoping:** Repository access requires a verified `OwnerScope(auth.orgId)` derived strictly from auth dependencies.
* **Zero-Downtime Upgrades (`--upgrade`):** Pingora-style Unix socket `SCM_RIGHTS` descriptor handoff transfers live listening sockets to the new binary with zero dropped SYN-queue packets, then drains in-flight requests cleanly.

---

## 6. End-to-End Physical AI to Cloud Examples (Pure `.mlk`)

### Example A: Onboard Robot / IoT Edge Publisher (Hard Real-Time Isolated)
Reads deterministic sensor frames from a 2 kHz `@realtime` wait-free SPSC ring and publishes them over **MOQT / WebTransport** or **MQTT 5** to edge relays and cloud AI pipelines—without ever leaking network jitter into the motor control loop.

```swift
// edge/robot_uplink.mlk
module robot.uplink

import mulk.web.{TrackPublisher, track}
import mulk.bus.{SpscRing, SensorFrame}
import std.units.{Radians, NewtonMeters}

@wire(endian: .little)
record TelemetryPacket {
    timestampNs: u64
    jointPos:    Radians
    torque:      NewtonMeters
    batteryPct:  u8 limit 0..100
}

// Network task runs off the @realtime core; reads exclusively from wait-free ring
task streamRobotToCloud
    allow:  [net.only(host: "relay.fleet.internal"), clock]
    crypto: .pqcHybrid
    memory: StaticArena(size: 256.KiB)
{
    let pub = TrackPublisher.connect(
        "moq://relay.fleet.internal/fleet/\(deviceId)",
        fallback: .mqtt5,
        auth:     secret deviceCert
    )

    // Publishes immutable binary objects onto named tracks; CDN relays fan out to cloud AI + dashboards
    for frame in motorTelemetryRing.drainLatest() {
        pub.publish(track: "kinematics", object: frame, priority: .realtime)
    }
}
```

### Example B: Cloud API, Data Pipelines & Live AI Streaming
Handles REST requests, validates strictly with `mulk.schema`, runs parallel Postgres + Redis checks with colorless concurrency, queues background BullMQ jobs, and streams SSE tokens with automatic disconnect cancellation.

```swift
// cloud/api.mlk
module cloud.api

import mulk.web.{Server, Router, endpoint, sse, HttpError}
import mulk.schema.{Email, Uuid}
import mulk.auth.{verifyToken}
import mulk.data.{Postgres, Redis, BullMQ}

record DispatchAgentRequest {
    operatorEmail: Email
    fleetId:       Uuid
    maxUnits:      Int limit 1..500
}

record DispatchResponse {
    jobId:  Uuid
    status: Text
}

route POST "/v1/fleet/dispatch"
    expose: [.http, .mcpTool]
    allow:  [db.scoped(to: auth.orgId), redis, queue]
    within: 2.s
    auth:   verifyToken(profile: .pqcHybrid)
    body:   DispatchAgentRequest (maxBytes: 16.KiB)
    ->      DispatchResponse or HttpError
{
    // Colorless structured concurrency: zero async/await, auto-cancels on timeout
    let (fleetReady, allowed) = parallel {
        db.queryBool("SELECT active FROM fleets WHERE id = \(body.fleetId)"),
        redis.checkLimit(key: "dispatch:\(auth.orgId)", max: 120, per: 60.s)
    }

    if !allowed    { fail HttpError.tooManyRequests() }
    if !fleetReady { fail HttpError.conflict("Fleet offline") }

    // Enqueue onto existing Redis/Valkey BullMQ pipeline for polyglot workers
    let jobId = queue.enqueue("fleet-missions", payload: body)
    return DispatchResponse(jobId: jobId, status: "queued")
}

route GET "/v1/fleet/{fleetId}/ai-stream"
    allow: [net, npu0]
    auth:  verifyToken(profile: .pqcHybrid)
    path:  { fleetId: Uuid }
{
    return sse.stream { out in
        for token in inferenceEngine.streamPlan(fleet: path.fleetId) {
            out.send(event: "plan", data: token)
        }
    }
}
```

### Example C: Durable Multi-Day Agent Dispatch with RFC 9421 Auth & SCITT Receipts
Survives server crashes, verifies cryptographic agent identity, hibernates at zero RAM while awaiting human approval, and emits a tamper-evident audit receipt.

```swift
// cloud/durable_mission.mlk
module cloud.missions

import mulk.web.{durable, endpoint, AgentIdentity, WebError}
import mulk.schema.{Uuid, Money}

record MissionRequest {
    robotId: Uuid
    goal:    Text limit 1..500
    budget:  Money
}

record MissionResult {
    missionId: Uuid
    approved:  Bool
}

durable endpoint POST "/v2/missions"
    expose:  [.http, .mcpTool, .a2a]
    crypto:  .pqcHybrid
    auth:    AgentIdentity (verify: .rfc9421)
    receipt: .scitt
    allow:   [db.scoped(to: auth.orgId), approvals, fleet]
    body:    MissionRequest
    ->       MissionResult or WebError
{
    let missionId = step("reserve-mission") {
        db.createPendingMission(body)
    }

    // Exceeds autonomous spend limit: hibernate to zero RAM until human approves
    if body.budget > auth.autoApproveLimit {
        let decision = waitSignal("approval:\(missionId)", within: 48.h)
            or fail WebError.timeout("Human approval window expired")

        if !decision.approved {
            return MissionResult(missionId: missionId, approved: false)
        }
    }

    step("activate-robot") {
        fleet.command(robot: body.robotId, mission: missionId)
    }

    return MissionResult(missionId: missionId, approved: true)
}
```

### Example D: Unified Server Bootstrap (Compiles to Bare Metal OR WASI 0.3)

```swift
// cmd/server.mlk
module app.main

import mulk.web.{Server, Router}

task main
    allow: [net, db, redis, queue, fleet, approvals, clock]
{
    // Compiles unchanged for:
    //   mulk build --target=linux-native   (Hybrid io_uring + NUMA pools)
    //   mulk build --target=wasm32-wasip3  (WASI 0.3 Edge Component)
    let app = Server.new(
        workers:      .allCores,
        requestArena: 64.KiB,
        crypto:       .pqcHybrid,
        openApiDocs:  .devOnly
    )
    .middleware([
        web.requestId(),
        web.otelTrace(),
        web.securityHeaders(.strict),
        web.cors(origins: ["https://console.mulklang.org"])
    ])
    .mount(Router.discover())

    app.listen(
        "0.0.0.0:443",
        protocols: [.http3, .webTransport, .moq, .http2, .http1]
    )
}
```

---

## 7. Internal Package Layout (`org.mulk/web`)

Modular packaging ensures an embedded robot shipping a 500 KB status/MOQT daemon and a cloud enterprise running full HTTP/3, Durable Actors, and OpenAPI/MCP share the same core with zero dead bloat:

```text
org.mulk/web/
├── core/            # Frozen v1.0 semantics: Endpoint, Track, Message, RequestArena (no-std capable)
├── transport/       # Hybrid io_uring PBUF_RING + NUMA shared pools + epoll/kqueue/IOCP fallback
├── proto/
│   ├── h1.mlk       # Strict SIMD HTTP/1.1 parser (anti-smuggling, anti-Funky-Chunks)
│   ├── h2.mlk       # Bounded-arena HPACK + Phantom-Stream-proof HTTP/2 state machine
│   ├── h3.mlk       # QUIC + BBRv3 + compiler-gated 0-RTT HTTP/3 engine
│   ├── moq.mlk      # IETF MOQT & WebTransport pub/sub tracks (media, LiDAR, multimodal AI streams)
│   └── iot.mlk      # MQTT 5 & CoAP binary projectors for constrained edge/IoT bridges
├── router/          # Compile-time Minimal Perfect Hash + .rodata Compressed Radix Tree
├── security/        # Default 7 headers, deny-all CORS, rate limiter, PQC profiles, error sanitizer
├── extract/         # mulk.schema bridge, secret auth extractors, OwnerScope anti-BOLA
├── agent/           # RFC 9421 Web Bot Auth, MCP server/tool mount, A2A Agent Cards, SCITT, HTTP 402
├── durable/         # Deterministic step journal, waitSignal zero-RAM hibernation, per-key virtual actors
├── targets/
│   ├── native.mlk   # Bare-metal Linux / macOS / Windows server runtime
│   ├── wasip3.mlk   # WASI 0.3 / 0.3.1 Component Model (wasi:http/service & middleware)
│   └── embedded.mlk # Static-arena noHeap server for robots & IoT MCUs
├── lifecycle/       # Pingora-style SCM_RIGHTS --upgrade socket handoff + graceful drain
└── codegen/         # Build-time OpenAPI 3.1, TypeScript/Dart/Python SDKs, MCP/A2A manifests
```

---

## 8. Phased Implementation Roadmap & Verification Benchmarks

Do not attempt to build HTTP/3, MOQT, WASI 0.3, and Durable Actors on Day 1. Build `mulk.web` in disciplined vertical slices synchronized with `ROADMAP.md`:

| Phase | Target Milestone | Core Deliverables | Exit Criteria / Proof Point |
| :--- | :--- | :--- | :--- |
| **Phase 1: Core Engine** | **`v0.3`** | `mulk.web.core`, Hybrid `io_uring`/`epoll`/`kqueue` transport, `@linear KernelBuf`, Per-Request Scratch Arena, strict SIMD HTTP/1.1, Dual-Tier Router. | Beat Go Fiber and match Rust Axum on plain HTTP/1.1 latency and memory stability with zero GC pauses. |
| **Phase 2: Secure APIs & Edge Bridge** | **`v0.5`** | `mulk.schema` extractors, non-optional secure defaults, `mulk.auth` (`secret`-tainted), `mulk.data` (Postgres/Redis/BullMQ/Kafka), SSE/WebSockets, MQTT 5 IoT bridge, `mulk test` in-memory client. | Pass 100% of automated API security checks out of the box; run live Robot $\rightarrow$ Cloud telemetry loop. |
| **Phase 3: Next-Gen Transport & Enterprise** | **`v1.0`** | Hardened HTTP/2 (bounded HPACK, Phantom-Stream proof), HTTP/3 (QUIC + BBRv3 + `@idempotent` 0-RTT), **WebTransport & MOQT**, `.pqcHybrid` TLS 1.3 (ML-KEM / ML-DSA), Pingora-style `--upgrade`, build-time OpenAPI 3.1 / SDK / MCP codegen. | Publish open **HttpArena** benchmark results (`json-tls`, `json-comp`, 20 MB streaming `upload`, HTTP/2, HTTP/3, WebSockets) plus sub-second robot LiDAR/video MOQT demo. |
| **Phase 4: 2030s Continuum & Scale** | **`v1.5` to `v2.0`** | Native **`durable` endpoints & virtual `actor`s**, **WASI 0.3** (`wasm32-wasip3`) component target, **RFC 9421** Agent Identity, **A2A**, **SCITT** receipts, HTTP 402 metering, and TEE enclave target. | Single `.mlk` service deploys identically to bare-metal `io_uring`, global WASI 0.3 edge nodes, and onboard robot hardware. |

---

## 9. Five Constitutional Longevity Laws (2027 to 2050+)

1. **Zero External Dependencies in `mulk.web.core`:** Every third-party dependency is a future abandonment or supply-chain risk. The core arenas, router, framing, and traits stay 100% pure Mulk.
2. **Protocol Adapters Live Strictly Outside the Core:** When HTTP/4 or post-QUIC transports arrive in the 2030s, adding a new projector in `proto/` upgrades every application without rewriting user handlers.
3. **Explicit Capabilities Over Global Magic:** Zero ambient singletons, thread-locals, or hidden reflection containers—guaranteeing seamless compilation to future sandboxes, WASI worlds, and confidential enclaves.
4. **Edition-Based Compatibility + `mulk fix`:** Services written in `edition = "2027"` compile cleanly alongside `edition = "2035"` modules in the exact same binary, backed by automated AST upgrades.
5. **Prove Performance on Real Workloads, Not Toy Benchmarks:** Gate every release against **HttpArena** multi-protocol workloads (TLS, compression, 20 MB uploads, HTTP/2, HTTP/3, WebSockets), HTTP smuggling/bomb fuzzers, and live Physical AI telemetry jitter tests.