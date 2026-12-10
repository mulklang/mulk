# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `v0.1.0-alpha-4` (latest public release, `stage0/` + `compiler/`) | Active security fixes |
| `v0.1-alpha` .. `v0.1-alpha-6` (pre-public milestones) | Superseded by `v0.1.0-alpha-4` |

## Reporting a Vulnerability

Please do **not** file public GitHub issues for compiler security bugs, capability bypasses (`allow`), secret-taint leaks (`secret`), supply-chain lockfile (`Mulk.lock`) bypasses, or cryptographic signature verification issues.

Report vulnerabilities privately via GitHub Security Advisories or `security@mulklang.org` with:
1. Toolchain version (`mulk --version`) and host OS/arch (`mulk doctor`).
2. Minimal `.mlk` or `Mulk.toml` reproduction steps and observed vs. expected diagnostics (`--diag=json`).
3. Affected crate/module if known (`stage0/sema`, `stage0/codegen`, `compiler/`, `std/crypto`).

We acknowledge valid reports within 72 hours and aim to ship verified fixes alongside regression tests.
