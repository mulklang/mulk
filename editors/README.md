# Mulk Editor & IDE Integrations

## Tree-sitter (`editors/tree-sitter-mulk/`)
Incremental syntax grammar and highlight queries (`queries/highlights.scm`) for `.mlk` files (Neovim, Zed, Helix, GitHub Linguist), including `trait`/`impl`, `route`/`durable endpoint`, `if let`, `match` block arms, `record` literals, `leading_dot` variants, and structured concurrency (`parallel`/`race`/`within`).

## Antigravity IDE / VS Code / Cursor Extension (`editors/vscode-mulk/` `v0.3.0`)
Full-featured official IDE integration powered by `mulk-lsp`:
* **IntelliSense Completion** (`import std.*`/`mulk.*`, `@` attributes, `allow: [...]` HAL caps, `500.us` SI units, `Channel.tryRecv`, checked arithmetic, BullMQ/Redis/MongoDB/DynamoDB/VectorDB/WebSocket/SSE APIs)
* **Signature Help, Inlay Hints & CodeLens** (live parameter hints, inferred `: Radians`/`: StaticArena`/`: Muid<T>` inlay types, clickable `Run Task` / `Run Test` / `OpenAPI 3.1` / `Verify Schema` lenses)
* **Rich Hover, Definition, References & Rename** (`Shift+F12` references, `F2` safe token rename, cross-module go-to-definition, **Canonical Formatting (`mulk fmt`)**, **Targeted Quick Fixes (`[E0501]`, `[E0602]`)**, and **`MulkDbg` DAP**)
* **Command Palette & Editor Actions (`▶`)**: Run, Check, Lint, Test File, Format Check, Security & WCET Audit, Toolchain Doctor, CI Gate, Verify/Diff/Migrate DB, Generate OpenAPI 3.1, Serve Route File, Restart LSP, and Verify Stage-2 Self-Hosting
* **TextMate Grammar & Snippets** (`task`, `rt`, `func`, `abi`, `record`, `table`, `muid`, `orm`, `sql`, `route`, `ws`, `sse`, `test`, `dotenv`, `redis`, `bullmq`, `enum`, `aead`, `iot`, `tensor`, `infra`, `sigv4`)

```bash
# Activate in Antigravity IDE
ln -sfn "$(pwd)/editors/vscode-mulk" "$HOME/.antigravity-ide/extensions/mulk-lang"

# Or install locally for VS Code / Cursor
ln -sfn "$(pwd)/editors/vscode-mulk" "$HOME/.vscode/extensions/mulk-lang"
```

Then run **`Developer: Reload Window`** in the Command Palette (`Cmd+Shift+P` / `Ctrl+Shift+P`) and open any `.mlk` file (e.g. `examples/hello.mlk`).

The extension automatically searches open workspace builds (`stage0/target/release/mulk-lsp`, `stage0/target/debug/mulk-lsp`), `~/.mulk/bin/mulk-lsp`, and `PATH` (`mulk.lsp.path` / `mulk.cli.path`).
