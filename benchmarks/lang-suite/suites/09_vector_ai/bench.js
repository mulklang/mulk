const pts = [];
for (let i = 0; i < 200; i++) {
  const v = i === 17
    ? [0.99, 0.10, 0.05, 0.0]
    : [0.90 - (i % 10) * 0.05, 0.10 + (i % 7) * 0.08, 0.05 + (i % 5) * 0.04, 0.02];
  const norm = Math.sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2] + v[3]*v[3]);
  pts.push({ id: i === 17 ? "vec_best" : "vec_other", tag: "ai", v, norm });
}
const qv = [0.99, 0.10, 0.05, 0.0];
const qn = Math.sqrt(qv[0]*qv[0] + qv[1]*qv[1] + qv[2]*qv[2] + qv[3]*qv[3]);

const t0 = process.hrtime.bigint();
let hits = 0;
for (let q = 0; q < 850000; q++) {
  let bestS = -1e9;
  let bestId = "";
  for (let i = 0; i < 200; i++) {
    const p = pts[i];
    if (p.tag !== "ai") continue;
    const dot = p.v[0]*qv[0] + p.v[1]*qv[1] + p.v[2]*qv[2] + p.v[3]*qv[3];
    const cosS = dot / (p.norm * qn);
    if (cosS > bestS) { bestS = cosS; bestId = p.id; }
  }
  if (bestId === "vec_best") hits++;
}
let dotAcc = 0;
for (let k = 0; k < 4000000; k++) {
  const a = (k % 7) - 3;
  const b = (k % 5) - 2;
  dotAcc += a * 3 + 2 * -1 + b * 4 + 1 * 2;
}
const dt = Number(process.hrtime.bigint() - t0);
const ops = (4850000 * 1e9) / Math.max(dt, 1);
console.log(`BENCH ns=${dt} val=${ops.toFixed(1)} unit=ops/s sum=${hits + dotAcc}`);
