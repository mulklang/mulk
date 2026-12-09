import time

N = 200
period = 0.0005
t0 = time.perf_counter_ns()
next_t = t0 + 500_000
jit = []

for _ in range(N):
    now = time.perf_counter_ns()
    if next_t > now:
        time.sleep((next_t - now) / 1e9)
    actual = time.perf_counter_ns()
    jit.append(abs(actual - next_t))
    next_t += 500_000

dt = time.perf_counter_ns() - t0
jit.sort()
p99_us = jit[int((N - 1) * 0.99)] / 1000.0
print(f"BENCH ns={dt} val={p99_us:.1f} unit=p99_us sum={N}")
