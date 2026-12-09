n = 20000
xs = []
mp = {}
for i in range(n):
    k = (i * 2654435761) % 100000007
    xs.append(k)
    mp[k] = i * 3 + 7

acc = 0
for q in range(40000):
    probe = xs[q % n]
    acc += mp.get(probe, 0)

for v in xs:
    acc += v % 97

print(f"BENCH sum={acc}")
