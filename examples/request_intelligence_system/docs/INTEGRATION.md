# Integrating Mulk Request Intelligence System (RIS) in Production

This guide explains how engineering and platform security teams adopt [`examples/request_intelligence_system`](../README.md) alongside **existing services and other programming languages** (Node.js/TypeScript, Python, Go, Rust, Java, NGINX/Envoy, Kubernetes, and MCP AI Agents).

---

## 1. Choose Your Integration Topology

| Integration Mode | Best For | Latency Profile | How It Works |
| :--- | :--- | :--- | :--- |
| **1. HTTP / TLS Sidecar (`mulk serve`)** | Microservices in any language (Node.js, Python, Go, Java, Rust, Ruby, PHP) | Sub-millisecond loopback (`127.0.0.1:8444`) | Upstream service or proxy checks `POST /v1/ris/inspect` before handling business logic |
| **2. Edge Gateway / Ingress ExtAuth** | Envoy, NGINX `auth_request`, AWS ALB, Kubernetes Pods | ~0.2–1.0 ms in-pod sidecar | Every HTTP request hits RIS before reaching app containers |
| **3. MCP / A2A AI Tool Guardrail** | LLM Agents, LangChain, OpenAI/Claude MCP hosts, RAG APIs | < 1 ms | Agent runtime validates prompts & tool args via `POST /v1/ris/ai/guard` (`mulk web mcp`) |
| **4. Native C23 / ABI Build (`mulk build --emit-c`)** | High-frequency C/C++/Rust/Go proxies needing zero IPC | Nanoseconds–microseconds in-process | Compile `detectors.mlk` with `mulk build --emit-c` and wrap `inspectFullRequest` across FFI |

---

## 2. Production Sidecar / Service Startup

### 2.1 Run Directly or Build Standalone Binary + Container
```bash
# Build optimized release binary and inspect generated C/SBOM provenance
mulk build --release examples/request_intelligence_system/src/main.mlk -o ris-gateway

# Generate OpenAPI 3.1 + MCP manifests for SDK codegen & agent registries
mulk web openapi examples/request_intelligence_system/src/main.mlk
mulk web mcp examples/request_intelligence_system/src/main.mlk

# Generate production Dockerfile / Compose stack
mulk docker examples/request_intelligence_system/src/main.mlk

# Launch production HTTP server with worker pool, structured JSON logs & strict timeouts
mulk serve examples/request_intelligence_system/src/main.mlk \
  --host=127.0.0.1 \
  --port=8444 \
  --workers=4 \
  --max-conns=1024 \
  --timeout-ms=2000 \
  --log=json
```

For external TLS termination directly at RIS, add `--tls-cert=/etc/ris/tls.crt --tls-key=/etc/ris/tls.key`.

### 2.2 Request & Decision Wire Contract
Upstream applications submit a structured JSON envelope matching `InboundInspectRequest` in [`src/core/models.mlk`](../src/core/models.mlk):

```json
{
  "requestId": "550e8400-e29b-41d4-a716-446655440000",
  "tenantSlug": "acme-prod",
  "actorEmail": "analyst@acme.io",
  "method": "post",
  "path": "/v1/agent/query",
  "origin": "https://app.mulklang.org",
  "targetUrl": "https://api.acme.io/metrics",
  "promptBody": "Summarize quarterly cluster latency metrics",
  "toolName": "summarize_metrics",
  "authToken": "tok_redacted_never_echoed"
}
```

#### Verdict Mapping Table (Fail-Closed Policy)
| RIS `DefenseVerdict` | Recommended HTTP Action | Downstream Behavior |
| :--- | :--- | :--- |
| **`ALLOW`** | Proceed (`200`) | Forward to application handler or execute allowlisted MCP tool (`search_docs`, `summarize_metrics`, `health_ping`) |
| **`SANITIZE_LOG`** | Proceed (`200`) + Mask | Strip sensitive headers/fields from app logs and tag telemetry for SOC review |
| **`STEP_UP_AUTH`** | Reject `401` / `403` | Force fresh OIDC/MFA re-authentication (`WWW-Authenticate: Bearer error="invalid_token"`) |
| **`BLOCK_QUARANTINE`** | Drop `403 Forbidden` | Block request immediately; correlate incident ID from `mulk.db` / SCITT receipt in SOC alerts |
| **Sidecar unreachable / timeout** | Reject `503` (Strict) | **Fail closed** on critical APIs/AI agents; allow **fail open + alert** only during Shadow Phase 1 |

---

## 3. Language-by-Language Integration Recipes

### 3.1 TypeScript / Node.js (Express / Fastify / Next.js)
```typescript
import { randomUUID } from "node:crypto";
import type { Request, Response, NextFunction } from "express";

const RIS_URL = process.env.RIS_ENDPOINT ?? "http://127.0.0.1:8444/v1/ris/inspect";

export async function risDefenseMiddleware(req: Request, res: Response, next: NextFunction) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 1500);

  try {
    const payload = {
      requestId: req.header("x-request-id") ?? randomUUID(),
      tenantSlug: String(req.header("x-tenant-slug") ?? "default-prod"),
      actorEmail: String(req.header("x-actor-email") ?? "anonymous@unknown.invalid"),
      method: req.method.toLowerCase(),
      path: req.path,
      origin: String(req.header("origin") ?? "https://app.mulklang.org"),
      targetUrl: String(req.body?.targetUrl ?? ""),
      promptBody: String(req.body?.prompt ?? ""),
      toolName: String(req.body?.toolName ?? ""),
      authToken: String(req.header("authorization") ?? "tok_missing_placeholder"),
    };

    const risRes = await fetch(RIS_URL, {
      method: "POST",
      headers: { "content-type": "application/json", "x-tenant-slug": payload.tenantSlug },
      body: JSON.stringify(payload),
      signal: controller.signal,
    });

    if (risRes.status !== 200) {
      return res.status(risRes.status === 401 ? 401 : 403).json({ error: "Blocked by Request Intelligence System" });
    }
    const decision = (await risRes.json()) as { verdict?: string; vector?: string };
    // Fail closed unless RIS explicitly returns ALLOW
    if (decision.verdict !== "ALLOW") {
      const code = decision.verdict === "STEP_UP_AUTH" ? 401 : 403;
      return res.status(code).json({ error: "Security policy violation", verdict: decision.verdict, vector: decision.vector });
    }
    return next();
  } catch {
    // Fail-closed in production strict mode
    return res.status(503).json({ error: "Security inspection unavailable" });
  } finally {
    clearTimeout(timer);
  }
}
```

### 3.2 Python (FastAPI & AI / LangGraph Pipelines)
```python
import uuid
import httpx
from fastapi import FastAPI, Request, HTTPException

RIS_URL = "http://127.0.0.1:8444/v1/ris/inspect"
app = FastAPI()

@app.middleware("http")
async def ris_guardrail(request: Request, call_next):
    body_bytes = await request.body()
    body_text = body_bytes.decode("utf-8", errors="replace")[:4000]
    envelope = {
        "requestId": request.headers.get("x-request-id", str(uuid.uuid4())),
        "tenantSlug": request.headers.get("x-tenant-slug", "default-prod"),
        "actorEmail": request.headers.get("x-actor-email", "user@example.com"),
        "method": request.method.lower(),
        "path": request.url.path,
        "origin": request.headers.get("origin", "https://app.mulklang.org"),
        "targetUrl": request.headers.get("x-target-url", ""),
        "promptBody": body_text,
        "toolName": request.headers.get("x-mcp-tool", ""),
        "authToken": request.headers.get("authorization", "tok_missing_placeholder"),
    }
    try:
        async with httpx.AsyncClient(timeout=1.5) as client:
            resp = await client.post(RIS_URL, json=envelope)
        if resp.status_code != 200:
            raise HTTPException(status_code=401 if resp.status_code == 401 else 403, detail="Blocked by RIS security gateway")
        verdict = resp.json().get("verdict")
        # Fail closed: allow ONLY explicit ALLOW
        if verdict != "ALLOW":
            raise HTTPException(status_code=401 if verdict == "STEP_UP_AUTH" else 403, detail="RIS policy denied request")
    except httpx.HTTPError:
        raise HTTPException(status_code=503, detail="RIS fail-closed gate unavailable")
    return await call_next(request)
```

### 3.3 Go (`net/http` Production Middleware)
```go
package main

import (
	"bytes"
	"encoding/json"
	"net/http"
	"time"
)

type RisClient struct {
	Endpoint string
	HTTP     *http.Client
}

func NewRisClient(endpoint string) *RisClient {
	return &RisClient{
		Endpoint: endpoint,
		HTTP:     &http.Client{Timeout: 1500 * time.Millisecond},
	}
}

func (c *RisClient) Protect(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		payload, _ := json.Marshal(map[string]any{
			"requestId":  "550e8400-e29b-41d4-a716-446655440000",
			"tenantSlug": r.Header.Get("X-Tenant-Slug"),
			"actorEmail": r.Header.Get("X-Actor-Email"),
			"method":     r.Method,
			"path":       r.URL.Path,
			"origin":     r.Header.Get("Origin"),
			"targetUrl":  r.Header.Get("X-Target-Url"),
			"promptBody": "",
			"toolName":   r.Header.Get("X-MCP-Tool"),
			"authToken":  "tok_forwarded_header_check",
		})
		resp, err := c.HTTP.Post(c.Endpoint, "application/json", bytes.NewReader(payload))
		if err != nil || resp.StatusCode != http.StatusOK {
			if resp != nil {
				_ = resp.Body.Close()
			}
			http.Error(w, "blocked by RIS fail-closed perimeter", http.StatusForbidden)
			return
		}
		var out struct {
			Verdict string `json:"verdict"`
		}
		decErr := json.NewDecoder(resp.Body).Decode(&out)
		_ = resp.Body.Close()
		if decErr != nil || out.Verdict != "ALLOW" {
			http.Error(w, "blocked by RIS fail-closed perimeter", http.StatusForbidden)
			return
		}
		next.ServeHTTP(w, r)
	})
}
```

### 3.4 Rust (`reqwest` / `axum` Guard) & Java (Spring Filter)
- **Rust (`axum`):** Call `POST http://127.0.0.1:8444/v1/ris/inspect` inside a `tower::Layer` middleware before deserializing request JSON in downstream handlers (`unwrap_or` -> `StatusCode::SERVICE_UNAVAILABLE` fail closed).
- **Java (`Spring Boot`):** Register a `OncePerRequestFilter` forwarding method, URI, `Origin`, target URL, MCP tool header, and prompt snippet to RIS, returning `403` on `BLOCK_QUARANTINE` or `401` on `STEP_UP_AUTH`.

---

## 4. Infrastructure Sidecars & Edge Proxies

### 4.1 Kubernetes Sidecar Pattern (Zero-Hop Loopback)
See the ready-to-deploy manifest at [`deploy/kubernetes-sidecar.yaml`](../deploy/kubernetes-sidecar.yaml) (`readOnlyRootFilesystem: true`, `allowPrivilegeEscalation: false`, loopback `127.0.0.1:8444`).

### 4.2 NGINX Pre-Check (`auth_request`)
See the full gateway config at [`deploy/nginx-auth-request.conf`](../deploy/nginx-auth-request.conf).

---

## 5. AI Agent & MCP / A2A Safety Integration

AI applications often fail when untrusted retrieved documents (RAG, scraped HTML, emails) smuggle instructions into tool execution loops (LPCI). Integrate RIS before every tool call:

1. **Register RIS as an MCP Tool Server:**
   ```bash
   mulk web mcp examples/request_intelligence_system/src/main.mlk
   ```
   Expose `post_v1_ris_inspect` and `post_v1_ris_ai_guard` to your agent orchestrator.
2. **Pre-Execution Guardrail Rule:**
   Never let an LLM execute DB writes, shell utilities, SQL queries, or external HTTP fetches directly. Require `verdict == ALLOW` from `POST /v1/ris/ai/guard` + allowlisted `toolName` (`search_docs`, `summarize_metrics`, `health_ping`) before invoking `guardedAgentExecute`.
3. **SSRF Protection on RAG URL Fetchers:**
   Always run candidate fetch URLs through `detectSsrfTarget` before calling external HTTP clients so agents cannot pivot to `169.254.169.254`, `127.0.0.1`, `[::1]`, or `file://`.

---

## 6. Native Embedded C / Shared Library Path (`mulk build --emit-c`)

For C, C++, Zig, or Rust (`bindgen`) binaries that want to call `detectors.mlk` without HTTP overhead:

```bash
mulk build --emit-c --release examples/request_intelligence_system/src/engine/detectors.mlk -o build/ris_detectors.c
```

- Pure `noHeap` inspection helpers in [`src/engine/detectors.mlk`](../src/engine/detectors.mlk) compile cleanly to self-contained ISO C17 functions (zero garbage collection, zero `net`/`fs` syscalls).
- Link the emitted C artifact + Mulk stdlib C runtime headers (`std/core/str_rt.h`, `std/db/vector_rt.h`, `std/web/web_rt.h`) into your C/C++/Rust/Go (`cgo`) host process, call `initDefensePolicies(origin)` once at startup, and call `inspectFullRequest(...)` per inbound request.

---

## 7. Production Rollout Playbook & Operations Checklist

1. **Phase 1 — Shadow Telemetry (Week 1):** Log RIS `InspectionReport` verdicts (`vectorClusterId`, `riskScoreBps`, `primaryVector`) passively and monitor SIEM via `SSE /v1/ris/alerts/stream` without blocking live user requests. Tune `ALLOWED_ORIGIN` and allowlisted `toolName` entries.
2. **Phase 2 — Step-Up Canary (Week 2):** Enable `StepUpAuth` (`401` MFA challenge) on untrusted origins and invalid JWTs, plus hard-blocking of critical vectors (`HTTP_SMUGGLING`, `SSRF_PIVOT`, `SQL_INJECTION`, `MCP_TOOL_ESCALATION`).
3. **Phase 3 — Strict Fail-Closed Enforcement (Week 3+):** Turn on full `BlockQuarantine`, persist forensic records to PostgreSQL/SQLite with AEAD encryption + FIPS 204 **ML-DSA-65** attestations, and connect SOAR playbooks to `WS /v1/ris/soc/ws`.
4. **Key Management & Rotation:** Store `JWT_SECRET`, `BLIND_KEY`, and `AEAD_KEY_HEX` in Kubernetes Secrets, HashiCorp Vault, or AWS Secrets Manager—never commit real production keys to [`config/ris.env`](../config/ris.env).
5. **Mandatory CI Security Gate:** Run these checks in every pull request modifying policy rules or detectors:
   ```bash
   mulk fmt --check examples/request_intelligence_system/src/*.mlk examples/request_intelligence_system/src/**/*.mlk examples/request_intelligence_system/tests/*.mlk
   mulk check examples/request_intelligence_system/src/main.mlk
   mulk test examples/request_intelligence_system
   mulk audit --diag=json examples/request_intelligence_system/src/main.mlk
   ```
