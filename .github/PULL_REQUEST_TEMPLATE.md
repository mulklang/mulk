## Summary

<!-- Describe what changed and why. Reference any issue, RFC, or review item (e.g., P1-29). -->

## Change Category

- [ ] Language / Semantics / Backend (`stage0/`, `compiler/`, `spec/`)
- [ ] Standard Library / Runtime C Headers (`std/`)
- [ ] Documentation / Roadmap / Examples (`README.md`, `docs/`, `examples/`, `book/`, `course/`)
- [ ] IDE / LSP / Formatter (`stage0/lsp/`, `editors/`)
- [ ] CI / Packaging / Release (`scripts/`, `.github/`, `packaging/`)

## Zero-Drift Impact Checklist (see `CONTRIBUTING.md`)

- [ ] **Code & Formatting:** `cargo clippy --all-targets -- -D warnings` and `mulk fmt --check` pass
- [ ] **Positive & Negative Tests:** Added/updated positive tests (`tests/*.mlk`, `stage0/`) **and** negative diagnostic proofs (`examples/guarantee_rover/negative/*.mlk.neg` or `architect_probes.rs`) for behavioral changes
- [ ] **Specs / RFCs & Docs:** Updated affected sections of `spec/`, `docs.md`, `SKILLS.md`, `ROADMAP.md`, and `CHANGELOG.md` (`[Unreleased]`)
- [ ] **Stdlib / Compiler Docstrings:** Public items have `//!` / `///` docstrings and `mulk doc --check std compiler` passes
- [ ] **Local Verification Run:**
  - [ ] `bash scripts/pre-push-check.sh`
  - [ ] `bash scripts/ci-deep.sh --ci` *(required for compiler, stdlib, runtime, or CI changes)*
