# Mulk Editor & IDE Integrations

## Tree-sitter (`editors/tree-sitter-mulk/`)
Incremental syntax grammar and highlight queries (`queries/highlights.scm`) for `.mlk` files (Neovim, Zed, Helix, GitHub Linguist), including `trait`/`impl`, `throws(...)`/`or` signatures, generic `<T>` & `where` bounds, `always`/`onFail` cleanups, `for x in coll`, closures (`fn(...) => ...`), `route`/`durable endpoint`, `if let`, `match` block arms, `record` literals, `leading_dot` variants, `Own<T>`/`List`/`Map`/`Set`/`Bytes`/`Lock`/`Atomic`, FIPS 203/204 `MlKem`/`MlDsa` types & tensor primitives (`matmul`/`tensorZeros`/`tensorOnes`), and structured concurrency (`parallel`/`race`/`within`).

## Antigravity IDE / VS Code / Cursor Extension (`editors/vscode-mulk/` `v0.6.0`)
Full-featured official IDE integration powered by `mulk-lsp` with default pure-Mulk Stage-2 compiler parity:
* **Predictive Inline Completions (Ghost Text)** (`textDocument/inlineCompletion` & `mulk/predictCompletion`, `mulk.lsp.inlinePredictions`): predicts `always { <var>.free() }` cleanup blocks, `encrypt(..., using: <secretKey>)`, `parse`/`check`/`tryParse(<Record>, from: payload)` & tenant-scoped `conn.scoped(to: <tenant>).from(<Table>)` ORM chains, exhaustive enum `match` arms, `task` header scaffolds, and `@wcet`/`E0510` fixes
* **Super-Intelligent Completion** (`import std.*`/`mulk.*`, `@wcet`/`@mmio`/ORM attributes, `memory:` policies, `allow: [...]` HAL/FFI caps, `.degC`/`.degF`/`.DeltaC`/`.K` & `.us` suffixes, `Own.`/`List.`/`Map.`/`Set.`/`Bytes.`/`Lock.`/`ReadWrite.`/`Atomic.` namespaces, receiver-type-aware dot methods including `wrappingAdd`, `addInt`, `addStr`, & `addByte`, contextual `parse(`/`.from(` record/table candidates, RT telemetry `rtTicks`/`rtP99JitterNs`/`lockMemory`, FIPS 202/203/204 `std.crypto.pq` `Bytes` APIs, checked arithmetic, and TLS 1.3 data URIs)
* **Signature Help, Inlay Hints & CodeLens** (live parameter hints, inferred `: TempC`, `: Kelvin`, `: Own<T>`, `: List<T>`, `: Lock<T>`, `: Bytes`, `: MlKem768KeyPair`, `: MlKem768Encapsulation`, `: MlDsa65KeyPair`, `: fn(...) -> ...`, `: Radians`, `: StaticArena`, `: Muid<T>`, `: f64` (`toCelsius`), `: i64` (`rtTicks`, `rtP99JitterNs`), `: bool` (`withinOk`, `mlkem768SelfTest`, `mldsa65Verify`) inlay types, clickable `Run Task` / `Profile` / `Check` / `Audit` / `Run Test` / `Play WASI` / `Bench` / `Simulate` / `GPU Kernels` / `OpenAPI 3.1` / `Serve` / `Serve TLS 1.3` / `Verify Schema` lenses)
* **Semantic Tokens, Folding & Workspace Symbols** (highlighting `secret` bindings, units, `@attributes`, types, functions, foldable blocks & nested `/* ... */` comments, `Cmd+T` symbol search)
* **Rich Hover, Definition, References & Rename** (`Shift+F12` references, `F2` safe token rename, cross-module go-to-definition, `///`/`//!` docstrings, **Canonical Formatting (`mulk fmt`)**, **Quick Fixes (`[E0407]` `@wcet`, `[E0501]`, `[E0510]`, `[E0602]`, `[E0401]`/`[E0402]`/`[E0404]`, `[E0311]`/`[E0314]`)**, and **`MulkDbg` DAP**)
* **Command Palette & Editor Actions (`▶`)**: Run, Check, Profile WCET (`mulk profile`), Lint, Test File, Format Check, Security & WCET Audit, Build `--release` (+ Multi-BOM), Build `--profile=freestanding`, Build `--emit-wasm --target=wasm32-wasip3`, Build `--emit-llvm` / `--emit-mlir` / `--emit-ptx` / `--emit-spirv` / `--emit-standalone-elf`, Inspect GPU Kernels (`mulk kernel`), Play WASI (`mulk play`), Flash Dry-Run (`mulk flash --dry-run`), Serial Monitor (`mulk monitor`), Quantize Model (`mulk quant`), Probe Hardware (`mulk probe`), Bindgen C Header (`mulk bindgen`), Simulate (`mulk sim`), Benchmark (`mulk bench`), Generate/Verify API Docs (`mulk doc` / `--check` / `--test`), Generate Docker/Compose, Toolchain Doctor, CI Gate, Verify/Diff/Migrate DB, OpenAPI 3.1, Serve / Serve TLS 1.3, Restart LSP, and Verify Stage-2 Self-Hosting (`mulk.compiler` & `mulk.flash.board` settings)
* **TextMate Grammar & Snippets** (`//!`/`///` doc comments, nested `/* /* */ */` comments + `task`, `rt`, `rttelemetry`, `wcet`, `pqc`, `pqcbytes`, `kernelgemm`, `throwsfn`, `func`, `abi`, `record`, `table`, `muid`, `orm`, `sql`, `route`, `ws`, `sse`, `tls`, `own`, `always`, `onfail`, `list`, `map`, `lock`, `atomic`, `atomicwrap`, `where`, `fn`, `temp`, `test`, `dotenv`, `redis`, `bullmq`, `enum`, `aead`, `iot`, `tensor`, `infra`, `sigv4`)

```bash
# Activate in Antigravity IDE
ln -sfn "$(pwd)/editors/vscode-mulk" "$HOME/.antigravity-ide/extensions/mulk-lang"

# Or install locally for VS Code / Cursor
ln -sfn "$(pwd)/editors/vscode-mulk" "$HOME/.vscode/extensions/mulk-lang"
```

Then run **`Developer: Reload Window`** in the Command Palette (`Cmd+Shift+P` / `Ctrl+Shift+P`) and open any `.mlk` file (e.g. `examples/hello.mlk`).

The extension automatically searches open workspace builds (`stage0/target/release/mulk-lsp`, `stage0/target/debug/mulk-lsp`), `~/.mulk/bin/mulk-lsp`, and `PATH` (`mulk.lsp.path` / `mulk.cli.path`).
