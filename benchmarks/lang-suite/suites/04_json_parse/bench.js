const payload = '{"user":{"id":42,"role":"admin","active":true,"tier":"enterprise"},"meta":{"region":"us-east-1","retries":3},"tags":["prod","mlk"]}';
const iters = 2500000;
const t0 = process.hrtime.bigint();
let acc = 0;
for (let i = 0; i < iters; i++) {
  const obj = JSON.parse(payload);
  acc += obj.user.id + obj.meta.retries + (obj.user.active ? 1 : 0) + obj.user.role.length;
}
const dt = Number(process.hrtime.bigint() - t0);
const ops = (iters * 1e9) / Math.max(dt, 1);
console.log(`BENCH ns=${dt} val=${ops.toFixed(1)} unit=ops/s sum=${acc}`);
