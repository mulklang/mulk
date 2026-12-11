def count_primes(limit: int) -> int:
    count = 0
    for n in range(2, limit + 1):
        is_p = 1
        d = 2
        while d * d <= n:
            if n % d == 0:
                is_p = 0
                break
            d += 1
        count += is_p
    return count

def matmul_trace(n: int) -> float:
    size = n * n
    a = [0.0] * size
    b = [0.0] * size
    va, vb = 0.01, 0.02
    for idx in range(size):
        a[idx] = va
        b[idx] = vb
        va += 0.013
        if va > 0.97:
            va -= 0.97
        vb += 0.017
        if vb > 0.89:
            vb -= 0.89
    diag_sum = 0.0
    for i in range(n):
        acc = 0.0
        row_off = i * n
        for k in range(n):
            acc += a[row_off + k] * b[k * n + i]
        diag_sum += acc
    return diag_sum

primes = 0
mat_acc = 0.0
for r in range(24):
    primes += count_primes(250000 + r)
    mat_acc += sum(matmul_trace(160) for _ in range(12))
check = primes + (1 if mat_acc > 1000.0 else 0)
print(f"BENCH sum={check}")
