# Request Intelligence System (`examples/request_intelligence_system`)

Standalone, production-grade **AI Safety, Zero-Trust Request Inspection & Cyberattack Prevention Framework** structured as an independent Mulk package ([`Mulk.toml`](Mulk.toml)).

- **Threat Model & Defense Architecture:** [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- **Polyglot Production Adoption Guide (TypeScript/Node, Python, Go, Rust, Java, Kubernetes/NGINX, MCP AI Agents, C ABI):** [docs/INTEGRATION.md](docs/INTEGRATION.md)

---

## Directory Layout

```text
examples/request_intelligence_system/
├── Mulk.toml                         # Standalone package manifest & zero-trust policy
├── README.md                         # Overview, layout & CLI workflows
├── config/
│   └── ris.env                       # Environment template (fail-closed thresholds & secret placeholders)
├── docs/
│   ├── ARCHITECTURE.md               # Threat research & 5-layer defense architecture
│   └── INTEGRATION.md                # Cross-language production adoption & rollout playbook
├── deploy/
│   ├── kubernetes-sidecar.yaml       # Hardened K8s read-only sidecar manifest
│   └── nginx-auth-request.conf       # NGINX pre-inspection auth_request gateway config
├── src/
│   ├── core/
│   │   └── models.mlk                # Verdicts, AttackVector, schemas, MUID blinding & risk math
│   ├── engine/
│   │   └── detectors.mlk             # 5-layer memory:noHeap / allow:[] inspection & VectorDB firewall
│   ├── storage/
│   │   └── ledger.mlk                # SQLite ACID + AEAD + SCITT + FIPS 204 ML-DSA-65 ledger
│   └── main.mlk                      # HTTP/MCP/A2A/WS/SSE defense gateway & 6-scenario runner
└── tests/
    └── integration_test.mlk          # Cross-module regression suite
```

---

## Quickstart Commands

```bash
# 1. Verify types, ownership, capabilities & taint separation across the package
mulk check examples/request_intelligence_system/src/main.mlk

# 2. Verify docstrings and `# Security` contracts
mulk doc --check examples/request_intelligence_system/src/core/models.mlk \
                 examples/request_intelligence_system/src/engine/detectors.mlk \
                 examples/request_intelligence_system/src/storage/ledger.mlk \
                 examples/request_intelligence_system/src/main.mlk

# 3. Run unit & cross-module integration tests
mulk test examples/request_intelligence_system

# 4. Run end-to-end 6-scenario defense gateway simulation
mulk run examples/request_intelligence_system/src/main.mlk

# 5. Run zero-trust capability & declassification audit
mulk audit --diag=json examples/request_intelligence_system/src/main.mlk

# 6. Project MCP / OpenAPI specs & serve production HTTP/WS/SSE gateway
mulk web mcp examples/request_intelligence_system/src/main.mlk
mulk serve examples/request_intelligence_system/src/main.mlk --port=8444
```
