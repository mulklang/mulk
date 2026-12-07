#!/usr/bin/env bash
set -euo pipefail

echo "=== Mulk Zero-Heap 2 kHz Loop + C Proxy Harness ==="
if command -v chrt >/dev/null 2>&1; then
  chrt -f 90 /tmp/mulk_bench_harness || /tmp/mulk_bench_harness
else
  /tmp/mulk_bench_harness
fi

if [ -x /tmp/ros2_2khz_node ] && [ -f /opt/ros/jazzy/setup.bash ]; then
  echo "=== Live ROS 2 Intra-Process C++ 2 kHz Node ==="
  # shellcheck disable=SC1091
  source /opt/ros/jazzy/setup.bash
  /tmp/ros2_2khz_node
fi
