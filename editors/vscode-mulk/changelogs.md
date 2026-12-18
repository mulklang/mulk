# Mulk VS Code / Antigravity IDE Extension Changelog (`mulk-lang`)

All notable changes to the **Mulk Programming Language** IDE extension (`editors/vscode-mulk/`) are documented here.
The extension follows [Semantic Versioning](https://semver.org/): every feature release, bugfix, command/provider addition, grammar update, or UI enhancement bumps `"version"` in `package.json` and records full details below.

---

## [0.7.5] — 2026-12-18

### Added — Loop/Early-Return RAII Ergonomics, `TextBuf.toStrOwned`, SQLite Cursor & Scalar Casts
- **`TextBuf.toStrOwned()` LSP Intelligence (`mulk-lsp`):** Added `toStrOwned() -> str` dot-completion, hover docs, and snippet hints for returning safe TLS-pooled owned strings past `always { tb.free() }` cleanup blocks without triggering borrowed-view `[E0302]`.
- **Ownership & Stdlib Backlog Convergence:** Synced IDE extension with Stage-0/Stage-2 `E0301` relaxation for diverging/early-return `.free()` branches, `std.core.{i64ToF64, f64ToI64}`, and `std.data.sqlite` parameterized `SELECT` cursor helpers (`sqlitePrepare`, `sqliteBind*`, `sqliteStep`, `sqliteCol*`, `sqliteReset`, `sqliteFinalize`).

---

## [0.7.4] — 2026-12-18

### Added — Clean Ergonomics Syntax, First-Class `toJson`, and `TextBuf` Helpers
- **TextMate Grammar & LSP Completion Sync:** Added `toJson(val) -> str` to builtin highlights/completions and `addBool`, `addF64`, `addJsonStr` (plus `addLine`) to `TextBuf` method highlights, signature hover, and dot-completions in `mulk-lsp`.
- **Value-Returning `if/else` Expressions:** Added LSP inlay type inference, call/declassify walkers, DAP evaluation, and Stage-0/Stage-2 parity support for `if <cond> { <expr> } else if ... { ... } else { <expr> }`.

---

## [0.7.3] — 2026-12-18

### Fixed — Workspace Test Runner & Language Server Intelligence Parity
- **Bug E6 (`mulk.testWorkspace`):** Changed `mulk.testWorkspace` command in `extension.js` from `mulk test examples` to `mulk test .` so running workspace tests executes tests in the user's actual workspace root instead of requiring an `examples/` folder.
- **Super-Intelligence `mulk-lsp` & `MulkDbg` Integration:** Upgraded backing `mulk-lsp` scoped dot-completion (`http.`, `Result`, `StaticArena`, `Channel`, zero global fallback), UTF-8 `prepareRename`, `typeDefinition`/`prepareCallHierarchy`/`prepareTypeHierarchy` workspace resolution, `linkedEditingRange`, `mulk/predictCompletion`, and `MulkDbg` single-step line progression.

---

## [0.7.2] — 2026-12-18

### Changed — Redesigned Interlocking Geometric `M` Extension Logo & Activity Emblem
- **New Brand Logo (`icon.png`, `256×256` RGBA):** Replaced the extension icon with a custom geometric `M` emblem formed from three interlocking prism structures symbolizing memory, authority, and deterministic execution on an obsidian `#0B1020` badge with anti-aliased transparent rounded corners.
- **Matching Monochrome Activity Icon (`mulk-activity.svg`):** Updated the sidebar container SVG mask (`24×24`, solid `fill="#ffffff"` polygons) to match the three-structure interlocking geometric `M` silhouette for dark and light themes.

---

## [0.7.1] — 2026-12-18

### Fixed — Extension Logo, Activity Bar Icon & Installer Symlink Loading
- **Activity Bar Mask SVG (`mulk-activity.svg`):** Rewrote the Mulk Shield + `M` emblem using solid `fill="#ffffff"` `fill-rule="evenodd"` path geometry with explicit `width="24" height="24" viewBox="0 0 24 24"`, fixing invisible/broken Activity Bar icons under Chromium/VS Code CSS `mask-image`.
- **Transparent Extension Logo (`icon.png`) & `.mlk` Language Icon (`package.json`):** Converted `icon.png` (`256×256`) to true 32-bit RGBA with transparent rounded corners and added `"icon": { "light": "./icon.png", "dark": "./icon.png" }` to `contributes.languages[0]` (`mulk`).
- **Installer Direct Extension Copy (`scripts/install.sh`):** Replaced the escaping symlink (`~/.antigravity-ide/extensions/mulk-lang -> ~/.mulk/share/mulk/editors/vscode-mulk`) with a direct copy into `~/.antigravity-ide/extensions/mulk-lang`, `~/.vscode/extensions/mulk-lang`, and `~/.cursor/extensions/mulk-lang` plus `extensions.json` version sync, resolving Electron `vscode-file:` resource restrictions on `icon.png` and `mulk-activity.svg`.
- **Automated Logo Validation (`scripts/check-extension-sync.sh`):** Added strict CI/hook verification requiring RGBA square PNG (`icon.png`) and solid `fill` SVG (`mulk-activity.svg`) without `fill="none"` or `stroke="currentColor"`.

---

## [0.7.0] — 2026-12-18

### Added — Native Markdown (`.md`) & `.md` Live Preview Support
- **Native Webview Markdown Preview (`mulk.mdPreview`, editor title bar `▶` preview icon on `.md` files):**
  - Live-reloading Webview panel (`updateMdPreviewIfOpen` on document edits) with adaptive light/dark styling, Table of Contents sidebar, word/code-block metrics, XSS-safe link handling (`javascript:`/`vbscript:`/`data:` schemes blocked), and GFM headings/tables/lists/task-lists/blockquotes/inline formatting.
  - Inline Mulk syntax highlighting (`highlightMulkHtml`) plus clickable **`▶ Run`** and **`✓ Check`** action buttons directly on ```` ```mulk ```` / ```` ```mlk ```` fenced code blocks (`runMulkSnippetInTemp`).
- **Built-In VS Code Preview Integration (`extendMarkdownIt`):**
  - Enabled `"markdown.markdownItPlugins": true` and returned `{ extendMarkdownIt }` from `activate()` to natively syntax-highlight ```` ```mulk ```` / ```` ```mlk ```` fences inside VS Code's standard Markdown Preview.
- **Markdown Language Intelligence (`onLanguage:markdown`):**
  - Added Markdown Heading Outline (`DocumentSymbolProvider`), clickable runnable snippet lenses (`CodeLensProvider` with `mulk.mdRunSnippet` / `mulk.mdCheckSnippet`), inside-fence Mulk `CompletionItemProvider`, and TextMate injection grammar (`syntaxes/markdown-mulk.injection.json`, scope `mulk.markdown.injection`).
- **CLI Markdown Commands & Menus:** Added `mulk.mdPreviewBrowser` (`mulk preview --open` live SSE browser preview), `mulk.mdExportHtml` (`mulk md render -o`), and `mulk.mdCheckFile` (`mulk md check --verify-snippets`) across Command Palette, editor context menu, and Explorer `.md` context menu.

### Added — Super-Intelligent Workspace Inspectors, Navigation, Testing & Tasks
- **Activity Bar Container (`mulk-explorer`, `mulk-activity.svg`) & 3 Live Sidebar TreeViews:**
  - **Project & Symbols (`mulk.projectInspector`):** Displays `Mulk.toml` package version/edition, `Mulk.lock` supply-chain/zero-trust flags (`allowBuildScripts`, `requireSignedPackages`), imports, and click-to-jump declarations via live `mulk/inspectFile`.
  - **Security, Taint & Capabilities (`mulk.securityInspector`):** Audits `allow: [...]` capability surface, `secret` bindings, `declassify(...)` sites, `@tenantScoped` / `@encrypted(.aead)` ORM tables, and live diagnostics.
  - **Real-Time, Memory & Targets (`mulk.rtInspector`):** Tracks `memory: noHeap`, `every:` periodic tasks, `@wcet` FFI bounds, MCU/GPU targets, plus `mulk.refreshInspectors`.
- **Interactive Architecture & Security Dashboard Webview (`mulk.openInspectorPanel`):** Visualizes manifest security posture, capability summary, ORM tenant/encryption policies, and real-time budgets in an interactive panel.
- **Inline Security & Real-Time Editor Decorations (`mulk.editor.securityDecorations`):** Subtle inline badges for `allow:`, `secret`, `declassify(...)`, and `memory: noHeap` annotations.
- **Cross-File LSP Intelligence & Code Navigation:**
  - Integrated `prepareCallHierarchy` / `incomingCalls` / `outgoingCalls`, `prepareTypeHierarchy` / `supertypes` / `subtypes`, `provideSelectionRanges` (smart expand/shrink selection), `provideLinkedEditingRanges` (synchronized rename inside file), `typeDefinition`, `documentHighlight`, workspace-wide `references`/`rename`, and `CodeActionKind.SourceOrganizeImports` (`mulk.lsp.semanticTokens`, `mulk.lsp.inlinePredictions`, `semanticTokenScopes`).
  - Integrated native `LanguageStatusItem` telemetry indicator in the status bar.
- **Native VS Code Testing Explorer (`mulkTests`) & Build Task Provider:**
  - Discovers `test "..."` blocks across workspace `.mlk` files with Run & Debug profiles right in the Testing sidebar and editor gutter.
  - Added `mulk` Build `TaskProvider` (`check`, `build --release`, `test`, `lint --strict`, `audit --diag=json`, `selfhost --diag=json`) paired with the `$mulk` multi-line diagnostic `problemMatcher`.
- **Getting Started Walkthrough (`mulk.gettingStarted`, `walkthrough/01-toolchain.md`..`04-testing.md`)** and VSIX packaging `LICENSE.md`.

### Changed — Enhanced `MulkDbg` Zero-Trust DAP Debugger
- **Debug Commands & Zero-Config F5 Launch:** Added `mulk.debugFile` and `mulk.debugTestFile`, `DebugConfigurationProvider` (`onDebugInitialConfigurations:mulkdbg`, `onDebugResolve:mulkdbg`), `DebugAdapterTrackerFactory`, and three `configurationSnippets` (`Debug Current File`, `Debug Unit Tests`, `Debug Local Dev (Allow Secrets)`).
- **Rich Breakpoint & Inspection Capabilities:** Exposed `supportsConditionalBreakpoints`, `supportsHitConditionalBreakpoints`, `supportsLogPoints`, `supportsFunctionBreakpoints`, `supportsEvaluateForHovers`, `InlineValuesProvider`, and launch schema fields `mode` (`run`/`test`/`serve`), `testFilter`, `stopOnEntry`, `args`, `env`, and `allowSecrets` (default `false` zero-trust redaction).

### Improved — TextMate Grammar Highlighting
- Updated `syntaxes/mulk.tmLanguage.json` token patterns for full Edition `2027` alignment.

---

## [0.6.0] — 2026-12-16

### Added
- **Pure-Mulk Stage-2 & Toolchain Integration:**
  - Added `mulk.compiler` (`auto` / `stage2` / `stage0`) and `mulk.flash.board` (`stm32u575`, `stm32f4`, `netduinoplus2`, `rp2350`, `nrf5340`, `esp32c3`, `sifive_e`) configuration settings.
  - Added predictive inline completion support (`mulk.lsp.inlinePredictions`) for `always` cleanups, `encrypt`, `parse`/`tryParse`, `conn.scoped(to:)`, `match` arms, `@wcet`, and `E0510` fixes.
  - Added 13 new compiler/hardware/AI commands: `mulk.buildRelease` (+ Multi-BOM), `mulk.buildFreestanding`, `mulk.buildWasi` (`wasm32-wasip3`), `mulk.buildMlir`, `mulk.buildPtx`, `mulk.buildSpirv`, `mulk.buildStandaloneElf`, `mulk.flashDryRun`, `mulk.monitorFile`, `mulk.kernelInspect`, `mulk.playWasi`, `mulk.quantFile`, `mulk.probeHardware`, `mulk.bindgenFile`, `mulk.simFile`, `mulk.benchFile`, and `mulk.docTest`.
  - Updated extension documentation (`README.md`) and `.vscodeignore` hygiene for clean VSIX packaging.

---

## [0.5.0] — 2026-12-12

### Added
- **Real-Time WCET, Post-Quantum TLS & Documentation Tooling:**
  - Added `mulk.profileFile` (`mulk profile`), `mulk.docPreview` (`mulk doc`), `mulk.docCheck` (`mulk doc --check`), and `mulk.installGuide`.
  - Added marketplace metadata (`repository`, `homepage`, `bugs`, `qna`, `wasi`/`riscv`/`freestanding`/`sbom`/`tree-sitter` keywords) and tightened `engines.vscode` to `^1.85.0`.

---

## [0.4.0] — 2026-12-09

### Added
- **Ownership, Containers, TLS 1.3 Serve & Semantic Tokens:**
  - Added `mulk.webServeTls` (HTTPS / TLS 1.3), `mulk.buildLlvm` (`--emit-llvm`), and `mulk.dockerGen` (`mulk docker`).
  - Added `mulk.lsp.semanticTokens`, `mulk.serve.workers`, `mulk.serve.timeoutMs`, `mulk.serve.logFormat`, `mulk.serve.tlsCert`, and `mulk.serve.tlsKey` configuration properties.
  - Expanded TextMate highlighting, folding ranges, workspace symbols, and quick fixes (`[E0407]`, `[E0510]`, `[E0401]`/`[E0404]`, `[E0311]`, `[E0314]`).

---

## [0.3.0] — 2026-12-08

### Added
- **ORM, NoSQL, VectorDB, Formatting & Security Audit Commands:**
  - Added `mulk.fmtCheckFile`, `mulk.auditFile`, `mulk.doctor`, `mulk.ciExamples`, and `mulk.restartLsp`.
  - Added `mulk.lsp.inlayHints` and `mulk.lsp.codeLens` toggles plus `mulk-lsp` signature help, Find All References (`Shift+F12`), and safe Symbol Rename (`F2`).
  - Expanded `snippets/mulk.code-snippets` with `mongo`, `dynamo`, `vectordb`, `redis`, `bullmq`, `sigv4`, `muid`, `ws`, `sse`, and `aead` templates.

---

## [0.2.0] — 2026-12-07

### Added
- **Initial Public `mulk-lang` Extension Foundation:**
  - Bundled TextMate grammar (`syntaxes/mulk.tmLanguage.json`), `language-configuration.json`, `snippets/mulk.code-snippets`, extension icon (`icon.png`), and `mulk-lsp` JSON-RPC bridge.
  - Implemented core commands (`mulk.runFile`, `mulk.checkFile`, `mulk.lintFile`, `mulk.testFile`, `mulk.testWorkspace`, `mulk.selfhostCheck`, `mulk.dbVerify`, `mulk.dbDiff`, `mulk.dbMigrate`, `mulk.webOpenApi`, `mulk.webServe`).
  - Registered `MulkDbg` zero-trust DAP adapter (`mulkdbg`), formatting (`mulk fmt`), hover, go-to-definition, document outline, completions, and diagnostics.
