#!/usr/bin/env bash
# scripts/ci-changes.sh
# Decides how much CI a change needs and writes `code`, `docker` and `matrix`
# to $GITHUB_OUTPUT (or stdout when run locally).
#
# Inputs (environment):
#   EVENT     GitHub event name (pull_request, push, workflow_dispatch, ...)
#   BASE_SHA  base commit (PR base, or the commit before a push)
#   HEAD_SHA  head commit
#
# Matrix:
#   docs-only change          -> Linux x86_64 "docs" job (still reports the required check)
#   pull request with code    -> Linux x86_64 "full" + macOS "quick"
#   push / manual run         -> "full" on Linux x86_64, Linux arm64 and macOS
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

# Pushes to master and manual runs always exercise the container image.
if [ "$EVENT" != "pull_request" ] && [ "$code" = true ]; then
  docker=true
fi

if [ "$code" = false ]; then
  matrix='[{"os":"ubuntu-24.04","mode":"docs"}]'
elif [ "$EVENT" = "pull_request" ]; then
  matrix='[{"os":"ubuntu-24.04","mode":"full"},{"os":"macos-latest","mode":"quick"}]'
else
  matrix='[{"os":"ubuntu-24.04","mode":"full"},{"os":"ubuntu-24.04-arm","mode":"full"},{"os":"macos-latest","mode":"full"}]'
fi

{
  echo "code=$code"
  echo "docker=$docker"
  echo "matrix=$matrix"
} >> "$OUT"

echo "event=$EVENT code=$code docker=$docker" >&2
echo "matrix=$matrix" >&2
