import math
import time

pts = []
for i in range(200):
    if i == 17:
        v = (0.99, 0.10, 0.05, 0.0)
        pid = "vec_best"
    else:
        v = (0.90 - (i % 10) * 0.05, 0.10 + (i % 7) * 0.08, 0.05 + (i % 5) * 0.04, 0.02)
        pid = "vec_other"
    norm = math.sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2] + v[3]*v[3])
    pts.append((pid, "ai", v[0], v[1], v[2], v[3], norm))

qv0, qv1, qv2, qv3 = 0.99, 0.10, 0.05, 0.0
qn = math.sqrt(qv0*qv0 + qv1*qv1 + qv2*qv2 + qv3*qv3)

t0 = time.perf_counter_ns()
hits = 0
for _ in range(850000):
    best_s = -1e9
    best_id = ""
    for pid, tag, v0, v1, v2, v3, norm in pts:
        if tag != "ai":
            continue
        cos_s = (v0*qv0 + v1*qv1 + v2*qv2 + v3*qv3) / (norm * qn)
        if cos_s > best_s:
            best_s = cos_s
            best_id = pid
    if best_id == "vec_best":
        hits += 1

dot_acc = 0
for k in range(4000000):
    a = (k % 7) - 3
    b = (k % 5) - 2
    dot_acc += a * 3 + 2 * -1 + b * 4 + 1 * 2

dt = time.perf_counter_ns() - t0
ops = (4850000 * 1e9) / max(dt, 1)
print(f"BENCH ns={dt} val={ops:.1f} unit=ops/s sum={hits + dot_acc}")
