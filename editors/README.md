# Mulk Editor & IDE Integrations

## Tree-sitter (`editors/tree-sitter-mulk/`)
Incremental syntax grammar and highlight queries (`queries/highlights.scm`) for `.mlk` files (Neovim, Zed, Helix, GitHub Linguist), including `trait`/`impl`, generic `<T>` & `where` bounds, `always`/`onFail` cleanups, `for x in coll`, closures (`fn(...) => ...`), `route`/`durable endpoint`, `if let`, `match` block arms, `record` literals, `leading_dot` variants, `Own<T>`/`List`/`Map`/`Set`/`Lock`/`Atomic`, and structured concurrency (`parallel`/`race`/`within`).

## Antigravity IDE / VS Code / Cursor Extension (`editors/vscode-mulk/` `v0.5.0`)
Full-featured official IDE integration powered by `mulk-lsp`:
* **Super-Intelligent Completion** (`import std.*`/`mulk.*`, `@wcet`/`@mmio`/ORM attributes, `memory:` policies, `allow: [...]` HAL/FFI caps, `.degC`/`.degF`/`.DeltaC`/`.K` & `.us` suffixes, `Own.`/`List.`/`Map.`/`Set.`/`Lock.`/`ReadWrite.`/`Atomic.` namespaces, receiver-type-aware dot methods including `wrappingAdd` & `addInt`, RT telemetry `rtTicks`/`rtP99JitterNs`/`lockMemory`, FIPS 202/203/204 `std.crypto.pq`, checked arithmetic, and TLS 1.3 data URIs)
* **Signature Help, Inlay Hints & CodeLens** (live parameter hints, inferred `: TempC`, `: Own<T>`, `: List<T>`, `: Lock<T>`, `: fn(...) -> ...`, `: Radians`, `: StaticArena`, `: Muid<T>`, `: i64` (`rtTicks`, `rtP99JitterNs`), `: bool` (`withinOk`, `mlkem768SelfTest`) inlay types, clickable `Run Task` / `Profile` / `Check` / `Audit` / `Run Test` / `OpenAPI 3.1` / `Serve` / `Serve TLS 1.3` / `Verify Schema` lenses)
* **Semantic Tokens, Folding & Workspace Symbols** (highlighting `secret` bindings, units, `@attributes`, types, functions, foldable blocks & nested `/* ... */` comments, `Cmd+T` symbol search)
* **Rich Hover, Definition, References & Rename** (`Shift+F12` references, `F2` safe token rename, cross-module go-to-definition, `///`/`//!` docstrings, **Canonical Formatting (`mulk fmt`)**, **Quick Fixes (`[E0407]` `@wcet`, `[E0501]`, `[E0602]`, `[E0401]`/`[E0404]`)**, and **`MulkDbg` DAP**)
* **Command Palette & Editor Actions (`▶`)**: Run, Check, Profile WCET (`mulk profile`), Lint, Test File, Format Check, Security & WCET Audit, Build `--release` (+ Multi-BOM), Build `--profile=freestanding`, Build `--emit-wasm --target=wasm32-wasip3`, Build `--emit-llvm`, Generate API Docs (`mulk doc` / `--check`), Generate Docker/Compose, Toolchain Doctor, CI Gate, Verify/Diff/Migrate DB, OpenAPI 3.1, Serve / Serve TLS 1.3, Restart LSP, and Verify Stage-2 Self-Hosting
* **TextMate Grammar & Snippets** (`//!`/`///` doc comments, nested `/* /* */ */` comments + `task`, `rt`, `rttelemetry`, `wcet`, `pqc`, `func`, `abi`, `record`, `table`, `muid`, `orm`, `sql`, `route`, `ws`, `sse`, `tls`, `own`, `always`, `onfail`, `list`, `map`, `lock`, `atomic`, `atomicwrap`, `where`, `fn`, `temp`, `test`, `dotenv`, `redis`, `bullmq`, `enum`, `aead`, `iot`, `tensor`, `infra`, `sigv4`)

```bash
# Activate in Antigravity IDE
ln -sfn "$(pwd)/editors/vscode-mulk" "$HOME/.antigravity-ide/extensions/mulk-lang"

# Or install locally for VS Code / Cursor
ln -sfn "$(pwd)/editors/vscode-mulk" "$HOME/.vscode/extensions/mulk-lang"
```

Then run **`Developer: Reload Window`** in the Command Palette (`Cmd+Shift+P` / `Ctrl+Shift+P`) and open any `.mlk` file (e.g. `examples/hello.mlk`).

The extension automatically searches open workspace builds (`stage0/target/release/mulk-lsp`, `stage0/target/debug/mulk-lsp`), `~/.mulk/bin/mulk-lsp`, and `PATH` (`mulk.lsp.path` / `mulk.cli.path`).
