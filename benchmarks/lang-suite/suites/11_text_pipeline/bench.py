import time

t0 = time.perf_counter_ns()
acc = 0
for r in range(1000):
    parts = [f"id={i},val={i * 7 + r}\n" for i in range(10000)]
    s = "".join(parts)
    acc += len(s)
    if "id=9999," in s:
        acc += 1
dt = time.perf_counter_ns() - t0
ops = 10000000.0 * 1e9 / max(dt, 1)
print(f"BENCH ns={dt} val={ops:.1f} unit=rows/s sum={acc}")
