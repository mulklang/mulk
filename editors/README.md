# Mulk Editor & IDE Integrations

## Tree-sitter (`editors/tree-sitter-mulk/`)
Incremental syntax grammar and highlight queries (`queries/highlights.scm`) for `.mlk` files (Neovim, Zed, Helix, GitHub Linguist), including `trait`/`impl`, generic `<T>` & `where` bounds, `always`/`onFail` cleanups, `for x in coll`, closures (`fn(...) => ...`), `route`/`durable endpoint`, `if let`, `match` block arms, `record` literals, `leading_dot` variants, `Own<T>`/`List`/`Map`/`Set`/`Lock`/`Atomic`, and structured concurrency (`parallel`/`race`/`within`).

## Antigravity IDE / VS Code / Cursor Extension (`editors/vscode-mulk/` `v0.4.0`)
Full-featured official IDE integration powered by `mulk-lsp`:
* **Super-Intelligent Completion** (`import std.*`/`mulk.*`, `@` attributes, `memory:` policies, `allow: [...]` HAL caps, `.degC`/`.degF`/`.DeltaC`/`.K` & `.us` suffixes, `Own.`/`List.`/`Map.`/`Set.`/`Lock.`/`ReadWrite.`/`Atomic.` namespaces, receiver-type-aware dot methods & record fields, checked arithmetic, and TLS 1.3 data URIs)
* **Signature Help, Inlay Hints & CodeLens** (live parameter hints, inferred `: TempC`, `: Own<T>`, `: List<T>`, `: Lock<T>`, `: fn(...) -> ...`, `: Radians`, `: StaticArena`, `: Muid<T>` inlay types, clickable `Run Task` / `Audit` / `Run Test` / `OpenAPI 3.1` / `Serve` / `Serve TLS 1.3` / `Verify Schema` lenses)
* **Semantic Tokens, Folding & Workspace Symbols** (highlighting `secret` bindings, units, `@attributes`, foldable blocks & nested `/* ... */` comments, `Cmd+T` symbol search)
* **Rich Hover, Definition, References & Rename** (`Shift+F12` references, `F2` safe token rename, cross-module go-to-definition, **Canonical Formatting (`mulk fmt`)**, **Quick Fixes (`[E0501]`, `[E0602]`, `[E0401]`/`[E0404]`)**, and **`MulkDbg` DAP**)
* **Command Palette & Editor Actions (`▶`)**: Run, Check, Lint, Test File, Format Check, Security & WCET Audit, Build `--emit-llvm`, Generate Docker/Compose, Toolchain Doctor, CI Gate, Verify/Diff/Migrate DB, OpenAPI 3.1, Serve / Serve TLS 1.3, Restart LSP, and Verify Stage-2 Self-Hosting
* **TextMate Grammar & Snippets** (nested `/* /* */ */` comments + `task`, `rt`, `func`, `abi`, `record`, `table`, `muid`, `orm`, `sql`, `route`, `ws`, `sse`, `tls`, `own`, `always`, `onfail`, `list`, `map`, `lock`, `atomic`, `where`, `fn`, `temp`, `test`, `dotenv`, `redis`, `bullmq`, `enum`, `aead`, `iot`, `tensor`, `infra`, `sigv4`)

```bash
# Activate in Antigravity IDE
ln -sfn "$(pwd)/editors/vscode-mulk" "$HOME/.antigravity-ide/extensions/mulk-lang"

# Or install locally for VS Code / Cursor
ln -sfn "$(pwd)/editors/vscode-mulk" "$HOME/.vscode/extensions/mulk-lang"
```

Then run **`Developer: Reload Window`** in the Command Palette (`Cmd+Shift+P` / `Ctrl+Shift+P`) and open any `.mlk` file (e.g. `examples/hello.mlk`).

The extension automatically searches open workspace builds (`stage0/target/release/mulk-lsp`, `stage0/target/debug/mulk-lsp`), `~/.mulk/bin/mulk-lsp`, and `PATH` (`mulk.lsp.path` / `mulk.cli.path`).
