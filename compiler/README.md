# Self-Hosted `mulkc` Compiler (`Stage-2.0` → `Stage-2.6` Verified)

This directory houses the pure-Mulk self-hosted compiler implementation (`mulkc`) that reproduces `stage0/` with byte-for-byte triple-stage bootstrap convergence (`stage0 -> stage1 -> stage2 == stage3`, `template_bootstrap: false`).

## Module Status & Post-`Stage-2.6` Roadmap

| Component | Module | Shipped State (`Stage-2.0`–`Stage-2.6`) | Next Milestone (`Milestone 3`) |
| :--- | :--- | :--- | :--- |
| **AST & Spans** | [`ast.mlk`](ast.mlk) | Span, diagnostic, and top-level AST node/tag definitions shared across frontend and formatter | Full SSA instruction operand lowering alongside `mulkir/ir.mlk` |
| **Lexer** | [`lexer.mlk`](lexer.mlk) | **`Stage-2.1` *(Done)*:** UTF-8 tokenizer (`lexAllStage2`), 29 keywords, nested comments, multiline/escaped strings, units, operators, BOM/invalid-char (`E0100`/`E0105`) — 0% diff (`lex_parity` + `neg_parity: 4/4` via `pr77`) | Keep parity locked on every new token kind |
| **Parser** | [`parser.mlk`](parser.mlk) | **`Stage-2.2` *(Done)*:** iterative `noHeap` full-syntax parser (`MOD`/`IMP`, items, signatures, statements, `match`, closures, `E0200`–`E0209`; 0% AST diff via `parse_parity`) | Keep AST grammar parity locked under new RFCs |
| **Formatter** | [`fmt.mlk`](fmt.mlk) | **`Stage-2.2d` *(Done)*:** recursive heap AST arena (`FmtArena`), comment preservation, top-level declaration recovery (`synErrTok` `E0200`), and canonical `mulk fmt` emitter (`fmt_parity`) | Preserve zero byte drift across all workspace `.mlk` files |
| **Semantic Proof** | [`sema.mlk`](sema.mlk), [`sema_flow.mlk`](sema_flow.mlk), [`sema_types.mlk`](sema_types.mlk), [`sema_rt_db.mlk`](sema_rt_db.mlk) | **`Stage-2.3` *(Done)*:** 8-pass pure-Mulk multi-module proof engine (`E0290`, `E0301`–`E0320`, `E0401`–`E0408`, `E0501`, `E0510`, `E0601`–`E0605`, `E0701`–`E0702`), positive & negative parity (`pr67`, `pr77`) | Track closure effect rows & ongoing `stage0/sema` parity |
| **MulkIR** | [`mulkir/ir.mlk`](mulkir/ir.mlk) | **`Stage-2.4` *(Done)*:** typed `MulkIR v0.2` lowering (`lowerToMulkIrStage2`), verifier (`verifyMulkIrStage2`), and byte-identical emitter (`emitMulkIrStage2`, `pr68`) | Full instruction-level `IrOp` SSA lowering across all backends |
| **Codegen & Native** | [`codegen.mlk`](codegen.mlk), [`backends/c_runtime.mlk`](backends/c_runtime.mlk), [`backends/c_types.mlk`](backends/c_types.mlk), [`backends/c_lower.mlk`](backends/c_lower.mlk), [`backends/llvm.mlk`](backends/llvm.mlk), [`backends/wasm.mlk`](backends/wasm.mlk), [`backends/native.mlk`](backends/native.mlk) | **`Stage-2.5` *(Done)*:** pure-Mulk C23 (with live `rtTicks`/`rtP99JitterNs`/`rtElapsedNs`), LLVM IR, `wasm32-wasip3` WAT, and ELF64/Mach-O emitters; Stage-2 self-bootstrap, ASan/TSan & Stage-0 parity verified (`pr69`) | Direct `MulkIR` SSA lowering across C23, LLVM IR, Wasm & MLIR |
| **I/O & Loader** | [`loader.mlk`](loader.mlk) | **`Stage-2.0` *(Done)*:** unbounded `.mlk`/`Mulk.toml` I/O, dynamic hosted token storage ([`io_rt.h`](../std/core/io_rt.h)), and transitive workspace + `std.*`/`mulk.*` loading (`pr66`); legacy `template_bootstrap` retired | Package registry fetch integration post-`v1.0.0` |
| **CLI & Driver** | [`cli.mlk`](cli.mlk), [`main.mlk`](main.mlk) | **`Stage-2.6` *(Done)*:** standalone CLI (`check`, `build`, `run`, `test`, `fmt`, `lint`, `doc`, `audit`, `approve`, `init`, `clean`, `doctor`, `version`), `Mulk.toml`/`Mulk.lock` SHA-256 checks, and `stage2 == stage3` convergence (`pr70`, `pr77`) | Primary compiler cutover & Stage-0 retirement plan (`Milestone 3`) |

See [ROADMAP.md §4a](../ROADMAP.md#4a-deep-breakdown-stage-2-compiler-independence-compiler) for exact exit gates and [CHANGELOG.md](../CHANGELOG.md) for shipped parity results.
