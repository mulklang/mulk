function countPrimes(limit) {
  let count = 0;
  for (let n = 2; n <= limit; n++) {
    let isP = 1;
    for (let d = 2; d * d <= n; d++) {
      if (n % d === 0) {
        isP = 0;
        break;
      }
    }
    count += isP;
  }
  return count;
}

function matmulTrace(n) {
  const size = n * n;
  const a = new Array(size);
  const b = new Array(size);
  let va = 0.01, vb = 0.02;
  for (let idx = 0; idx < size; idx++) {
    a[idx] = va;
    b[idx] = vb;
    va += 0.013;
    if (va > 0.97) va -= 0.97;
    vb += 0.017;
    if (vb > 0.89) vb -= 0.89;
  }
  let diagSum = 0.0;
  for (let i = 0; i < n; i++) {
    let acc = 0.0;
    const rowOff = i * n;
    for (let k = 0; k < n; k++) {
      acc += a[rowOff + k] * b[k * n + i];
    }
    diagSum += acc;
  }
  return diagSum;
}

let primes = 0;
let matAcc = 0.0;
for (let round = 0; round < 24; round++) {
  primes += countPrimes(250000 + round);
  for (let rep = 0; rep < 12; rep++) {
    matAcc += matmulTrace(160);
  }
}
const check = primes + (matAcc > 1000.0 ? 1 : 0);
console.log(`BENCH sum=${check}`);
