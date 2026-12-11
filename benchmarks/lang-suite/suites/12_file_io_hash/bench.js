const fs = require("node:fs");
const crypto = require("node:crypto");

const chunk = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n";
const payload = chunk.repeat(512);
const p = `/tmp/mulk_bench_io_js_${process.pid}.dat`;
try { fs.rmSync(p, { force: true }); } catch {}

const t0 = process.hrtime.bigint();
let acc = 0;
for (let i = 0; i < 2800; i++) {
  fs.writeFileSync(p, payload);
  const got = fs.readFileSync(p, "utf8");
  const dig = crypto.createHash("sha256").update(got).digest("hex");
  if (got.length === 32768 && dig.length === 64) {
    acc += got.length + dig.length;
  }
}
const dt = Number(process.hrtime.bigint() - t0);
try { fs.rmSync(p, { force: true }); } catch {}
const ops = (2800 * 1e9) / Math.max(dt, 1);
console.log(`BENCH ns=${dt} val=${ops.toFixed(1)} unit=files/s sum=${acc}`);
