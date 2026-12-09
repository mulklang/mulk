# Mulk Real-World Language Benchmark Results

- **Host**: arm64 / Darwin (12 logical CPUs)
- **Timestamp**: 2026-12-09 17:50:42

## 08_parallel_sync — Multi-Core Parallel Fan-Out & Atomic Contention (8 workers)

| Runtime | p50 (ms) | p95 (ms) | p99 (ms) | Compile (ms) | Binary (KB) | Peak RSS (MB) | Throughput / Metric | Verification |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :--- |
| `mulk_c23` | 14.180 | 18.389 | 25.429 | 138.7 | 51.3 | 1.80 | 28208744.7 ops/s | 400000 |
| `c` | 18.115 | 22.341 | 23.695 | 64.3 | 33.0 | 1.77 | 19093078.8 ops/s | 400000 |
| `rust` | 14.484 | 18.126 | 19.034 | 1929.5 | 502.8 | 1.97 | 29050941.3 ops/s | 400000 |
| `go` | 14.254 | 20.108 | 22.495 | 181.4 | 2451.3 | 5.00 | 28421707.1 ops/s | 400000 |
| `python` | 88.591 | 89.975 | 90.008 | 0.0 | 0.7 | 15.58 | 4567772.2 ops/s | 400000 |
