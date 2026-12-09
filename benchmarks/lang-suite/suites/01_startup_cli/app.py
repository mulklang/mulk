import sys
a1 = sys.argv[1] if len(sys.argv) > 1 else ""
a2 = int(sys.argv[2]) if len(sys.argv) > 2 else 0
v = a2 + len(a1) + len(sys.argv)
print(f"BENCH sum={v}")
