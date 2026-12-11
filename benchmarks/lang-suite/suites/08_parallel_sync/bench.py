import threading
import time

lock = threading.Lock()
hits = 0

def worker(seed: int):
    global hits
    s = seed
    local_hits = 0
    for i in range(4000000):
        s += (i * 17) + 31
        if (i & 3) == 0:
            local_hits += 1
    # Note: per-op Python lock across 400k ops takes several seconds due to GIL; keep fair atomic-like lock granularity or full loop
    with lock:
        hits += local_hits

t0 = time.perf_counter_ns()
threads = [threading.Thread(target=worker, args=(i + 1,)) for i in range(8)]
for t in threads:
    t.start()
for t in threads:
    t.join()
dt = time.perf_counter_ns() - t0
ops = (hits * 1e9) / max(dt, 1)
print(f"BENCH ns={dt} val={ops:.1f} unit=ops/s sum={hits}")
