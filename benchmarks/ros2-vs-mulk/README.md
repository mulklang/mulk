# 2 kHz Control Loop Benchmark (`ros2-vs-mulk`)

Compares Mulk's zero-heap, lock-free `every: 500.us` control loop ([mulk_2khz_loop.mlk](mulk_2khz_loop.mlk)) against both:
1. Local C/pthread heap+mutex pub/sub proxy ([harness.c](harness.c))
2. Live ROS 2 Jazzy intra-process C++ 2 kHz node ([ros2_2khz_node.cpp](ros2_2khz_node.cpp)) via [Dockerfile.ros2-bench](Dockerfile.ros2-bench)

## Local Host Run

```bash
cargo run --manifest-path stage0/Cargo.toml -p mulk_cli -- build --release benchmarks/ros2-vs-mulk/mulk_2khz_loop.mlk -o .mulk-cache/mulk_2khz_loop
clang -O3 -std=c17 -pthread benchmarks/ros2-vs-mulk/harness.c -lm -o .mulk-cache/bench_harness
./.mulk-cache/bench_harness
```

## Linux `PREEMPT_RT` + Live ROS 2 Docker Comparison

```bash
docker build -f benchmarks/ros2-vs-mulk/Dockerfile.ros2-bench -t mulk-ros2-bench .
docker run --rm --cap-add=SYS_NICE mulk-ros2-bench
```
