# Mulk Editor & IDE Integrations

## Tree-sitter (`editors/tree-sitter-mulk/`)
Incremental syntax grammar and highlight queries (`queries/highlights.scm`) for `.mlk` files (Neovim, Zed, Helix, GitHub Linguist).

## Antigravity IDE / VS Code / Cursor Extension (`editors/vscode-mulk/`)
Full-featured official IDE integration providing:
* **IntelliSense Auto-Completion** (`import std.*`, `allow: [...]` HAL caps, `500.us` SI units, `StaticArena`/`Channel` methods, AST `record` fields, functions, and snippets)
* **Rich Markdown Hover**, **Go-to-Definition**, **Outline / Document Symbols**, **Canonical Formatting (`mulk fmt`)**, **Quick Fixes (`[E0501]`)**, and **`MulkDbg` DAP**
* **Editor Commands & Run Button (`▶`)**: Run File, Check File, Lint File, Run Examples Suite, Verify/Diff/Migrate DB, Generate OpenAPI 3.1, Verify Stage-2 Self-Hosting
* **TextMate Grammar & Snippets** (`task`, `rt`, `func`, `abi`, `record`, `table`, `muid`, `orm`, `sql`, `route`, `test`, `dotenv`, `redis`, `bullmq`)

```bash
# Activate in Antigravity IDE
ln -sfn "$(pwd)/editors/vscode-mulk" "$HOME/.antigravity-ide/extensions/mulk-lang"

# Or install locally for VS Code / Cursor
ln -sfn "$(pwd)/editors/vscode-mulk" "$HOME/.vscode/extensions/mulk-lang"
```

Then run **`Developer: Reload Window`** in the Command Palette (`Cmd+Shift+P` / `Ctrl+Shift+P`) and open any `.mlk` file (e.g. `examples/hello.mlk`).

The extension automatically searches open workspace builds (`stage0/target/release/mulk-lsp`, `stage0/target/debug/mulk-lsp`), `~/.mulk/bin/mulk-lsp`, and `PATH` (`mulk.lsp.path` / `mulk.cli.path`).
