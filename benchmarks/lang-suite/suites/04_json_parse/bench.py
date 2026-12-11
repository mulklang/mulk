import json
import time

payload = '{"user":{"id":42,"role":"admin","active":true,"tier":"enterprise"},"meta":{"region":"us-east-1","retries":3},"tags":["prod","mlk"]}'
iters = 2500000
t0 = time.perf_counter_ns()
acc = 0
for _ in range(iters):
    obj = json.loads(payload)
    acc += obj["user"]["id"] + obj["meta"]["retries"] + (1 if obj["user"]["active"] else 0) + len(obj["user"]["role"])
dt = time.perf_counter_ns() - t0
ops = (iters * 1e9) / max(dt, 1)
print(f"BENCH ns={dt} val={ops:.1f} unit=ops/s sum={acc}")
