#!/usr/bin/env bash
# scripts/ci-changes.sh
# Decides how much CI a change needs and writes `code`, `docker`, `linux` and `macos`
# to $GITHUB_OUTPUT (or stdout when run locally).
#
# Inputs (environment):
#   EVENT     GitHub event name (pull_request, push, workflow_dispatch, ...)
#   BASE_SHA  base commit (PR base; empty on nightly and manual runs)
#   HEAD_SHA  head commit
#
# `linux` is the list of runners for the full, sharded suite; `macos` is none, quick or full:
#   docs-only change          -> no test runners (the docs job runs instead)
#   pull request with code    -> Linux x86_64, macOS quick
#   nightly / manual run      -> Linux x86_64 and arm64, macOS full
set -euo pipefail

EVENT="${EVENT:-workflow_dispatch}"
BASE_SHA="${BASE_SHA:-}"
HEAD_SHA="${HEAD_SHA:-HEAD}"
OUT="${GITHUB_OUTPUT:-/dev/stdout}"

changed=""
if [ "$EVENT" = "pull_request" ] || [ "$EVENT" = "push" ]; then
  if [ -n "$BASE_SHA" ] && ! printf '%s' "$BASE_SHA" | grep -Eq '^0+$' \
     && git cat-file -e "${BASE_SHA}^{commit}" 2>/dev/null; then
    if [ "$EVENT" = "pull_request" ]; then
      changed="$(git diff --name-only "$BASE_SHA...$HEAD_SHA")"
    else
      changed="$(git diff --name-only "$BASE_SHA" "$HEAD_SHA")"
    fi
  else
    changed="__unknown__"
  fi
else
  changed="__unknown__"
fi

is_docs_path() {
  case "$1" in
    *.md|*.png|*.jpg|*.jpeg|*.svg|*.gif) return 0 ;;
    docs/*|book/*|course/*|LICENSE*|CITATION.cff|.github/ISSUE_TEMPLATE/*) return 0 ;;
    *) return 1 ;;
  esac
}

is_docker_path() {
  case "$1" in
    Dockerfile|.dockerignore|docker/*|scripts/install.sh|.github/workflows/ci.yml) return 0 ;;
    *) return 1 ;;
  esac
}

code=false
docker=false
if [ "$changed" = "__unknown__" ]; then
  code=true
  docker=true
else
  while IFS= read -r f; do
    if [ -z "$f" ]; then continue; fi
    if ! is_docs_path "$f"; then code=true; fi
    if is_docker_path "$f"; then docker=true; fi
  done <<< "$changed"
fi

# Nightly and manual runs always exercise the container image.
if [ "$EVENT" != "pull_request" ] && [ "$code" = true ]; then
  docker=true
fi

if [ "$code" = false ]; then
  linux='[]'
  macos=none
elif [ "$EVENT" = "pull_request" ]; then
  linux='["ubuntu-24.04"]'
  macos=quick
else
  linux='["ubuntu-24.04","ubuntu-24.04-arm"]'
  macos=full
fi

{
  echo "code=$code"
  echo "docker=$docker"
  echo "linux=$linux"
  echo "macos=$macos"
} >> "$OUT"

echo "event=$EVENT code=$code docker=$docker linux=$linux macos=$macos" >&2
