import hashlib
import os
import time

chunk = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n"
payload = (chunk * 512).encode("utf-8")
path = "/tmp/mulk_bench_io_py.dat"
if os.path.exists(path):
    os.remove(path)

t0 = time.perf_counter_ns()
acc = 0
for _ in range(2800):
    with open(path, "wb") as f:
        f.write(payload)
    with open(path, "rb") as f:
        got = f.read()
    dig = hashlib.sha256(got).hexdigest()
    if len(got) == 32768 and len(dig) == 64:
        acc += len(got) + len(dig)
dt = time.perf_counter_ns() - t0
if os.path.exists(path):
    os.remove(path)
ops = 2800.0 * 1e9 / max(dt, 1)
print(f"BENCH ns={dt} val={ops:.1f} unit=files/s sum={acc}")
