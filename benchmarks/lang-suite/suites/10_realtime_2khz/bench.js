const N = 200;
const periodNs = 500_000n;
const jit = [];
const t0 = process.hrtime.bigint();
let next = t0 + periodNs;
let i = 0;

function tick() {
  const actual = process.hrtime.bigint();
  const diff = actual >= next ? actual - next : next - actual;
  jit.push(Number(diff));
  next += periodNs;
  i++;
  if (i >= N) {
    const dt = Number(actual - t0);
    jit.sort((a, b) => a - b);
    const p99Us = jit[Math.floor((N - 1) * 0.99)] / 1000.0;
    console.log(`BENCH ns=${dt} val=${p99Us.toFixed(1)} unit=p99_us sum=${N}`);
    return;
  }
  const remMs = Number(next - process.hrtime.bigint()) / 1_000_000;
  setTimeout(tick, Math.max(0, remMs));
}

setTimeout(tick, 0.5);
