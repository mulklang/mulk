#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
PROJ="$ROOT/examples/nexus_edge_gateway"
MULK_BIN="${MULK_BIN:-$ROOT/stage0/target/release/mulk}"

if [ ! -x "$MULK_BIN" ]; then
  echo "error: mulk binary not found at $MULK_BIN" >&2
  exit 1
fi

cd "$ROOT"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/nexus_e2e_verify.XXXXXX")"
SRV_PID=""
cleanup() {
  if [ -n "$SRV_PID" ]; then
    kill "$SRV_PID" 2>/dev/null || true
    wait "$SRV_PID" 2>/dev/null || true
  fi
  rm -rf "$WORK"
}
trap cleanup EXIT

echo "=== 1/6 Static checks, fmt, strict lint, docs & lockfile ==="
"$MULK_BIN" fmt --check examples/nexus_edge_gateway/src/core/telemetry.mlk examples/nexus_edge_gateway/src/security/crypto_gate.mlk examples/nexus_edge_gateway/src/engine/anomaly_pipeline.mlk examples/nexus_edge_gateway/src/storage/wal_ledger.mlk examples/nexus_edge_gateway/src/main.mlk examples/nexus_edge_gateway/tests/e2e_test.mlk
"$MULK_BIN" check examples/nexus_edge_gateway/src/main.mlk
"$MULK_BIN" check examples/nexus_edge_gateway/tests/e2e_test.mlk
"$MULK_BIN" lint --strict examples/nexus_edge_gateway/src examples/nexus_edge_gateway/tests
"$MULK_BIN" doc --check examples/nexus_edge_gateway/src

echo "=== 2/6 Unit & integration tests on Stage-0 and Stage-2 ==="
"$MULK_BIN" --compiler=stage0 test examples/nexus_edge_gateway
"$MULK_BIN" --compiler=stage2 test examples/nexus_edge_gateway

echo "=== 3/6 Release build & native throughput run ==="
"$MULK_BIN" build --release examples/nexus_edge_gateway/src/main.mlk -o "$WORK/nexus_rel"
"$WORK/nexus_rel"

echo "=== 4/6 ASan + UBSan runtime safety verification ==="
"$MULK_BIN" --compiler=stage0 build examples/nexus_edge_gateway/src/main.mlk -o "$WORK/nexus_asan"
clang -std=c17 -fwrapv -O1 -g -fsanitize=address,undefined -fno-sanitize-recover=undefined \
  -I"$ROOT" -I"$ROOT/std" "$ROOT/.mulk-cache/main.c" -lm -lpthread -lsqlite3 -lcurl -lssl -lcrypto \
  -o "$WORK/nexus_asan_bin" 2>/dev/null \
  || clang -std=c17 -fwrapv -O1 -g -fsanitize=address,undefined -fno-sanitize-recover=undefined \
  -I"$ROOT" -I"$ROOT/std" "$ROOT/.mulk-cache/main.c" -lm -lpthread -lsqlite3 \
  -o "$WORK/nexus_asan_bin"
"$WORK/nexus_asan_bin" >/dev/null

echo "=== 5/6 OpenAPI 3.1 & MCP projections ==="
"$MULK_BIN" web openapi examples/nexus_edge_gateway/src/main.mlk | grep -q "/v1/telemetry/ingest"
"$MULK_BIN" web mcp examples/nexus_edge_gateway/src/main.mlk | grep -q "/v1/anomaly/score"

echo "=== 6/6 Live HTTP server E2E (auth fail-closed, schema, SSRF, WAL ingest) ==="
if NEXUS_JWT_SECRET="" JWT_SECRET="" "$MULK_BIN" serve examples/nexus_edge_gateway/src/main.mlk --port=0 --workers=1 >"$WORK/no_sec.out" 2>&1; then
  echo "FAIL: server started without JWT_SECRET" >&2
  exit 1
fi

export JWT_SECRET="nexus-edge-verify-jwt-secret-0123456789"
"$MULK_BIN" serve examples/nexus_edge_gateway/src/main.mlk --port=0 --workers=1 >"$WORK/srv.log" 2>&1 &
SRV_PID=$!

PORT=""
for _ in $(seq 1 80); do
  if grep -q "^MULK_SERVE_READY " "$WORK/srv.log"; then
    PORT="$(grep "^MULK_SERVE_READY " "$WORK/srv.log" | sed -n 's/.*port=\([0-9]*\).*/\1/p' | head -n 1)"
    [ -n "$PORT" ] && break
  fi
  sleep 0.1
done
if [ -z "$PORT" ]; then
  cat "$WORK/srv.log" >&2
  exit 1
fi

python3 - "$PORT" "$JWT_SECRET" << 'PYEOF'
import base64, hashlib, hmac, json, sys, urllib.error, urllib.request

port = int(sys.argv[1])
secret = sys.argv[2].encode()
base = f"http://127.0.0.1:{port}"

def b64u(b: bytes) -> str:
    return base64.urlsafe_b64encode(b).rstrip(b"=").decode()

hdr = b64u(json.dumps({"alg": "HS256", "typ": "JWT"}, separators=(",", ":")).encode())
pay = b64u(json.dumps({"sub": "rover-alpha", "exp": 1893456000}, separators=(",", ":")).encode())
sig = b64u(hmac.new(secret, f"{hdr}.{pay}".encode(), hashlib.sha256).digest())
jwt = f"{hdr}.{pay}.{sig}"

def req(method, path, body=None, token=None):
    headers = {}
    data = None
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    if token is not None:
        headers["Authorization"] = f"Bearer {token}"
    r = urllib.request.Request(base + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(r, timeout=5) as resp:
            return resp.status, resp.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()

s, b = req("GET", "/healthz")
assert s == 200 and '"tier":"production"' in b, (s, b)

s, b = req("GET", "/v1/stats")
assert s == 200 and '"frames":1000000' in b, (s, b)

s, b = req("POST", "/v1/telemetry/ingest", {"nodeId": "rover-1", "orgId": "acme", "tempMilliC": 41250, "callbackUrl": ""})
assert s == 401, (s, b)

s, b = req("POST", "/v1/telemetry/ingest", {"nodeId": "rover-1", "orgId": "acme", "tempMilliC": 41250, "callbackUrl": "http://[::ffff:a9fe:a9fe]/"}, token=jwt)
assert s == 403 and "SSRF_TARGET_BLOCKED" in b, (s, b)

s, b = req("POST", "/v1/telemetry/ingest", {"nodeId": "x", "orgId": "acme", "tempMilliC": 99999999, "callbackUrl": ""}, token=jwt)
assert s == 400, (s, b)

s, b = req("POST", "/v1/telemetry/ingest", {"nodeId": "rover-1", "orgId": "acme", "tempMilliC": 41250, "callbackUrl": "https://telemetry.example.org/hook"}, token=jwt)
assert s == 200 and '"verdict":"ALLOW"' in b and '"storedRecords":17' in b, (s, b)

s, b = req("POST", "/v1/anomaly/score", {}, token=jwt)
assert s == 200 and '"scoreMilli":2125' in b, (s, b)
print("LIVE_HTTP_E2E_OK")
PYEOF

echo "nexus_edge_gateway: ALL 6 VERIFICATION GATES PASSED"
