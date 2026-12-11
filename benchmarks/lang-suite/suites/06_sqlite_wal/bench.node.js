const { DatabaseSync } = require("node:sqlite");
const fs = require("node:fs");

const path = "/tmp/mulk_bench_sq3_node.db";
for (const p of [path, `${path}-wal`, `${path}-shm`]) fs.rmSync(p, { force: true });
const keys = Array.from({ length: 20 }, (_, i) => `k${i}`);

const t0 = process.hrtime.bigint();
const db = new DatabaseSync(path);
db.exec("CREATE TABLE IF NOT EXISTS _mulk_kv (tbl TEXT NOT NULL, col_key TEXT NOT NULL, col_val TEXT NOT NULL, amount INTEGER NOT NULL DEFAULT 0);");
db.exec("PRAGMA journal_mode=WAL;");
db.exec("PRAGMA synchronous=NORMAL;");
db.exec("CREATE INDEX IF NOT EXISTS idx_kv_key ON _mulk_kv(tbl, col_key);");

const ins = db.prepare("INSERT INTO _mulk_kv (tbl, col_key, col_val, amount) VALUES (?, ?, ?, ?);");
db.exec("BEGIN;");
for (let i = 0; i < 100000; i++) {
  ins.run("items", keys[i % 20], "payload_val", i);
}
db.exec("COMMIT;");

const cnt = db.prepare("SELECT COUNT(*) AS c FROM _mulk_kv WHERE tbl = ?;").get("items").c;
const sel = db.prepare("SELECT col_val FROM _mulk_kv WHERE tbl = ? AND col_key = ? ORDER BY rowid DESC LIMIT 1;");
let hits = 0;
for (let q = 0; q < 50000; q++) {
  const row = sel.get("items", keys[q % 20]);
  if (row && row.col_val === "payload_val") hits++;
}
db.close();
const dt = Number(process.hrtime.bigint() - t0);
for (const p of [path, `${path}-wal`, `${path}-shm`]) fs.rmSync(p, { force: true });
const total = cnt + hits;
const ops = (total * 1e9) / Math.max(dt, 1);
console.log(`BENCH ns=${dt} val=${ops.toFixed(1)} unit=ops/s sum=${total}`);
