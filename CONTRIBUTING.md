# Contributing to Mulk

Thank you for helping build Mulk!

## Constitutional Design Laws

Before changing syntax or semantics, review [spec/00-constitutional-laws.md](spec/00-constitutional-laws.md):
- Preserve **One-Sight Legibility** and the 29-keyword core table.
- Keep `allow` zero-ambient-authority and `secret` constant-time guarantees strict.
- Avoid hidden heap allocation (`memory: noHeap`) and macros.

## Local Development & Verification

```bash
# Run full Stage-0 unit + integration test suite
cargo test --manifest-path stage0/Cargo.toml --workspace

# Check formatting on Stage-0 Rust crates
cargo fmt --manifest-path stage0/Cargo.toml --check

# Verify CLI tools & examples
cargo build --manifest-path stage0/Cargo.toml -p mulk_cli
./stage0/target/debug/mulk doctor
./stage0/target/debug/mulk approve --check
./stage0/target/debug/mulk test examples
```

## Licensing

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Mulk by you is dual-licensed under **Apache-2.0 OR MIT** ([LICENSE-APACHE](LICENSE-APACHE), [LICENSE-MIT](LICENSE-MIT)) without additional terms.
