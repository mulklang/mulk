#!/usr/bin/env bash
# scripts/setup-git-rules.sh
# Activates Mulk strict commit, push, branch, and pull rules in the local clone.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

chmod +x .githooks/pre-commit .githooks/commit-msg .githooks/pre-push \
  scripts/pre-push-check.sh scripts/check-version-sync.sh scripts/ci-deep.sh scripts/setup-git-rules.sh

git config --local core.hooksPath .githooks
git config --local pull.ff only
git config --local push.default simple
git config --local push.autoSetupRemote true
git config --local fetch.prune true
git config --local rebase.autoStash false
git config --local merge.conflictStyle zdiff3
git config --local commit.verbose true
git config --local transfer.fsckObjects true
git config --local fetch.fsckObjects true
git config --local receive.fsckObjects true
git config --local rerere.enabled true

echo "Mulk strict Git guardrails enabled:"
echo "  core.hooksPath      = $(git config --local core.hooksPath)"
echo "  pull.ff             = $(git config --local pull.ff)"
echo "  push.default        = $(git config --local push.default)"
echo "  push.autoSetupRemote= $(git config --local push.autoSetupRemote)"
echo "  fetch.prune         = $(git config --local fetch.prune)"
echo "  transfer.fsckObjects= $(git config --local transfer.fsckObjects)"
echo ""
echo "Active hooks: .githooks/{pre-commit,commit-msg,pre-push}"
