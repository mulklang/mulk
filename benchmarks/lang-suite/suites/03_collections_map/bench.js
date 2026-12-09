const n = 20000;
const xs = [];
const mp = new Map();
for (let i = 0; i < n; i++) {
  const k = (i * 2654435761) % 100000007;
  xs.push(k);
  mp.set(k, i * 3 + 7);
}
let acc = 0;
for (let q = 0; q < 40000; q++) {
  const probe = xs[q % n];
  acc += mp.get(probe) || 0;
}
for (let i = 0; i < xs.length; i++) {
  acc += xs[i] % 97;
}
console.log(`BENCH sum=${acc}`);
