const crypto = require("node:crypto");

const hdr = '{"alg":"HS256","typ":"JWT"}';
const pay = '{"sub":"u1","role":"admin","exp":4102444800}';
const key = "bench-hmac-secret-key-2026";
const iters = 400000;
const t0 = process.hrtime.bigint();
let acc = 0;

for (let i = 0; i < iters; i++) {
  const signing = Buffer.from(hdr).toString("base64url") + "." + Buffer.from(pay).toString("base64url");
  const mac = crypto.createHmac("sha256", key).update(signing).digest();
  const tok = signing + "." + mac.toString("base64url");
  const idx = tok.lastIndexOf(".");
  const exp = crypto.createHmac("sha256", key).update(tok.slice(0, idx)).digest();
  const got = Buffer.from(tok.slice(idx + 1), "base64url");
  const dig = crypto.createHash("sha256").update(tok).digest();
  if (exp.length === got.length && crypto.timingSafeEqual(exp, got) && dig.length === 32) {
    acc++;
  }
}

const dt = Number(process.hrtime.bigint() - t0);
const ops = (iters * 1e9) / Math.max(dt, 1);
console.log(`BENCH ns=${dt} val=${ops.toFixed(1)} unit=ops/s sum=${acc}`);
