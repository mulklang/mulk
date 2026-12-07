# Chapter 5: Stage-2 Self-Hosting, Multi-Target Backends & `@abi(stable)`

## Compiler Backends (`stage0`)

From verified Mulk AST, `mulk` lowers cleanly to:
- **Zero-GC C17/C23** (primary native host target, ASan/UBSan-clean, POSIX `pthread` concurrency).
- **LLVM IR** (`--emit-llvm`, supporting `x86_64-linux`, `aarch64-linux`, `thumbv8m`, `riscv32`, `riscv64`).
- **MLIR (`linalg`/`func`), PTX (`sm_87` GEMM/elementwise), SPIR-V 1.5, WASM / WAT (`wasm32-wasip3`)** with stack-bytecode function compilation.
- **Direct Native Objects & ELF64 Executables** (`--emit-native-obj`, `--emit-standalone-elf` for ARM64, x86_64, RISC-V 64).

## Stage-1 & Stage-2 Self-Hosting (`compiler/`)

The pure-Mulk compiler driver in [compiler/main.mlk](../compiler/main.mlk) together with [std/core/io_rt.h](../std/core/io_rt.h) performs:
- Static `1 MiB` source scanning, token/brace checks, `[E0501]` capability enforcement, `[E0510]` secret taint checks,
- Zero-heap C17 lowering of imperative Mulk `func`, `task`, `let`/`var`, `for`, `while`, `if`/`else`, `return`, and `send` programs,
- Byte-for-byte reproducible `Stage-1 -> Stage-2 -> Stage-3` verification via `mulk selfhost --diag=json`.

## Versioned C ABI Exports (`@abi(stable)`) & Bindgen

Mark public FFI entrypoints with `@abi(stable)` to emit default ELF/Mach-O symbol visibility, and generate `.h` + `.mlk` stubs via `mulk bindgen`.
