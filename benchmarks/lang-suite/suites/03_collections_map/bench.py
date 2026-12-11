def run_round(r: int) -> int:
    n = 20000
    xs = []
    mp = {}
    for i in range(n):
        k = (i * 2654435761 + r) % 100000007
        xs.append(k)
        mp[k] = i * 3 + 7

    acc = 0
    for q in range(40000):
        probe = xs[q % n]
        acc += mp.get(probe, 0)

    for v in xs:
        acc += v % 97
    return acc

total = 0
for r in range(350):
    total += run_round(r)
print(f"BENCH sum={total}")
