#!/usr/bin/env bash
# Reproducible Linux x86_64 runner for Mulk's cross-language benchmark suite (P1-30).
# On Linux x86_64 hosts it runs directly against stage0/target/release/mulk; on other
# hosts (e.g. macOS arm64) it launches an ubuntu:24.04 linux/amd64 Docker container
# when Docker is available.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT" || exit 1

if [[ "$(uname -s)" == "Linux" && "$(uname -m)" == "x86_64" ]]; then
  if [[ ! -x "$ROOT/stage0/target/release/mulk" ]]; then
    cargo build --manifest-path stage0/Cargo.toml --release -p mulk_cli
  fi
  exec python3 "$ROOT/benchmarks/lang-suite/run_all.py" "$@"
fi

if ! command -v docker >/dev/null 2>&1; then
  echo "error: non-x86_64 host and docker is not installed" >&2
  exit 1
fi

exec docker run --rm --platform linux/amd64 \
  -v "$ROOT:/workspace" \
  -w /workspace \
  ubuntu:24.04 bash -lc '
    set -euo pipefail
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq clang rustc cargo golang-go nodejs python3 libsqlite3-dev ca-certificates >/dev/null
    if [[ ! -x stage0/target/release/mulk ]]; then
      cargo build --manifest-path stage0/Cargo.toml --release -p mulk_cli
    fi
    python3 benchmarks/lang-suite/run_all.py "$@"
  ' _ "$@"
