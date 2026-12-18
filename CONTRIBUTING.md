# Contributing to Mulk

Thank you for helping build **Mulk** (`.mlk`). Because Mulk enforces compile-time safety, real-time determinism, and zero-trust guarantees, every change must keep code, tests, compiler diagnostics, IDE tooling, and documentation in strict synchronization.

---

## 1. Strict Branch, Pull, Commit & Push Rules

Enable the local repository guardrails once per clone (required before making commits):

```bash
bash scripts/setup-git-rules.sh
```

### Branch Rules
- Never work directly on `master` or `main`. Always branch from an up-to-date `master` with lowercase slugs:
  - `feat/<topic>` — new language feature, stdlib API, CLI flag, or backend capability
  - `fix/<topic>` — compiler, runtime, portability, or soundness bug fix
  - `docs/<topic>` — handbook, spec/RFC, docstring, or example updates
  - `test/<topic>` — standalone test or harness hardening
  - `refactor/<topic>` / `perf/<topic>` — internal cleanup or verified speedup
  - `rfc/<number>-<topic>` — new language design RFC in `spec/rfcs/`
  - `ci/<topic>`, `build/<topic>`, `chore/<topic>`, or `release/<version>` — CI, packaging, maintenance, or release cut
- Detached `HEAD`, bare names (`wip`, `tmp`, `test`), and direct commits on `master`/`main` are blocked by `.githooks/pre-commit`.

### Pull & Sync Rules
- **Fast-forward only (`pull.ff = only`):** Never create accidental merge-bubble commits on `git pull`. `scripts/setup-git-rules.sh` configures `pull.ff=only` and `fetch.prune=true`.
- Keep your branch linear on top of `master`:
  ```bash
  git fetch origin --prune
  git rebase origin/master
  ```
- If `git pull` stops because your local branch diverged, inspect `git status` and explicitly rebase (`git pull --rebase`) rather than merging.

### Commit Rules (Conventional Commits + Clean Diffs)
Format commit titles as `<type>(<scope>): <imperative summary>` (`<= 72` chars total; enforced by `.githooks/commit-msg` and `.github/workflows/pr-title.yml`):
- `feat(sema): enforce effect rows on closure parameters`
- `fix(std/db): sanitize savepoint identifiers in sqlite driver`
- `docs(spec): define //! and /// docstring rules in spec/01`
- `test(rover): add negative proof n103 for moved channel`
- `ci(deep): validate relative markdown links and snippets`

Allowed types: `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `ci`, `build`, `chore`, `rfc`, `revert`.
- Placeholder titles (`wip`, `tmp`, `fixup!`, `squash!`, `amend!`), empty messages, merge conflict markers, `.mulk-cache/` / `stage0/target/` / build artifacts, files `> 2 MiB`, and private-key/secret patterns are rejected automatically on commit by `.githooks/pre-commit`.
- Staged `.mlk` files must pass `mulk fmt --check`, staged `std/*/*.h` headers must compile under `-std=c17 -Wall -Wextra -Werror` (`+ -DMULK_NO_HEAP`), and version bumps must pass `scripts/check-version-sync.sh`.

### Push & Tag Rules
- Push **only** from a clean working tree on a valid feature/fix/docs/ci/release branch (`.githooks/pre-push` blocks pushes with uncommitted tracked edits).
- **No direct pushes to `master`/`main`, no branch deletions on protected refs, and no non-fast-forward (`--force`) pushes** on `master`, `main`, `release/*`, `docs/*`, or existing branches.
- **Immutable release tags:** Never move, overwrite, or delete an existing `v*` tag (`RELEASING.md`). Release tags must point to commits already reachable from `origin/master`.
- `.githooks/pre-push` automatically runs `bash scripts/pre-push-check.sh` before any commit leaves your machine.
- GitHub Rulesets for `master` and `v*` tags live in [`.github/rulesets/master-protection.json`](.github/rulesets/master-protection.json) and [`.github/rulesets/tag-protection.json`](.github/rulesets/tag-protection.json), enforced alongside [`.github/workflows/git-policy.yml`](.github/workflows/git-policy.yml).

---

## 2. Zero-Drift Change Impact Matrix

Never leave partial updates behind. Before opening a PR or pushing, update **every affected layer** from the matrix below:

| When your change touches… | You MUST also update… |
| :--- | :--- |
| **Language syntax, types, memory, or semantics** | `spec/01`–`05` or a new RFC in `spec/rfcs/`, `stage0/ast` + `fmt` + `parser` + `sema` + backends (`c23` & `llvm`), positive `tests/*.mlk`, negative proof(s) in `examples/guarantee_rover/negative/*.mlk.neg` + `verify.sh`, `stage0/cli/tests/architect_probes.rs`, `editors/vscode-mulk/syntaxes/` + `editors/tree-sitter-mulk/queries/highlights.scm`, `editors/vscode-mulk/` version bump + `changelogs.md`, [SKILLS.md](SKILLS.md), [docs.md](docs.md), [CHANGELOG.md](CHANGELOG.md). |
| **Compiler or linter diagnostic (`E0xxx`, `DB0x`, `L0xxx`)** | [docs.md](docs.md) §8.2, [SKILLS.md](SKILLS.md) §5, [course/diagnostic-bank.md](course/diagnostic-bank.md), quick-fix/hover metadata in `stage0/lsp/src/intel.rs`, and `editors/vscode-mulk/` version bump + `changelogs.md`. |
| **CLI subcommand or flags (`stage0/cli/`)** | [README.md](README.md), [docs.md](docs.md) §8.1, `stage0/cli/src/main.rs` `--help`, and `editors/vscode-mulk/` (`package.json` command/activation/menu + `extension.js` handler + version bump + `changelogs.md` + `README.md`), plus [CHANGELOG.md](CHANGELOG.md). |
| **Standard library (`std/*/*.mlk` & `std/*/*.h`)** | `//!` module & `///` item docstrings in `.mlk`, `stage0/lsp/src/intel.rs` completion/hover/inlay tables + snippets in `editors/vscode-mulk/snippets/mulk.code-snippets` (bump extension version + update `changelogs.md` when exposing new IDE completions/snippets), strict `-std=c17 -Wall -Wextra -Werror` (+ `-DMULK_NO_HEAP`) C header cleanliness, native `tests/*.mlk`, and [docs/std-reference.md](docs/std-reference.md) (`mulk doc std`). |
| **Documentation or `.mlk` examples** | Run `mulk fmt --check`, `bash course/check_snippets.sh`, and verify relative Markdown links across root, `docs/`, `spec/`, `book/`, `course/`, and `examples/`. |
| **Roadmap milestones, performance runs, or Stage-2 progress** | Keep [ROADMAP.md](ROADMAP.md), [CHANGELOG.md](CHANGELOG.md), [compiler/README.md](compiler/README.md), [feedback.md](feedback.md), [benchmarks/lang-suite/RESULTS.md](benchmarks/lang-suite/RESULTS.md), and [docs.md](docs.md) §5.7/§8.1 strictly synchronized—never mark a milestone complete without updating its corresponding verification notes. |
| **VS Code / Antigravity extension (`editors/vscode-mulk/`)** | Always bump `"version"` in `editors/vscode-mulk/package.json` cleanly per SemVer, record every added/changed/fixed capability in `editors/vscode-mulk/changelogs.md` (and `editors/vscode-mulk/README.md` when user-facing features change), and keep root `CHANGELOG.md` (`[Unreleased]`) / `editors/README.md` synchronized. |
| **Version bump or release packaging** | `stage0/Cargo.toml` (workspace crates), [CHANGELOG.md](CHANGELOG.md), [ROADMAP.md](ROADMAP.md), [SECURITY.md](SECURITY.md), `editors/vscode-mulk/package.json`, `editors/vscode-mulk/changelogs.md`, and `packaging/homebrew/mulk.rb`. |

### Doc Comment Standard

Every `.mlk` file in `std/` and `compiler/` starts with a `//!` header, and every item has a `///` one-sentence summary. Add `# Errors` to every `throws` function, `# Security` to every function with a `secret` parameter, and an `# Example` wherever a reader would otherwise have to guess. The full rules are in [spec/01 §1.1](spec/01-lexical-and-syntax.md#11-doc-comment-standard). Check your work with:

```bash
./stage0/target/release/mulk doc --check std compiler   # summaries and required sections
./stage0/target/release/mulk doc --test std compiler    # every # Example block type-checks
./stage0/target/release/mulk doc std -o docs/std-reference.md   # regenerate the reference (CI fails if stale)
```

Every behavioral change requires:
1. A **positive test** proving the intended feature works end-to-end.
2. A **negative test** (e.g., `guarantee_rover/negative/*.mlk.neg` or `architect_probes.rs`) proving invalid programs fail with the expected Mulk diagnostic—never a silent wrong answer or C compiler `E9000`.

---

## 3. Local Setup & Required Verification Before Push

### Build the Stage-0 Toolchain
```bash
cargo build --manifest-path stage0/Cargo.toml --release --workspace
```

### Quick Pre-Push Gate (Fast Daily Check)
Run before every `git push`:
```bash
bash scripts/pre-push-check.sh
```
This checks `cargo clippy --all-targets -- -D warnings`, `mulk approve --check`, `mulk fmt --check` across `std/`/`examples/`/`compiler/`, `mulk doc --check std compiler`, `check-version-sync.sh`, `check-extension-sync.sh`, `course/check_snippets.sh`, and Markdown link integrity.

### Strict IDE Extension Gate (`scripts/check-extension-sync.sh`)
Automatically enforced by `.githooks/pre-commit --staged`, `scripts/pre-push-check.sh`, `.github/workflows/git-policy.yml`, and `.github/workflows/publish-vscode.yml`. Run standalone anytime via:
```bash
bash scripts/check-extension-sync.sh
```
What is machine-enforced on every change:
1. **Strict SemVer Bump & Changelog Parity:** Any functional change under `editors/vscode-mulk/` MUST strictly increment `"version"` (`X.Y.Z`) in `editors/vscode-mulk/package.json` and add a matching, populated `## [X.Y.Z]` entry in `editors/vscode-mulk/changelogs.md`, plus update `editors/vscode-mulk/README.md`, `editors/README.md`, and root `CHANGELOG.md`.
2. **1:1 Command / Menu / View / DAP / Setting Parity:** Every command in `package.json` MUST have an `activationEvents` `onCommand:*` entry and a matching `registerCommand(...)` handler in `extension.js`; every `views` item MUST have `onView:*` + `registerTreeDataProvider(...)`; every `cfg.get(...)` setting MUST match `configuration.properties`; every walkthrough Markdown path MUST exist.
3. **Mulk Toolchain → Extension Drift Blocking:** Every user-facing CLI subcommand in `stage0/cli/src/main.rs`, every custom `mulk/*` LSP method in `stage0/lsp/src/main.rs`, and every lexer keyword + core contextual keyword (`stage0/lexer/src/lib.rs`) MUST remain covered across `editors/vscode-mulk/` and `editors/tree-sitter-mulk/queries/highlights.scm`.
4. **Local Live Reinstall After Extension Edits:** Run `bash scripts/install.sh --from-source` so `~/.mulk/share/mulk/editors/vscode-mulk/` (linked to Antigravity IDE / VS Code / Cursor) stays aligned with the repository.

Enable automatic pre-commit, commit-msg, pre-push, and safe pull rules once per clone:
```bash
bash scripts/setup-git-rules.sh
```

### Full Deep CI Gate (Required for Compiler, Runtime & Release Changes)
```bash
bash scripts/ci-deep.sh --ci
```
Runs all 9 verification phases: Rust static checks + debug/release tests, strict C17 header matrix (`MULK_NO_HEAP` included), `guarantee_rover/verify.sh` (0 failed), ASan/UBSan/TSan suites, docs/snippets/docstring checks, and install/uninstall packaging smoke tests.

---

## 4. Reporting Bugs, Proposing RFCs & Security Disclosures

- **Bugs / Feature Proposals:** Open the appropriate template in `.github/ISSUE_TEMPLATE/`.
- **Security Vulnerabilities:** Do **not** open a public issue. Follow [SECURITY.md](SECURITY.md).
- **Licensing:** All contributions are dual-licensed under **Apache-2.0 OR MIT** ([LICENSE-APACHE](LICENSE-APACHE) / [LICENSE-MIT](LICENSE-MIT)).
