const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');
const vscode = require('vscode');

let lspProc = null;
let outBuf = Buffer.alloc(0);
let reqId = 1;
let warnedMissingLsp = false;
const pendingReqs = new Map();
const docDiagnostics = vscode.languages.createDiagnosticCollection('mulk');
let statusBar = null;
const codeLensEmitter = vscode.EventEmitter ? new vscode.EventEmitter() : null;
const inlayHintEmitter = vscode.EventEmitter ? new vscode.EventEmitter() : null;
const semanticTokensEmitter = vscode.EventEmitter ? new vscode.EventEmitter() : null;
const changeTimers = new Map();

const SEMANTIC_TOKEN_TYPES = [
  'namespace', 'type', 'struct', 'enum', 'interface', 'function',
  'method', 'property', 'variable', 'parameter', 'keyword', 'modifier', 'number',
];
const SEMANTIC_TOKEN_MODIFIERS = ['declaration', 'readonly', 'secret', 'unit'];

function resolveWorkspaceOrHomeBinary(configKey, binBase) {
  const cfg = vscode.workspace.getConfiguration('mulk').get(configKey);
  if (cfg && cfg !== binBase) return cfg;
  const binName = process.platform === 'win32' ? `${binBase}.exe` : binBase;
  const folders = vscode.workspace.workspaceFolders || [];
  for (const folder of folders) {
    for (const profile of ['release', 'debug']) {
      const candidate = path.join(folder.uri.fsPath, 'stage0', 'target', profile, binName);
      if (fs.existsSync(candidate)) return candidate;
    }
  }
  const dotMulkBin = path.join(os.homedir(), '.mulk', 'bin', binName);
  if (fs.existsSync(dotMulkBin)) return dotMulkBin;
  return binBase;
}

function resolveLspPath() {
  return resolveWorkspaceOrHomeBinary('lsp.path', 'mulk-lsp');
}

function resolveCliPath() {
  return resolveWorkspaceOrHomeBinary('cli.path', 'mulk');
}

function sendLsp(msg) {
  if (!lspProc || !lspProc.stdin || !lspProc.stdin.writable) return;
  const body = Buffer.from(JSON.stringify(msg), 'utf8');
  const header = Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, 'ascii');
  lspProc.stdin.write(Buffer.concat([header, body]));
}

function sendRequest(method, params) {
  if (!lspProc || !lspProc.stdin || !lspProc.stdin.writable) {
    return Promise.resolve(null);
  }
  const id = reqId++;
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      pendingReqs.delete(id);
      resolve(null);
    }, 3500);
    pendingReqs.set(id, (result) => {
      clearTimeout(timer);
      resolve(result);
    });
    sendLsp({ jsonrpc: '2.0', id, method, params });
  });
}

function toVscodeRange(r) {
  return new vscode.Range(
    r.start.line,
    r.start.character,
    r.end.line,
    r.end.character,
  );
}

function updateStatusBar() {
  if (!statusBar) return;
  let errors = 0;
  docDiagnostics.forEach((_, list) => {
    for (const d of list) {
      if (d.severity === vscode.DiagnosticSeverity.Error) errors++;
    }
  });
  const compilerMode = vscode.workspace.getConfiguration('mulk').get('compiler', 'auto');
  statusBar.text = errors === 0 ? `$(sparkle) Mulk (${compilerMode === 'stage0' ? 'Stage-0' : 'Stage-2'}): Ready` : `$(error) Mulk: ${errors} issue(s)`;
  statusBar.tooltip = 'Mulk Predictive Language Server (Pure-Mulk Stage-2 · Zero-GC · Zero-Trust · Real-Time)';
  statusBar.show();
}

function handleMessage(msg) {
  if (msg.id !== undefined && pendingReqs.has(msg.id)) {
    const cb = pendingReqs.get(msg.id);
    pendingReqs.delete(msg.id);
    cb(msg.result !== undefined ? msg.result : null);
    return;
  }
  if (msg.method === 'textDocument/publishDiagnostics' && msg.params) {
    const uri = vscode.Uri.parse(msg.params.uri);
    const diags = (msg.params.diagnostics || []).map((d) => {
      const sev = d.severity === 2 ? vscode.DiagnosticSeverity.Warning : vscode.DiagnosticSeverity.Error;
      const diag = new vscode.Diagnostic(toVscodeRange(d.range), d.message, sev);
      diag.code = d.code;
      diag.source = d.source || 'mulk-lsp';
      return diag;
    });
    docDiagnostics.set(uri, diags);
    updateStatusBar();
  }
}

function mapSymbolKind(k) {
  const K = vscode.SymbolKind;
  if (k === 23) return K.Struct;
  if (k === 10) return K.Enum;
  if (k === 22) return K.EnumMember;
  if (k === 11) return K.Interface;
  if (k === 8) return K.Field;
  if (k === 5) return K.Class;
  return K.Function;
}

function toDocSymbol(sym) {
  const ds = new vscode.DocumentSymbol(
    sym.name,
    sym.detail || '',
    mapSymbolKind(sym.kind),
    toVscodeRange(sym.range),
    toVscodeRange(sym.selectionRange || sym.range),
  );
  if (Array.isArray(sym.children)) {
    ds.children = sym.children.map(toDocSymbol);
  }
  return ds;
}

function mapCompKind(k) {
  const CK = vscode.CompletionItemKind;
  switch (k) {
    case 2: return CK.Method;
    case 3: return CK.Function;
    case 5: return CK.Field;
    case 7: return CK.Struct;
    case 8: return CK.Interface;
    case 9: return CK.Module;
    case 11: return CK.Unit;
    case 12: return CK.Constant;
    case 13: return CK.Enum;
    case 14: return CK.Keyword;
    case 15: return CK.Snippet;
    case 20: return CK.EnumMember;
    case 25: return CK.TypeParameter;
    default: return CK.Text;
  }
}

function runMulkTerminalCommand(subArgs) {
  const cli = resolveCliPath();
  const compilerMode = vscode.workspace.getConfiguration('mulk').get('compiler', 'auto');
  const fullArgs = (compilerMode === 'stage2' || compilerMode === 'stage0')
    ? [`--compiler=${compilerMode}`, ...subArgs]
    : subArgs;
  const term = vscode.window.activeTerminal || vscode.window.createTerminal('Mulk');
  term.show(true);
  term.sendText(`${cli} ${fullArgs.join(' ')}`);
}

function syncDocToLsp(doc) {
  if (!doc || doc.languageId !== 'mulk') return;
  sendLsp({
    jsonrpc: '2.0',
    method: 'textDocument/didOpen',
    params: { textDocument: { uri: doc.uri.toString(), languageId: 'mulk', version: doc.version, text: doc.getText() } },
  });
}

function startLspProcess() {
  if (lspProc) {
    try {
      sendLsp({ jsonrpc: '2.0', id: reqId++, method: 'shutdown', params: null });
      sendLsp({ jsonrpc: '2.0', method: 'exit' });
      lspProc.kill();
    } catch (_) {}
    lspProc = null;
  }
  outBuf = Buffer.alloc(0);
  const bin = resolveLspPath();
  const proc = spawn(bin, [], { stdio: ['pipe', 'pipe', 'pipe'] });
  lspProc = proc;

  proc.on('error', (err) => {
    if (err && err.code === 'ENOENT') {
      if (!warnedMissingLsp) {
        warnedMissingLsp = true;
        vscode.window
          .showWarningMessage(
            `Mulk Language Server binary (${bin}) was not found. Install the Mulk toolchain or configure \`mulk.lsp.path\`.`,
            'Install Guide',
            'Open Settings',
          )
          .then((choice) => {
            if (choice === 'Install Guide') {
              vscode.commands.executeCommand('mulk.installGuide');
            } else if (choice === 'Open Settings') {
              vscode.commands.executeCommand('workbench.action.openSettings', 'mulk.lsp.path');
            }
          });
      }
    } else {
      vscode.window.showWarningMessage(`Mulk LSP failed to start (${bin}): ${err.message}`);
    }
    if (lspProc === proc) lspProc = null;
  });

  proc.stdout.on('data', (chunk) => {
    outBuf = Buffer.concat([outBuf, chunk]);
    while (true) {
      const sep = outBuf.indexOf('\r\n\r\n');
      if (sep === -1) break;
      const hdr = outBuf.slice(0, sep).toString('ascii');
      const m = /Content-Length:\s*(\d+)/i.exec(hdr);
      if (!m) break;
      const len = parseInt(m[1], 10);
      const total = sep + 4 + len;
      if (outBuf.length < total) break;
      const payload = outBuf.slice(sep + 4, total).toString('utf8');
      outBuf = outBuf.slice(total);
      try { handleMessage(JSON.parse(payload)); } catch (_) {}
    }
  });

  const folders = vscode.workspace.workspaceFolders || [];
  const rootUri = folders.length > 0 ? folders[0].uri.toString() : null;
  sendRequest('initialize', {
    processId: process.pid,
    rootUri,
    capabilities: {},
  });
  vscode.workspace.textDocuments.forEach(syncDocToLsp);
}

function activate(context) {
  if (vscode.window.createStatusBarItem) {
    statusBar = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 10);
    statusBar.command = 'mulk.checkFile';
    updateStatusBar();
    context.subscriptions.push(statusBar);
  }
  if (codeLensEmitter) context.subscriptions.push(codeLensEmitter);
  if (inlayHintEmitter) context.subscriptions.push(inlayHintEmitter);
  if (semanticTokensEmitter) context.subscriptions.push(semanticTokensEmitter);

  startLspProcess();

  const syncDoc = (doc) => {
    syncDocToLsp(doc);
    if (codeLensEmitter) codeLensEmitter.fire();
    if (inlayHintEmitter) inlayHintEmitter.fire();
    if (semanticTokensEmitter) semanticTokensEmitter.fire();
  };

  const scheduleSyncDoc = (doc) => {
    if (!doc || doc.languageId !== 'mulk') return;
    const key = doc.uri.toString();
    if (changeTimers.has(key)) clearTimeout(changeTimers.get(key));
    changeTimers.set(key, setTimeout(() => {
      changeTimers.delete(key);
      syncDoc(doc);
    }, 120));
  };

  context.subscriptions.push(
    docDiagnostics,
    vscode.workspace.onDidOpenTextDocument(syncDoc),
    vscode.workspace.onDidChangeTextDocument((e) => scheduleSyncDoc(e.document)),
    vscode.workspace.onDidSaveTextDocument(syncDoc),
    vscode.workspace.onDidCloseTextDocument((doc) => {
      const key = doc.uri.toString();
      if (changeTimers.has(key)) {
        clearTimeout(changeTimers.get(key));
        changeTimers.delete(key);
      }
      docDiagnostics.delete(doc.uri);
      sendLsp({ jsonrpc: '2.0', method: 'textDocument/didClose', params: { textDocument: { uri: key } } });
      updateStatusBar();
    }),
  );

  // 1. Intelligent Auto-Completion Provider (imports, HAL caps, SI units, record fields, AST symbols, snippets)
  if (vscode.languages.registerCompletionItemProvider) {
    context.subscriptions.push(
      vscode.languages.registerCompletionItemProvider(
        'mulk',
        {
          async provideCompletionItems(doc, pos) {
            const res = await sendRequest('textDocument/completion', {
              textDocument: { uri: doc.uri.toString() },
              position: { line: pos.line, character: pos.character },
            });
            const rawItems = (res && res.items) ? res.items : [];
            return rawItems.map((it) => {
              const ci = new vscode.CompletionItem(it.label, mapCompKind(it.kind));
              ci.detail = it.detail;
              if (it.documentation && it.documentation.value) {
                ci.documentation = new vscode.MarkdownString(it.documentation.value);
              }
              if (it.insertText) {
                ci.insertText = it.insertTextFormat === 2
                  ? new vscode.SnippetString(it.insertText)
                  : it.insertText;
              }
              return ci;
            });
          },
        },
        '.', ':', ' ', '@',
      ),
    );
  }

  // 1b. Predictive Inline Ghost-Text Completion Provider (`match` arms, `always cleanup`, `encrypt` keys, `@wcet` fixes)
  if (vscode.languages.registerInlineCompletionItemProvider && vscode.InlineCompletionItem) {
    context.subscriptions.push(
      vscode.languages.registerInlineCompletionItemProvider('mulk', {
        async provideInlineCompletionItems(doc, pos) {
          const enabled = vscode.workspace.getConfiguration('mulk').get('lsp.inlinePredictions', true);
          if (!enabled) return [];
          const res = await sendRequest('mulk/predictCompletion', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          const rawItems = (res && Array.isArray(res.items)) ? res.items : [];
          return rawItems
            .filter((it) => it && typeof it.insertText === 'string' && it.insertText.length > 0)
            .map((it) => {
              const range = it.range ? toVscodeRange(it.range) : new vscode.Range(pos, pos);
              return new vscode.InlineCompletionItem(it.insertText, range);
            });
        },
      }),
    );
  }

  // 2. Rich Markdown Hover Provider
  if (vscode.languages.registerHoverProvider) {
    context.subscriptions.push(
      vscode.languages.registerHoverProvider('mulk', {
        async provideHover(doc, pos) {
          const res = await sendRequest('textDocument/hover', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          if (!res || !res.contents || !res.contents.value) return null;
          return new vscode.Hover(new vscode.MarkdownString(res.contents.value));
        },
      }),
    );
  }

  // 3. Go-to-Definition Provider
  if (vscode.languages.registerDefinitionProvider) {
    context.subscriptions.push(
      vscode.languages.registerDefinitionProvider('mulk', {
        async provideDefinition(doc, pos) {
          const res = await sendRequest('textDocument/definition', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          if (!res || !res.uri || !res.range) return null;
          return new vscode.Location(vscode.Uri.parse(res.uri), toVscodeRange(res.range));
        },
      }),
    );
  }

  // 4. Outline & Breadcrumbs Document Symbol Provider
  if (vscode.languages.registerDocumentSymbolProvider) {
    context.subscriptions.push(
      vscode.languages.registerDocumentSymbolProvider('mulk', {
        async provideDocumentSymbols(doc) {
          const res = await sendRequest('textDocument/documentSymbol', {
            textDocument: { uri: doc.uri.toString() },
          });
          return Array.isArray(res) ? res.map(toDocSymbol) : [];
        },
      }),
    );
  }

  // 5. Canonical Formatter (`mulk fmt`) Provider
  if (vscode.languages.registerDocumentFormattingEditProvider) {
    context.subscriptions.push(
      vscode.languages.registerDocumentFormattingEditProvider('mulk', {
        async provideDocumentFormattingEdits(doc) {
          const res = await sendRequest('textDocument/formatting', {
            textDocument: { uri: doc.uri.toString() },
            options: { tabSize: 4, insertSpaces: true },
          });
          if (!Array.isArray(res)) return [];
          return res.map((ed) => new vscode.TextEdit(toVscodeRange(ed.range), ed.newText));
        },
      }),
    );
  }

  // 6. Security & Capability Quick-Fix CodeAction Provider (`[E0501]`, `[E0602]`)
  if (vscode.languages.registerCodeActionsProvider) {
    context.subscriptions.push(
      vscode.languages.registerCodeActionsProvider('mulk', {
        async provideCodeActions(doc, range, ctx) {
          const res = await sendRequest('textDocument/codeAction', {
            textDocument: { uri: doc.uri.toString() },
            range: range
              ? {
                  start: { line: range.start.line, character: range.start.character },
                  end: { line: range.end.line, character: range.end.character },
                }
              : undefined,
            context: ctx && Array.isArray(ctx.diagnostics)
              ? {
                  diagnostics: ctx.diagnostics.map((d) => ({
                    range: {
                      start: { line: d.range.start.line, character: d.range.start.character },
                      end: { line: d.range.end.line, character: d.range.end.character },
                    },
                    code: d.code,
                    message: d.message,
                  })),
                }
              : undefined,
          });
          if (!Array.isArray(res)) return [];
          return res.map((a) => {
            const act = new vscode.CodeAction(a.title, vscode.CodeActionKind.QuickFix);
            if (a.edit && a.edit.changes) {
              const we = new vscode.WorkspaceEdit();
              for (const [u, edits] of Object.entries(a.edit.changes)) {
                const targetUri = vscode.Uri.parse(u);
                for (const ed of edits) {
                  we.replace(targetUri, toVscodeRange(ed.range), ed.newText);
                }
              }
              act.edit = we;
            }
            return act;
          });
        },
      }),
    );
  }

  // 7. Signature Help Provider (live parameter hints on `(` and `,`)
  if (vscode.languages.registerSignatureHelpProvider) {
    context.subscriptions.push(
      vscode.languages.registerSignatureHelpProvider(
        'mulk',
        {
          async provideSignatureHelp(doc, pos) {
            const res = await sendRequest('textDocument/signatureHelp', {
              textDocument: { uri: doc.uri.toString() },
              position: { line: pos.line, character: pos.character },
            });
            if (!res || !Array.isArray(res.signatures) || res.signatures.length === 0) return null;
            const sh = new vscode.SignatureHelp();
            sh.activeSignature = res.activeSignature || 0;
            sh.activeParameter = res.activeParameter || 0;
            sh.signatures = res.signatures.map((s) => {
              const docMd = s.documentation && s.documentation.value
                ? new vscode.MarkdownString(s.documentation.value)
                : undefined;
              const sigInfo = new vscode.SignatureInformation(s.label, docMd);
              sigInfo.parameters = (s.parameters || []).map((p) => new vscode.ParameterInformation(p.label));
              return sigInfo;
            });
            return sh;
          },
        },
        '(', ',',
      ),
    );
  }

  // 8. Find All References Provider
  if (vscode.languages.registerReferenceProvider) {
    context.subscriptions.push(
      vscode.languages.registerReferenceProvider('mulk', {
        async provideReferences(doc, pos) {
          const res = await sendRequest('textDocument/references', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          if (!Array.isArray(res)) return [];
          return res
            .filter((loc) => loc && loc.uri && loc.range)
            .map((loc) => new vscode.Location(vscode.Uri.parse(loc.uri), toVscodeRange(loc.range)));
        },
      }),
    );
  }

  // 9. Safe Symbol Rename Provider
  if (vscode.languages.registerRenameProvider) {
    context.subscriptions.push(
      vscode.languages.registerRenameProvider('mulk', {
        async prepareRename(doc, pos) {
          const res = await sendRequest('textDocument/prepareRename', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          if (!res || !res.range) return null;
          return { range: toVscodeRange(res.range), placeholder: res.placeholder || '' };
        },
        async provideRenameEdits(doc, pos, newName) {
          const res = await sendRequest('textDocument/rename', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
            newName,
          });
          if (!res || !res.changes) return null;
          const we = new vscode.WorkspaceEdit();
          for (const [u, edits] of Object.entries(res.changes)) {
            const targetUri = vscode.Uri.parse(u);
            for (const ed of edits) {
              we.replace(targetUri, toVscodeRange(ed.range), ed.newText);
            }
          }
          return we;
        },
      }),
    );
  }

  // 10. Inline CodeLens Actions (Run Task / Run Test / OpenAPI / Serve / Verify DB)
  if (vscode.languages.registerCodeLensProvider) {
    context.subscriptions.push(
      vscode.languages.registerCodeLensProvider('mulk', {
        onDidChangeCodeLenses: codeLensEmitter ? codeLensEmitter.event : undefined,
        async provideCodeLenses(doc) {
          const enabled = vscode.workspace.getConfiguration('mulk').get('lsp.codeLens', true);
          if (!enabled) return [];
          const res = await sendRequest('textDocument/codeLens', {
            textDocument: { uri: doc.uri.toString() },
          });
          if (!Array.isArray(res)) return [];
          return res.map((lens) => new vscode.CodeLens(toVscodeRange(lens.range), lens.command));
        },
      }),
    );
  }

  // 11. Inferred Type & SI Unit Inlay Hints
  if (vscode.languages.registerInlayHintsProvider && vscode.InlayHint) {
    context.subscriptions.push(
      vscode.languages.registerInlayHintsProvider('mulk', {
        onDidChangeInlayHints: inlayHintEmitter ? inlayHintEmitter.event : undefined,
        async provideInlayHints(doc) {
          const enabled = vscode.workspace.getConfiguration('mulk').get('lsp.inlayHints', true);
          if (!enabled) return [];
          const res = await sendRequest('textDocument/inlayHint', {
            textDocument: { uri: doc.uri.toString() },
          });
          if (!Array.isArray(res)) return [];
          return res.map((h) => {
            const pos = new vscode.Position(h.position.line, h.position.character);
            const hint = new vscode.InlayHint(pos, h.label, vscode.InlayHintKind ? vscode.InlayHintKind.Type : 1);
            hint.paddingRight = !!h.paddingRight;
            return hint;
          });
        },
      }),
    );
  }

  // 11b. Code Folding Ranges Provider (blocks & nested /* ... */ comments)
  if (vscode.languages.registerFoldingRangeProvider && vscode.FoldingRange) {
    context.subscriptions.push(
      vscode.languages.registerFoldingRangeProvider('mulk', {
        async provideFoldingRanges(doc) {
          const res = await sendRequest('textDocument/foldingRange', {
            textDocument: { uri: doc.uri.toString() },
          });
          if (!Array.isArray(res)) return [];
          return res.map((r) => new vscode.FoldingRange(
            r.startLine,
            r.endLine,
            r.kind === 'comment' && vscode.FoldingRangeKind ? vscode.FoldingRangeKind.Comment : undefined,
          ));
        },
      }),
    );
  }

  // 11c. Workspace Symbol Search (`Cmd+T`)
  if (vscode.languages.registerWorkspaceSymbolProvider && vscode.SymbolInformation) {
    context.subscriptions.push(
      vscode.languages.registerWorkspaceSymbolProvider({
        async provideWorkspaceSymbols(query) {
          const res = await sendRequest('workspace/symbol', { query: query || '' });
          if (!Array.isArray(res)) return [];
          return res
            .filter((s) => s && s.location && s.location.uri && s.location.range)
            .map((s) => new vscode.SymbolInformation(
              s.name,
              mapSymbolKind(s.kind),
              '',
              new vscode.Location(vscode.Uri.parse(s.location.uri), toVscodeRange(s.location.range)),
            ));
        },
      }),
    );
  }

  // 11d. Semantic Tokens Highlighting (secret taint, unit literals, @attributes, types)
  if (vscode.languages.registerDocumentSemanticTokensProvider && vscode.SemanticTokensLegend && vscode.SemanticTokens) {
    const legend = new vscode.SemanticTokensLegend(SEMANTIC_TOKEN_TYPES, SEMANTIC_TOKEN_MODIFIERS);
    context.subscriptions.push(
      vscode.languages.registerDocumentSemanticTokensProvider(
        'mulk',
        {
          onDidChangeSemanticTokens: semanticTokensEmitter ? semanticTokensEmitter.event : undefined,
          async provideDocumentSemanticTokens(doc) {
            const enabled = vscode.workspace.getConfiguration('mulk').get('lsp.semanticTokens', true);
            if (!enabled) return new vscode.SemanticTokens(new Uint32Array(0));
            const res = await sendRequest('textDocument/semanticTokens/full', {
              textDocument: { uri: doc.uri.toString() },
            });
            const data = (res && Array.isArray(res.data)) ? res.data : [];
            return new vscode.SemanticTokens(new Uint32Array(data));
          },
        },
        legend,
      ),
    );
  }

  // 12. MulkDbg DAP Adapter & Command Palette Actions
  if (vscode.debug && vscode.debug.registerDebugAdapterDescriptorFactory) {
    context.subscriptions.push(
      vscode.debug.registerDebugAdapterDescriptorFactory('mulkdbg', {
        createDebugAdapterDescriptor() {
          return new vscode.DebugAdapterExecutable(resolveCliPath(), ['dap']);
        },
      }),
    );
  }

  if (vscode.commands && vscode.commands.registerCommand) {
    context.subscriptions.push(
      vscode.commands.registerCommand('mulk.runFile', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['run', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.checkFile', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['check', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.testWorkspace', () => {
        runMulkTerminalCommand(['test', 'examples']);
      }),
      vscode.commands.registerCommand('mulk.testFile', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['test', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.selfhostCheck', () => {
        runMulkTerminalCommand(['selfhost']);
      }),
      vscode.commands.registerCommand('mulk.lintFile', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['lint', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.dbVerify', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['db', 'verify', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.dbDiff', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['db', 'diff', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.dbMigrate', () => {
        runMulkTerminalCommand(['db', 'migrate', '--diag=json']);
      }),
      vscode.commands.registerCommand('mulk.webOpenApi', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['web', 'openapi', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.webServe', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          const cfg = vscode.workspace.getConfiguration('mulk');
          const workers = cfg.get('serve.workers', 4);
          const timeoutMs = cfg.get('serve.timeoutMs', 5000);
          const logFmt = cfg.get('serve.logFormat', 'json');
          const args = ['serve', JSON.stringify(ed.document.uri.fsPath), `--workers=${workers}`, `--timeout-ms=${timeoutMs}`];
          if (logFmt === 'json') args.push('--log=json');
          runMulkTerminalCommand(args);
        }
      }),
      vscode.commands.registerCommand('mulk.webServeTls', async () => {
        const ed = vscode.window.activeTextEditor;
        if (!ed || ed.document.languageId !== 'mulk') return;
        const cfg = vscode.workspace.getConfiguration('mulk');
        let cert = cfg.get('serve.tlsCert', '');
        let key = cfg.get('serve.tlsKey', '');
        if (!cert && vscode.window.showInputBox) {
          cert = await vscode.window.showInputBox({ prompt: 'Path to TLS 1.3 PEM certificate (--tls-cert)', placeHolder: 'certs/cert.pem' }) || '';
        }
        if (!key && cert && vscode.window.showInputBox) {
          key = await vscode.window.showInputBox({ prompt: 'Path to TLS 1.3 PEM private key (--tls-key)', placeHolder: 'certs/key.pem' }) || '';
        }
        const workers = cfg.get('serve.workers', 4);
        const timeoutMs = cfg.get('serve.timeoutMs', 5000);
        const logFmt = cfg.get('serve.logFormat', 'json');
        const args = ['serve', JSON.stringify(ed.document.uri.fsPath), `--workers=${workers}`, `--timeout-ms=${timeoutMs}`];
        if (logFmt === 'json') args.push('--log=json');
        if (cert && key) {
          args.push(`--tls-cert=${JSON.stringify(cert)}`, `--tls-key=${JSON.stringify(key)}`);
        }
        runMulkTerminalCommand(args);
      }),
      vscode.commands.registerCommand('mulk.buildLlvm', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['build', JSON.stringify(ed.document.uri.fsPath), '--emit-llvm', '--emit-ir']);
        }
      }),
      vscode.commands.registerCommand('mulk.buildRelease', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['build', '--release', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.buildFreestanding', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['build', '--profile=freestanding', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.buildWasi', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['build', '--emit-wasm', '--target=wasm32-wasip3', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.buildMlir', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['build', '--emit-mlir', '--emit-ir', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.buildPtx', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['build', '--emit-ptx', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.buildSpirv', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['build', '--emit-spirv', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.buildStandaloneElf', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['build', '--emit-standalone-elf', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.flashDryRun', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          const board = vscode.workspace.getConfiguration('mulk').get('flash.board', 'stm32u575');
          runMulkTerminalCommand(['flash', '--dry-run', `--board=${board}`, '--diag=json', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.monitorFile', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['monitor', '--ticks=5', '--diag=json', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.kernelInspect', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['kernel', '--diag=json', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.playWasi', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['play', JSON.stringify(ed.document.uri.fsPath), '--diag=json']);
        }
      }),
      vscode.commands.registerCommand('mulk.quantFile', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['quant', '--dtype=int8', '--diag=json', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.probeHardware', () => {
        runMulkTerminalCommand(['probe', '--diag=json']);
      }),
      vscode.commands.registerCommand('mulk.bindgenFile', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['bindgen', JSON.stringify(ed.document.uri.fsPath), '--diag=json']);
        }
      }),
      vscode.commands.registerCommand('mulk.simFile', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['sim', JSON.stringify(ed.document.uri.fsPath), '--ticks=5', '--diag=json']);
        }
      }),
      vscode.commands.registerCommand('mulk.benchFile', () => {
        runMulkTerminalCommand(['bench', '--diag=json']);
      }),
      vscode.commands.registerCommand('mulk.docTest', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['doc', '--test', JSON.stringify(ed.document.uri.fsPath)]);
        } else {
          runMulkTerminalCommand(['doc', '--test', 'std']);
        }
      }),
      vscode.commands.registerCommand('mulk.profileFile', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['profile', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.docPreview', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['doc', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.docCheck', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['doc', '--check', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.dockerGen', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['docker', JSON.stringify(ed.document.uri.fsPath), '--compose']);
        }
      }),
      vscode.commands.registerCommand('mulk.fmtCheckFile', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['fmt', '--check', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.auditFile', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          runMulkTerminalCommand(['audit', '--diag=json', JSON.stringify(ed.document.uri.fsPath)]);
        }
      }),
      vscode.commands.registerCommand('mulk.doctor', () => {
        runMulkTerminalCommand(['doctor']);
      }),
      vscode.commands.registerCommand('mulk.ciExamples', () => {
        runMulkTerminalCommand(['ci', 'examples']);
      }),
      vscode.commands.registerCommand('mulk.restartLsp', () => {
        warnedMissingLsp = false;
        startLspProcess();
        vscode.window.showInformationMessage('Mulk Language Server (mulk-lsp) restarted.');
      }),
      vscode.commands.registerCommand('mulk.installGuide', () => {
        vscode.env.openExternal(vscode.Uri.parse('https://github.com/mulklang/mulk#install'));
      }),
    );
  }
}

function deactivate() {
  for (const t of changeTimers.values()) clearTimeout(t);
  changeTimers.clear();
  for (const [, cb] of pendingReqs) cb(null);
  pendingReqs.clear();
  if (lspProc) {
    try {
      sendLsp({ jsonrpc: '2.0', id: reqId++, method: 'shutdown', params: null });
      sendLsp({ jsonrpc: '2.0', method: 'exit' });
      lspProc.kill();
    } catch (_) {}
    lspProc = null;
  }
}

module.exports = { activate, deactivate, resolveLspPath, resolveCliPath };
