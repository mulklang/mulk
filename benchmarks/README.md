# Mulk Benchmarks

- **[Cross-Language 12-Suite Benchmark (`lang-suite/`)](lang-suite/RESULTS.md):** Fair, statistically measured comparison across `mulk_c23`, `mulk_llvm`, C (`clang -O3`), Rust (`rustc -C opt-level=3 -C target-cpu=native`), Go, Bun, Node.js, and Python (median ± 95% CI over ≥20 runs / 5 HTTP loadgen rounds; zero errors on loopback HTTP; matched atomic memory orderings & genuine `rtP99JitterNs()` real-time jitter). Run locally via `python3 benchmarks/lang-suite/run_all.py` or on Linux x86_64 via [run_linux_x86_64.sh](lang-suite/run_linux_x86_64.sh).
- **[2 kHz Control Loop Benchmark (`ros2-vs-mulk/`)](ros2-vs-mulk/README.md):** Zero-heap `every: 500.us` loop comparison against a C/pthread proxy and a ROS 2 Jazzy C++ intra-process node under Linux `PREEMPT_RT`.
