# Releasing Mulk

This is the checklist maintainers follow for every Mulk release. Only maintainers listed in [MAINTAINERS.md](MAINTAINERS.md) may push release tags.

## Version numbers

Mulk follows [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).

| Stage | Version form | Example | Git tag |
| :--- | :--- | :--- | :--- |
| Alpha (APIs and syntax may change; default until explicitly promoted) | `0.1.0-alpha.N` | `0.1.0-alpha.5` | `v0.1.0-alpha.5` |
| Beta (feature-complete for the release, bug fixes only) | `0.1.0-beta.N` | `0.1.0-beta.1` | `v0.1.0-beta.1` |
| Release candidate | `0.1.0-rc.N` | `0.1.0-rc.1` | `v0.1.0-rc.1` |
| Stable | `MAJOR.MINOR.PATCH` | `0.1.0` | `v0.1.0` |

- Pre-release numbers use a **dot** (`alpha.5`), so tools sort `alpha.10` after `alpha.9`. The first public release, `v0.1.0-alpha-4`, predates this rule and keeps its original tag.
- Before `1.0.0`, any minor release may contain breaking changes. Every breaking change is listed under **Changed** or **Removed** in [CHANGELOG.md](CHANGELOG.md) with a migration note.
- Language editions (`edition = "2027"` in `Mulk.toml`) are **previews** until `1.0.0`. No edition carries a long-term-support promise before then.

## Where the version lives

`scripts/check-version-sync.sh` fails CI if these disagree. Update them together in the release pull request:

| File | What to change |
| :--- | :--- |
| `stage0/Cargo.toml` | `[workspace.package] version` (then run `cargo update --workspace` to refresh `stage0/Cargo.lock`) |
| `CHANGELOG.md` | Move **Unreleased** entries under a new `## [X.Y.Z] - YYYY-MM-DD` heading |
| `CITATION.cff` | `version` and `date-released` |
| `README.md` | Version in the key-facts table and the manual-download examples |
| `llms.txt` | "Current version" sentence |
| `SECURITY.md` | Supported-versions table |
| `ROADMAP.md` | "Current public release" line and the shipped-releases table |
| `packaging/homebrew/mulk.rb` | `version` and the three `sha256` values — **after** the release assets exist (step 6) |

## Steps

1. **Open a release branch** from an up-to-date `master`: `release/vX.Y.Z`.
2. **Bump the version** in every file in the table above (except the Homebrew checksums), and finish the changelog entry.
3. **Verify locally:**
   ```bash
   bash scripts/check-version-sync.sh
   bash scripts/pre-push-check.sh
   bash scripts/ci-deep.sh --ci
   ```
4. **Open a pull request** titled `chore(release): vX.Y.Z`. Merge it with squash once CI is green and a maintainer approves.
5. **Tag the merge commit on `master`** and push the tag. This starts the release workflow ([.github/workflows/release.yml](.github/workflows/release.yml)):
   ```bash
   git switch master && git pull
   git tag -a vX.Y.Z -m "Mulk vX.Y.Z"
   git push origin vX.Y.Z
   ```
6. **Check the published release** once the workflow finishes:
   - The release has a `.tar.gz` and `.sha256` for `aarch64-apple-darwin`, `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`, plus `amd64` and `arm64` `.deb` packages with `.sha256` files.
   - Each `.sha256` names its file exactly, so `shasum -a 256 -c` passes after download.
   - The README kickstart commands still print the outputs shown there; update the README if a message changed.
   - The one-line installer works on a clean macOS arm64 machine and in an `ubuntu:24.04` container:
     ```bash
     curl -fsSL https://raw.githubusercontent.com/mulklang/mulk/master/scripts/install.sh | bash
     ```
7. **Update Homebrew (human-reviewed):** `.github/workflows/release.yml` automatically renders and attaches `mulk.rb` to the release (no auto-PR). Run `bash scripts/update-homebrew-formula.sh --from-release X.Y.Z` (or download the attached `mulk.rb`), review the diff, and merge it into `packaging/homebrew/mulk.rb` in a follow-up `chore(release)` pull request.
8. **Announce** the release with a short summary and a link to its changelog section.

## If a release is broken

- Never move or reuse a published tag. Fix forward with a new patch or pre-release number.
- If the assets are dangerous (for example a security problem), mark the GitHub release as a pre-release or delete its assets, then publish a fixed version and note it in the changelog.
