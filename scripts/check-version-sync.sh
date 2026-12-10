#!/usr/bin/env bash
# scripts/check-version-sync.sh
# Fails if the release version is not the same everywhere RELEASING.md says it lives.
# The source of truth is `[workspace.package] version` in stage0/Cargo.toml.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

version="$(awk '
  /^\[workspace\.package\]/ { inpkg = 1; next }
  /^\[/                     { inpkg = 0 }
  inpkg && /^version[[:space:]]*=/ { gsub(/.*=[[:space:]]*"|".*/, ""); print; exit }
' stage0/Cargo.toml)"

if [ -z "$version" ]; then
  echo "check-version-sync: could not read [workspace.package] version from stage0/Cargo.toml" >&2
  exit 1
fi

fail=0
need() {
  # need <file> <fixed string> <description>
  if ! grep -qF -- "$2" "$1"; then
    echo "  MISMATCH $1: expected $3 ($2)" >&2
    fail=1
  fi
}

# Every workspace crate in Cargo.lock carries the workspace version.
while IFS= read -r crate_version; do
  if [ "$crate_version" != "$version" ]; then
    echo "  MISMATCH stage0/Cargo.lock: a mulk crate is at $crate_version; run 'cargo update --workspace'" >&2
    fail=1
  fi
done < <(awk '/^name = "mulk/ { getline; gsub(/version = "|"/, ""); print }' stage0/Cargo.lock)

need CITATION.cff               "version: \"$version\""           "CITATION.cff version"
need packaging/homebrew/mulk.rb "version \"$version\""            "Homebrew formula version"
need README.md                  "\`$version\`"                     "version in the key-facts table"
need llms.txt                   "Current version: $version"       "current version sentence"
need SECURITY.md                "v$version"                        "supported-versions table"
need ROADMAP.md                 "**\`v$version\`**"                "current public release line"
if ! grep -qF -- "## [v$version]" CHANGELOG.md && ! grep -qF -- "## [Unreleased]" CHANGELOG.md; then
  echo "  MISMATCH CHANGELOG.md: needs a '## [v$version]' or '## [Unreleased]' section" >&2
  fail=1
fi

if [ "$fail" -ne 0 ]; then
  echo "check-version-sync: FAIL (source of truth: stage0/Cargo.toml = $version; see RELEASING.md)" >&2
  exit 1
fi
echo "check-version-sync: PASS ($version)"
