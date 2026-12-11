# Chapter 5: Stage-1 Bootstrap Parity, Multi-Target Backends & `@abi(stable)`

## Compiler Backends (`stage0`)

From verified Mulk AST, `mulk` lowers cleanly to:
- **Zero-GC C17/C23** (primary native host target, ASan/UBSan-clean, POSIX `pthread` concurrency).
- **LLVM IR** (`--emit-llvm`, supporting `x86_64-linux`, `aarch64-linux`, `thumbv8m`, `riscv32`, `riscv64`).
- **MLIR (`linalg`/`func`), PTX (`sm_87` GEMM/elementwise), SPIR-V 1.5, WASM / WAT (`wasm32-wasip3`)** with stack-bytecode function compilation.
- **Direct Native Objects & ELF64 Executables** (`--emit-native-obj`, `--emit-standalone-elf` for ARM64, x86_64, RISC-V 64).

## Stage-2 Pure-Mulk Compiler Parity (`compiler/`)

The pure-Mulk compiler in [compiler/main.mlk](../compiler/main.mlk) and [compiler/cli.mlk](../compiler/cli.mlk) together with the C runtime in [std/core/io_rt.h](../std/core/io_rt.h) implements:
- Unbounded multi-file `Mulk.toml` / workspace loading (`Stage-2.0`), full UTF-8 lexing & AST formatting (`Stage-2.1`–`2.2`), 8-pass semantic/security/RT proofs (`Stage-2.3`), `MulkIR v0.2` verification (`Stage-2.4`), C23/LLVM/WAT/ELF codegen (`Stage-2.5`), and standalone CLI subcommands (`Stage-2.6`),
- Triple-stage self-hosting convergence (`stage0 -> stage1 -> stage2 == stage3`, `template_bootstrap: false`, plus `lex`/`parse`/`fmt`/`neg_parity: 4/4`) verified via `mulk selfhost --diag=json` (while `stage0/` remains the primary Rust toolchain).

## Versioned C ABI Exports (`@abi(stable)`) & Bindgen

Mark public FFI entrypoints with `@abi(stable)` to emit default ELF/Mach-O symbol visibility, and generate `.h` + `.mlk` stubs via `mulk bindgen`.
