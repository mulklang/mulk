const t0 = process.hrtime.bigint();
let acc = 0;
for (let r = 0; r < 1000; r++) {
  const parts = [];
  for (let i = 0; i < 10000; i++) {
    parts.push(`id=${i},val=${i * 7 + r}\n`);
  }
  const s = parts.join("");
  acc += s.length;
  if (s.includes("id=9999,")) acc += 1;
}
const dt = Number(process.hrtime.bigint() - t0);
const ops = (10000000 * 1e9) / Math.max(dt, 1);
console.log(`BENCH ns=${dt} val=${ops.toFixed(1)} unit=rows/s sum=${acc}`);
