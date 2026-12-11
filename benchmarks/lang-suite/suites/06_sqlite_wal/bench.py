import os
import sqlite3
import time

path = "/tmp/mulk_bench_sq3_py.db"
for p in (path, f"{path}-wal", f"{path}-shm"):
    if os.path.exists(p):
        os.remove(p)

keys = [f"k{i}" for i in range(20)]
t0 = time.perf_counter_ns()
conn = sqlite3.connect(path)
cur = conn.cursor()
cur.execute("CREATE TABLE IF NOT EXISTS _mulk_kv (tbl TEXT NOT NULL, col_key TEXT NOT NULL, col_val TEXT NOT NULL, amount INTEGER NOT NULL DEFAULT 0);")
cur.execute("PRAGMA journal_mode=WAL;")
cur.execute("PRAGMA synchronous=NORMAL;")
cur.execute("CREATE INDEX IF NOT EXISTS idx_kv_key ON _mulk_kv(tbl, col_key);")
cur.execute("BEGIN;")
for i in range(100000):
    cur.execute("INSERT INTO _mulk_kv (tbl, col_key, col_val, amount) VALUES (?, ?, ?, ?);", ("items", keys[i % 20], "payload_val", i))
cur.execute("COMMIT;")
cnt = cur.execute("SELECT COUNT(*) FROM _mulk_kv WHERE tbl = ?;", ("items",)).fetchone()[0]
hits = 0
for q in range(50000):
    row = cur.execute("SELECT col_val FROM _mulk_kv WHERE tbl = ? AND col_key = ? ORDER BY rowid DESC LIMIT 1;", ("items", keys[q % 20])).fetchone()
    if row and row[0] == "payload_val":
        hits += 1
conn.close()
dt = time.perf_counter_ns() - t0
for p in (path, f"{path}-wal", f"{path}-shm"):
    if os.path.exists(p):
        os.remove(p)
total = cnt + hits
ops = (total * 1e9) / max(dt, 1)
print(f"BENCH ns={dt} val={ops:.1f} unit=ops/s sum={total}")
