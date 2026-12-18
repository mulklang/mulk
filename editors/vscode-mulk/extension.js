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
const inspectCache = new Map();
const docDiagnostics = vscode.languages.createDiagnosticCollection('mulk');
let statusBar = null;
let langStatusItem = null;
let activeDebugFrameId = null;
let mdPreviewPanel = null;
let mdPreviewDocUri = null;
const codeLensEmitter = vscode.EventEmitter ? new vscode.EventEmitter() : null;
const inlayHintEmitter = vscode.EventEmitter ? new vscode.EventEmitter() : null;
const semanticTokensEmitter = vscode.EventEmitter ? new vscode.EventEmitter() : null;
const inspectorTreeEmitter = vscode.EventEmitter ? new vscode.EventEmitter() : null;
let inspectorPanel = null;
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

function escapeHtml(s) {
  return String(s || '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function findClosestManifestRoot(filePath) {
  if (!filePath) return null;
  let dir = path.dirname(filePath);
  for (let i = 0; i < 8; i++) {
    const toml = path.join(dir, 'Mulk.toml');
    if (fs.existsSync(toml)) return dir;
    const parent = path.dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  return null;
}

function parseSimpleManifest(rootDir) {
  if (!rootDir) return null;
  const tomlPath = path.join(rootDir, 'Mulk.toml');
  const lockPath = path.join(rootDir, 'Mulk.lock');
  if (!fs.existsSync(tomlPath)) return null;
  const raw = fs.readFileSync(tomlPath, 'utf8');
  const getStr = (k) => {
    const m = new RegExp(`^${k}\\s*=\\s*"([^"]*)"`, 'm').exec(raw);
    return m ? m[1] : '';
  };
  const getBool = (k) => {
    const m = new RegExp(`^${k}\\s*=\\s*(true|false)`, 'm').exec(raw);
    return m ? m[1] : '';
  };
  return {
    rootDir,
    name: getStr('name') || path.basename(rootDir),
    version: getStr('version') || '0.1.0',
    edition: getStr('edition') || '2027',
    allowBuildScripts: getBool('allowBuildScripts') || 'false',
    requireSignedPackages: getBool('requireSignedPackages') || 'true',
    hasLock: fs.existsSync(lockPath),
  };
}

function highlightMulkHtml(code) {
  const kws = new Set([
    'module', 'import', 'task', 'func', 'fn', 'record', 'table', 'enum', 'trait', 'impl',
    'test', 'route', 'endpoint', 'durable', 'let', 'var', 'read', 'edit', 'take', 'secret',
    'every', 'memory', 'noHeap', 'heap', 'arena', 'allow', 'requires', 'ensures', 'throws',
    'latest', 'or', 'orFail', 'fail', 'always', 'onFail', 'where', 'if', 'else', 'match',
    'for', 'while', 'break', 'continue', 'in', 'return', 'send', 'to', 'parallel', 'race',
    'within', 'supervise', 'encrypt', 'with', 'using', 'on', 'true', 'false',
  ]);
  const types = new Set([
    'i64', 'i32', 'u64', 'u32', 'u8', 'f64', 'f32', 'f16', 'bf16', 'int8', 'int4', 'bool',
    'str', 'Text', 'TextBuf', 'Bytes', 'Own', 'List', 'Map', 'Set', 'Lock', 'ReadWrite',
    'Atomic', 'Option', 'Result', 'Some', 'None', 'Ok', 'Err', 'Muid', 'Uuid', 'Sealed',
    'TempC', 'TempF', 'DeltaC', 'Kelvin', 'Meters', 'Radians', 'NewtonMeters', 'Duration',
    'Tensor', 'StaticArena', 'Channel', 'Port', 'Url', 'Email',
  ]);
  return String(code || '').split('\n').map((line) => {
    let out = '';
    let i = 0;
    while (i < line.length) {
      if (line[i] === '/' && line[i + 1] === '/') {
        out += `<span class="mk-cmt">${escapeHtml(line.slice(i))}</span>`;
        break;
      }
      if (line[i] === '"') {
        let j = i + 1;
        while (j < line.length) {
          if (line[j] === '\\' && j + 1 < line.length) j += 2;
          else if (line[j] === '"') { j++; break; }
          else j++;
        }
        out += `<span class="mk-str">${escapeHtml(line.slice(i, j))}</span>`;
        i = j;
        continue;
      }
      if (line[i] === '@') {
        let j = i + 1;
        while (j < line.length && /[A-Za-z0-9_]/.test(line[j])) j++;
        out += `<span class="mk-attr">${escapeHtml(line.slice(i, j))}</span>`;
        i = j;
        continue;
      }
      if (/[0-9]/.test(line[i])) {
        let j = i;
        while (j < line.length && /[A-Za-z0-9_.]/.test(line[j])) j++;
        out += `<span class="mk-num">${escapeHtml(line.slice(i, j))}</span>`;
        i = j;
        continue;
      }
      if (/[A-Za-z_]/.test(line[i])) {
        let j = i;
        while (j < line.length && /[A-Za-z0-9_]/.test(line[j])) j++;
        const word = line.slice(i, j);
        if (kws.has(word)) out += `<span class="mk-kw">${word}</span>`;
        else if (types.has(word)) out += `<span class="mk-ty">${word}</span>`;
        else out += escapeHtml(word);
        i = j;
        continue;
      }
      out += escapeHtml(line[i]);
      i++;
    }
    return out;
  }).join('\n');
}

function renderMdInlineHtml(txt) {
  let out = '';
  let i = 0;
  const s = String(txt || '');
  while (i < s.length) {
    if (s[i] === '`') {
      const end = s.indexOf('`', i + 1);
      if (end > i) {
        out += `<code>${escapeHtml(s.slice(i + 1, end))}</code>`;
        i = end + 1;
        continue;
      }
    }
    if (s[i] === '[') {
      const rb = s.indexOf(']', i + 1);
      if (rb > i && s[rb + 1] === '(') {
        const rp = s.indexOf(')', rb + 2);
        if (rp > rb) {
          const label = s.slice(i + 1, rb);
          const url = s.slice(rb + 2, rp).trim();
          const low = url.toLowerCase();
          if (url && !low.startsWith('javascript:') && !low.startsWith('vbscript:') && !low.startsWith('data:')) {
            out += `<a href="${escapeHtml(url)}">${renderMdInlineHtml(label)}</a>`;
          } else {
            out += escapeHtml(label);
          }
          i = rp + 1;
          continue;
        }
      }
    }
    if ((s[i] === '*' && s[i + 1] === '*') || (s[i] === '_' && s[i + 1] === '_')) {
      const mk = s.slice(i, i + 2);
      const end = s.indexOf(mk, i + 2);
      if (end > i + 1) {
        out += `<strong>${renderMdInlineHtml(s.slice(i + 2, end))}</strong>`;
        i = end + 2;
        continue;
      }
    }
    if (s[i] === '*' && s[i + 1] !== ' ') {
      const end = s.indexOf('*', i + 1);
      if (end > i + 1) {
        out += `<em>${renderMdInlineHtml(s.slice(i + 1, end))}</em>`;
        i = end + 1;
        continue;
      }
    }
    out += escapeHtml(s[i]);
    i++;
  }
  return out;
}

function parseMarkdownBlocks(mdText) {
  const lines = String(mdText || '').split('\n');
  const headings = [];
  const codeBlocks = [];
  let inFence = false;
  let fenceLang = '';
  let fenceStart = 0;
  let buf = [];
  for (let i = 0; i < lines.length; i++) {
    const tr = lines[i].trim();
    if (tr.startsWith('```') || tr.startsWith('~~~')) {
      if (!inFence) {
        inFence = true;
        fenceLang = tr.replace(/^[`~]+/, '').trim();
        fenceStart = i;
        buf = [];
      } else {
        inFence = false;
        codeBlocks.push({ lang: fenceLang, line: fenceStart, endLine: i, code: buf.join('\n') });
      }
      continue;
    }
    if (inFence) {
      buf.push(lines[i]);
      continue;
    }
    const hm = /^(#{1,6})\s+(.+)$/.exec(tr);
    if (hm) {
      const slug = hm[2].toLowerCase().replace(/[^a-z0-9 -_]/g, '').replace(/\s+/g, '-');
      headings.push({ level: hm[1].length, text: hm[2].trim(), slug, line: i });
    }
  }
  return { headings, codeBlocks };
}

function renderMulkMarkdownPreview(mdText, title) {
  const { headings, codeBlocks } = parseMarkdownBlocks(mdText);
  const lines = String(mdText || '').split('\n');
  const htmlParts = [];
  let inFence = false;
  let fenceLang = '';
  let fenceBuf = [];
  let snippetIdx = 0;
  let inUl = false;
  let inOl = false;
  let inTable = false;

  const closeOpen = () => {
    if (inUl) { htmlParts.push('</ul>'); inUl = false; }
    if (inOl) { htmlParts.push('</ol>'); inOl = false; }
    if (inTable) { htmlParts.push('</tbody></table>'); inTable = false; }
  };

  for (const raw of lines) {
    const tr = raw.trim();
    if (tr.startsWith('```') || tr.startsWith('~~~')) {
      if (!inFence) {
        closeOpen();
        inFence = true;
        fenceLang = tr.replace(/^[`~]+/, '').trim();
        fenceBuf = [];
      } else {
        inFence = false;
        const codeStr = fenceBuf.join('\n');
        const lower = fenceLang.toLowerCase();
        const isMulk = lower === 'mulk' || lower === 'mlk';
        const bodyHtml = isMulk ? highlightMulkHtml(codeStr) : escapeHtml(codeStr);
        const actionsHtml = isMulk
          ? `<button class="btn" onclick="vscode.postMessage({type:'checkSnippet',idx:${snippetIdx}})">✓ Check</button><button class="btn" onclick="vscode.postMessage({type:'runSnippet',idx:${snippetIdx}})">▶ Run</button>`
          : '';
        if (isMulk) snippetIdx++;
        htmlParts.push(`<div class="code-wrap"><div class="code-bar"><span>${escapeHtml(fenceLang || 'text')}</span><div>${actionsHtml}</div></div><pre><code>${bodyHtml}</code></pre></div>`);
      }
      continue;
    }
    if (inFence) { fenceBuf.push(raw); continue; }
    if (!tr) { closeOpen(); continue; }
    const hm = /^(#{1,6})\s+(.+)$/.exec(tr);
    if (hm) {
      closeOpen();
      const slug = hm[2].toLowerCase().replace(/[^a-z0-9 -_]/g, '').replace(/\s+/g, '-');
      htmlParts.push(`<h${hm[1].length} id="${escapeHtml(slug)}">${renderMdInlineHtml(hm[2])}</h${hm[1].length}>`);
      continue;
    }
    if (/^(-{3,}|\*{3,}|_{3,})$/.test(tr)) { closeOpen(); htmlParts.push('<hr/>'); continue; }
    if (tr.startsWith('>')) { closeOpen(); htmlParts.push(`<blockquote><p>${renderMdInlineHtml(tr.slice(1).trim())}</p></blockquote>`); continue; }
    if (/^[-*+]\s+/.test(tr)) {
      if (inOl || inTable) closeOpen();
      if (!inUl) { htmlParts.push('<ul>'); inUl = true; }
      const item = tr.replace(/^[-*+]\s+/, '');
      if (/^\[[xX]\]\s+/.test(item)) htmlParts.push(`<li><input type="checkbox" checked disabled/> ${renderMdInlineHtml(item.slice(4))}</li>`);
      else if (/^\[ \]\s+/.test(item)) htmlParts.push(`<li><input type="checkbox" disabled/> ${renderMdInlineHtml(item.slice(4))}</li>`);
      else htmlParts.push(`<li>${renderMdInlineHtml(item)}</li>`);
      continue;
    }
    if (/^\d+\.\s+/.test(tr)) {
      if (inUl || inTable) closeOpen();
      if (!inOl) { htmlParts.push('<ol>'); inOl = true; }
      htmlParts.push(`<li>${renderMdInlineHtml(tr.replace(/^\d+\.\s+/, ''))}</li>`);
      continue;
    }
    if (tr.startsWith('|') && tr.endsWith('|')) {
      if (/^[\s|:-]+$/.test(tr)) continue;
      if (inUl || inOl) closeOpen();
      const cells = tr.slice(1, -1).split('|').map((c) => c.trim());
      if (!inTable) {
        htmlParts.push(`<table><thead><tr>${cells.map((c) => `<th>${renderMdInlineHtml(c)}</th>`).join('')}</tr></thead><tbody>`);
        inTable = true;
      } else {
        htmlParts.push(`<tr>${cells.map((c) => `<td>${renderMdInlineHtml(c)}</td>`).join('')}</tr>`);
      }
      continue;
    }
    closeOpen();
    htmlParts.push(`<p>${renderMdInlineHtml(tr)}</p>`);
  }
  closeOpen();
  const tocHtml = headings.map((h) => `<a style="padding-left:${(h.level - 1) * 10}px" href="#${escapeHtml(h.slug)}">${escapeHtml(h.text)}</a>`).join('');
  return `<!DOCTYPE html><html><head><meta charset="utf-8"/><style>
  body{margin:0;display:flex;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;background:#0d1117;color:#e6edf3;line-height:1.65;}
  aside{width:230px;flex-shrink:0;border-right:1px solid #30363d;padding:16px 12px;position:sticky;top:0;height:100vh;overflow:auto;}
  aside h4{margin:0 0 8px;font-size:11px;text-transform:uppercase;color:#8b949e;letter-spacing:.05em;}
  aside a{display:block;color:#8b949e;text-decoration:none;font-size:13px;padding:3px 6px;border-radius:5px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;}
  aside a:hover{background:#161b22;color:#e6edf3;}
  main{flex:1;padding:24px 36px;max-width:900px;overflow-wrap:anywhere;}
  .code-wrap{border:1px solid #30363d;border-radius:8px;margin:12px 0;background:#161b22;overflow:hidden;}
  .code-bar{display:flex;justify-content:space-between;align-items:center;padding:4px 12px;border-bottom:1px solid #30363d;font-size:12px;color:#8b949e;}
  .btn{background:#21262d;color:#e6edf3;border:1px solid #30363d;border-radius:4px;padding:2px 8px;margin-left:6px;cursor:pointer;font-size:11px;}
  .btn:hover{background:#30363d;}
  pre{margin:0;padding:12px 16px;overflow:auto;} code{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:.9em;}
  :not(pre)>code{background:#161b22;padding:2px 5px;border-radius:4px;}
  .mk-kw{color:#ff7b72;font-weight:600;}.mk-ty{color:#d2a8ff;}.mk-str{color:#a5d6ff;}.mk-num{color:#79c0ff;}.mk-attr{color:#ffa657;}.mk-cmt{color:#8b949e;font-style:italic;}
  a{color:#58a6ff;}blockquote{margin:10px 0;padding:4px 14px;border-left:4px solid #30363d;color:#8b949e;}
  table{border-collapse:collapse;width:100%;margin:10px 0;}th,td{border:1px solid #30363d;padding:6px 10px;text-align:left;}th{background:#161b22;}
  </style></head><body>
  <aside><h4>${escapeHtml(title || 'Markdown Preview')}</h4><div style="font-size:11px;color:#8b949e;margin-bottom:10px;">${headings.length} headings · ${codeBlocks.length} code blocks</div>${tocHtml}</aside>
  <main>${htmlParts.join('\n')}</main>
  <script>const vscode = acquireVsCodeApi ? acquireVsCodeApi() : { postMessage(){} };</script>
  </body></html>`;
}

function updateMdPreviewIfOpen(doc) {
  if (!mdPreviewPanel || !doc || doc.languageId !== 'markdown') return;
  if (mdPreviewDocUri && doc.uri.toString() !== mdPreviewDocUri) return;
  mdPreviewPanel.title = `Preview: ${path.basename(doc.uri.fsPath || 'Markdown')}`;
  mdPreviewPanel.webview.html = renderMulkMarkdownPreview(doc.getText(), path.basename(doc.uri.fsPath || 'Markdown'));
}

function runMulkSnippetInTemp(code, action) {
  const tmpFile = path.join(os.tmpdir(), `mulk_md_snip_${Date.now()}.mlk`);
  fs.writeFileSync(tmpFile, code, 'utf8');
  runMulkTerminalCommand([action, JSON.stringify(tmpFile)]);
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
  const activeEd = vscode.window.activeTextEditor;
  const inspect = activeEd && activeEd.document.languageId === 'mulk'
    ? inspectCache.get(activeEd.document.uri.toString())
    : null;
  const capsSummary = inspect && Array.isArray(inspect.capabilities) && inspect.capabilities.length > 0
    ? ` · [${inspect.capabilities.join(',')}]`
    : '';
  statusBar.text = errors === 0
    ? `$(shield) Mulk (${compilerMode === 'stage0' ? 'Stage-0' : 'Stage-2'}${capsSummary}): Ready`
    : `$(error) Mulk: ${errors} issue(s)`;
  statusBar.tooltip = 'Mulk Zero-Trust Language Server · Click to check current file or open Inspector';
  statusBar.show();
  if (langStatusItem) {
    langStatusItem.text = `Mulk ${compilerMode === 'stage0' ? 'Stage-0' : 'Stage-2'}`;
    langStatusItem.detail = errors === 0
      ? (inspect ? `${inspect.moduleName} · zero-trust ok` : 'Language Server Ready')
      : `${errors} compiler issue(s)`;
    if (vscode.LanguageStatusSeverity) {
      langStatusItem.severity = errors > 0
        ? vscode.LanguageStatusSeverity.Error
        : vscode.LanguageStatusSeverity.Information;
    }
  }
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
      if (Array.isArray(d.relatedInformation) && d.relatedInformation.length > 0 && vscode.DiagnosticRelatedInformation && vscode.Location) {
        diag.relatedInformation = d.relatedInformation
          .filter((ri) => ri && ri.location && ri.location.uri && ri.location.range)
          .map((ri) => new vscode.DiagnosticRelatedInformation(
            new vscode.Location(vscode.Uri.parse(ri.location.uri), toVscodeRange(ri.location.range)),
            ri.message || '',
          ));
      }
      return diag;
    });
    docDiagnostics.set(uri, diags);
    refreshInspectCache(msg.params.uri);
    updateStatusBar();
  }
}

async function refreshInspectCache(uriStr) {
  if (!uriStr) return;
  const info = await sendRequest('mulk/inspectFile', { textDocument: { uri: uriStr } });
  if (info) {
    inspectCache.set(uriStr, info);
    updateStatusBar();
    if (inspectorTreeEmitter) inspectorTreeEmitter.fire();
    updateInspectorWebview();
    applySecurityDecorations(vscode.window.activeTextEditor);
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
  if (k === 6) return K.Method;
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
    case 6: return CK.Variable;
    case 7: return CK.Struct;
    case 8: return CK.Interface;
    case 9: return CK.Module;
    case 11: return CK.Unit;
    case 12: return CK.Constant;
    case 13: return CK.Enum;
    case 14: return CK.Keyword;
    case 15: return CK.Snippet;
    case 20: return CK.EnumMember;
    case 22: return CK.Struct;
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

// Inline Editor Security & Real-Time Badges
let secBadgeType = null;
function applySecurityDecorations(editor) {
  if (!editor || !editor.document || editor.document.languageId !== 'mulk' || !vscode.window.createTextEditorDecorationType) {
    return;
  }
  if (!secBadgeType) {
    secBadgeType = vscode.window.createTextEditorDecorationType({
      after: {
        margin: '0 0 0 18px',
        color: typeof vscode.ThemeColor === 'function' ? new vscode.ThemeColor('editorCodeLens.foreground') : '#7f8ea3',
        fontStyle: 'italic',
      },
    });
  }
  const enabled = vscode.workspace.getConfiguration('mulk').get('editor.securityDecorations', true);
  if (!enabled) {
    editor.setDecorations(secBadgeType, []);
    return;
  }
  const inspect = inspectCache.get(editor.document.uri.toString());
  if (!inspect) {
    editor.setDecorations(secBadgeType, []);
    return;
  }
  const decos = [];
  const addLineBadge = (line1, badgeText, hoverText) => {
    const l0 = Math.max(0, (line1 || 1) - 1);
    if (l0 >= editor.document.lineCount) return;
    const lineObj = editor.document.lineAt(l0);
    const range = new vscode.Range(l0, lineObj.text.length, l0, lineObj.text.length);
    decos.push({
      range,
      hoverMessage: hoverText,
      renderOptions: { after: { contentText: `  // ${badgeText}` } },
    });
  };
  for (const s of inspect.secrets || []) {
    addLineBadge(s.line, `🔒 secret: ${s.name} (redacted by MulkDbg)`, `Zero-trust secret binding \`${s.name}\` in scope \`${s.scope}\``);
  }
  for (const d of inspect.declassifies || []) {
    addLineBadge(d.line, `🛡 audit boundary: "${d.reason}"`, `Explicit \`declassify\` audit boundary`);
  }
  for (const r of inspect.rtItems || []) {
    addLineBadge(r.line, r.every ? `⚡ RT periodic (${r.memory})` : `⚡ deterministic (${r.memory})`, `Zero-heap / Real-Time item`);
  }
  editor.setDecorations(secBadgeType, decos);
}

// Sidebar Inspector TreeView Provider (Project / Security / Real-Time)
class MulkInspectorProvider {
  constructor(mode) {
    this.mode = mode;
    this.onDidChangeTreeData = inspectorTreeEmitter ? inspectorTreeEmitter.event : undefined;
  }

  getTreeItem(el) {
    return el;
  }

  async getChildren(element) {
    const TI = vscode.TreeItem;
    const Collapsible = vscode.TreeItemCollapsibleState || { None: 0, Collapsed: 1, Expanded: 2 };
    if (!TI) return [];

    const makeItem = (label, description, collapsible, children, line1, uriStr, iconId, cmdId) => {
      const item = new TI(label, children && children.length > 0 ? Collapsible.Expanded : collapsible);
      item.description = description || '';
      item._children = children || [];
      if (iconId && vscode.ThemeIcon) item.iconPath = new vscode.ThemeIcon(iconId);
      if (line1 && uriStr) {
        item.command = {
          command: 'mulk.gotoLine',
          title: 'Go to Symbol',
          arguments: [uriStr, line1],
        };
      } else if (cmdId) {
        item.command = { command: cmdId, title: label };
      }
      return item;
    };

    if (element && Array.isArray(element._children)) {
      return element._children;
    }

    const ed = vscode.window.activeTextEditor;
    const activeUri = ed && ed.document.languageId === 'mulk' ? ed.document.uri.toString() : null;
    const activePath = ed && ed.document.languageId === 'mulk' ? ed.document.uri.fsPath : null;
    let inspect = activeUri ? inspectCache.get(activeUri) : null;
    if (!inspect && activeUri) {
      inspect = await sendRequest('mulk/inspectFile', { textDocument: { uri: activeUri } });
      if (inspect) inspectCache.set(activeUri, inspect);
    }

    if (this.mode === 'project') {
      const wsFolder = (vscode.workspace.workspaceFolders || [])[0];
      const rootDir = findClosestManifestRoot(activePath) || (wsFolder ? wsFolder.uri.fsPath : null);
      const manifest = parseSimpleManifest(rootDir);
      const nodes = [];
      if (manifest) {
        nodes.push(makeItem(`Package: ${manifest.name}`, `v${manifest.version} · ed.${manifest.edition}`, Collapsible.Expanded, [
          makeItem('Policy: Zero-Trust Lockfile', manifest.hasLock ? 'Mulk.lock present' : 'Run mulk approve --lock', Collapsible.None, [], null, null, manifest.hasLock ? 'lock' : 'warning'),
          makeItem('allowBuildScripts', manifest.allowBuildScripts, Collapsible.None, [], null, null, 'shield'),
          makeItem('requireSignedPackages', manifest.requireSignedPackages, Collapsible.None, [], null, null, 'verified'),
        ], null, null, 'package'));
      }
      if (inspect) {
        const impNodes = (inspect.imports || []).map((imp) => makeItem(
          imp.path,
          imp.wcetNs ? `line ${imp.line} · @wcet(${imp.wcetNs}ns)` : `line ${imp.line}`,
          Collapsible.None,
          [],
          imp.line,
          inspect.uri,
          imp.isC ? 'file-code' : 'symbol-namespace',
        ));
        nodes.push(makeItem(`Imports (${impNodes.length})`, inspect.moduleName, Collapsible.Expanded, impNodes, null, null, 'references'));

        const itemNodes = (inspect.items || []).map((it) => makeItem(
          it.name,
          `${it.kind} · ${it.memory} · L${it.line}`,
          Collapsible.None,
          [],
          it.line,
          inspect.uri,
          it.kind === 'route' ? 'globe' : it.kind === 'table' ? 'database' : it.kind === 'test' ? 'beaker' : 'symbol-function',
        ));
        nodes.push(makeItem(`Declarations (${itemNodes.length})`, '', Collapsible.Expanded, itemNodes, null, null, 'symbol-class'));
      } else {
        nodes.push(makeItem('Open a .mlk file to inspect', '', Collapsible.None, [], null, null, 'info'));
      }
      return nodes;
    }

    if (this.mode === 'security') {
      if (!inspect) {
        return [makeItem('Open a .mlk file to audit', '', Collapsible.None, [], null, null, 'shield')];
      }
      const capItems = (inspect.capabilities || []).map((c) => makeItem(c, 'HAL/OS capability granted', Collapsible.None, [], null, null, 'key'));
      const secItems = (inspect.secrets || []).map((s) => makeItem(s.name, `${s.scope} · line ${s.line}`, Collapsible.None, [], s.line, inspect.uri, 'lock'));
      const declItems = (inspect.declassifies || []).map((d) => makeItem(`"${d.reason}"`, `line ${d.line}`, Collapsible.None, [], d.line, inspect.uri, 'eye'));
      const tblItems = (inspect.tables || []).map((t) => makeItem(
        t.name,
        t.tenantScoped ? `@tenantScoped("${t.tenantScoped}") · enc[${(t.encryptedCols || []).length}]` : `table · line ${t.line}`,
        Collapsible.None,
        [],
        t.line,
        inspect.uri,
        'database',
      ));
      return [
        makeItem(`Diagnostics`, `${inspect.errorCount || 0} err · ${inspect.warningCount || 0} warn`, Collapsible.None, [], null, null, inspect.errorCount ? 'error' : 'pass', 'mulk.checkFile'),
        makeItem(`Capabilities (${capItems.length})`, `[${(inspect.capabilities || []).join(', ')}]`, Collapsible.Expanded, capItems, null, null, 'shield'),
        makeItem(`Secret Taint (${secItems.length})`, 'Auto-masked in MulkDbg', Collapsible.Expanded, secItems, null, null, 'lock'),
        makeItem(`Declassify Boundaries (${declItems.length})`, '', Collapsible.Expanded, declItems, null, null, 'eye'),
        makeItem(`ORM Tenant Tables (${tblItems.length})`, '', Collapsible.Expanded, tblItems, null, null, 'database'),
      ];
    }

    // Real-Time, Memory & Targets Inspector
    const cfg = vscode.workspace.getConfiguration('mulk');
    const rtNodes = (inspect && inspect.rtItems ? inspect.rtItems : []).map((r) => makeItem(
      r.name,
      r.every ? `${r.memory} · periodic` : `${r.memory} · L${r.line}`,
      Collapsible.None,
      [],
      r.line,
      inspect ? inspect.uri : activeUri,
      'dashboard',
    ));
    return [
      makeItem(`Deterministic / noHeap (${rtNodes.length})`, '', Collapsible.Expanded, rtNodes, null, null, 'pulse'),
      makeItem('Active Target & Tooling', `board=${cfg.get('flash.board', 'stm32u575')}`, Collapsible.Expanded, [
        makeItem('Run WCET Profile (mulk profile)', '', Collapsible.None, [], null, null, 'dashboard', 'mulk.profileFile'),
        makeItem('Inspect GPU / NPU Kernels', '', Collapsible.None, [], null, null, 'circuit-board', 'mulk.kernelInspect'),
        makeItem('Probe Host CPU / GPU / NPU', '', Collapsible.None, [], null, null, 'server-environment', 'mulk.probeHardware'),
        makeItem('Flash Firmware Dry-Run', cfg.get('flash.board', 'stm32u575'), Collapsible.None, [], null, null, 'chip', 'mulk.flashDryRun'),
        makeItem('Open Architecture Dashboard', '', Collapsible.None, [], null, null, 'preview', 'mulk.openInspectorPanel'),
      ], null, null, 'tools'),
    ];
  }
}

function renderInspectorHtml(inspect, manifest) {
  if (!inspect) {
    return '<html><body style="font-family:sans-serif;padding:24px;color:#ccc;background:#0d1117;"><h2>Mulk Architecture & Security Inspector</h2><p>Open any <code>.mlk</code> file to view live capabilities, secrets, declassify audit sites, ORM tenant tables, and real-time WCET metrics.</p></body></html>';
  }
  const caps = (inspect.capabilities || []).map((c) => `<span style="background:#1f6feb33;border:1px solid #1f6feb;border-radius:4px;padding:2px 8px;margin-right:6px;">${escapeHtml(c)}</span>`).join('') || '<em>Pure / Zero Capabilities ([])</em>';
  const rowsItems = (inspect.items || []).map((it) => `<tr><td>${escapeHtml(it.kind)}</td><td><code>${escapeHtml(it.name)}</code></td><td>${escapeHtml(it.memory)}</td><td>[${escapeHtml((it.allow || []).join(', '))}]</td><td>L${it.line}</td></tr>`).join('');
  const rowsSec = (inspect.secrets || []).map((s) => `<tr><td><code>${escapeHtml(s.name)}</code></td><td><code>${escapeHtml(s.scope)}</code></td><td>L${s.line}</td></tr>`).join('') || '<tr><td colspan="3"><em>No secret variables declared</em></td></tr>';
  const rowsDecl = (inspect.declassifies || []).map((d) => `<tr><td>"${escapeHtml(d.reason)}"</td><td>L${d.line}</td></tr>`).join('') || '<tr><td colspan="2"><em>No declassify sites</em></td></tr>';
  return `<!DOCTYPE html><html><body style="font-family:-apple-system,Segoe UI,sans-serif;background:#0d1117;color:#e6edf3;padding:20px;line-height:1.5;">
  <h2 style="margin-top:0;">Mulk Inspector: <code>${escapeHtml(inspect.moduleName)}</code></h2>
  ${manifest ? `<p><strong>Package:</strong> ${escapeHtml(manifest.name)} v${escapeHtml(manifest.version)} (edition ${escapeHtml(manifest.edition)}) · <strong>allowBuildScripts:</strong> ${escapeHtml(manifest.allowBuildScripts)} · <strong>requireSignedPackages:</strong> ${escapeHtml(manifest.requireSignedPackages)}</p>` : ''}
  <p><strong>Diagnostics:</strong> ${inspect.errorCount || 0} error(s), ${inspect.warningCount || 0} warning(s)</p>
  <div style="margin:12px 0;"><strong>Declared Capabilities:</strong> ${caps}</div>
  <h3>Declarations</h3>
  <table border="1" cellspacing="0" cellpadding="6" style="border-collapse:collapse;border-color:#30363d;width:100%;">
    <tr><th>Kind</th><th>Name</th><th>Memory</th><th>Allow</th><th>Line</th></tr>${rowsItems}
  </table>
  <h3 style="margin-top:18px;">Zero-Trust Secret Bindings</h3>
  <table border="1" cellspacing="0" cellpadding="6" style="border-collapse:collapse;border-color:#30363d;width:100%;">
    <tr><th>Variable</th><th>Scope</th><th>Line</th></tr>${rowsSec}
  </table>
  <h3 style="margin-top:18px;">Declassify Audit Boundaries</h3>
  <table border="1" cellspacing="0" cellpadding="6" style="border-collapse:collapse;border-color:#30363d;width:100%;">
    <tr><th>Audit Reason</th><th>Line</th></tr>${rowsDecl}
  </table>
  </body></html>`;
}

function updateInspectorWebview() {
  if (!inspectorPanel) return;
  const ed = vscode.window.activeTextEditor;
  const uri = ed && ed.document.languageId === 'mulk' ? ed.document.uri.toString() : null;
  const fpath = ed && ed.document.languageId === 'mulk' ? ed.document.uri.fsPath : null;
  const inspect = uri ? inspectCache.get(uri) : null;
  const manifest = parseSimpleManifest(findClosestManifestRoot(fpath));
  inspectorPanel.webview.html = renderInspectorHtml(inspect, manifest);
}

// Native VS Code Test Controller (`test "..."` discovery, Run, Debug)
function setupTestController(context) {
  if (!vscode.tests || !vscode.tests.createTestController) return;
  const ctrl = vscode.tests.createTestController('mulkTests', 'Mulk Native Tests');
  context.subscriptions.push(ctrl);

  const scanText = (uri, text) => {
    const idPrefix = uri.toString();
    const fileItem = ctrl.items.get(idPrefix) || ctrl.createTestItem(idPrefix, path.basename(uri.fsPath), uri);
    const re = /^\s*test\s+"((?:[^"\\]|\\.)*)"/gm;
    const found = [];
    let match;
    while ((match = re.exec(text)) !== null) {
      const preLines = text.slice(0, match.index).split('\n').length - 1;
      const item = ctrl.createTestItem(`${idPrefix}#${match[1]}`, match[1], uri);
      item.range = new vscode.Range(preLines, 0, preLines, match[0].length);
      found.push(item);
    }
    if (found.length > 0) {
      fileItem.children.replace(found);
      ctrl.items.add(fileItem);
    } else {
      ctrl.items.delete(idPrefix);
    }
  };

  if (vscode.workspace.findFiles) {
    vscode.workspace.findFiles('**/*.mlk', '**/{node_modules,stage0,target,.mulk-cache}/**', 200).then((uris) => {
      for (const u of uris) {
        try { scanText(u, fs.readFileSync(u.fsPath, 'utf8')); } catch (_) {}
      }
    });
  }
  vscode.workspace.textDocuments.forEach((doc) => {
    if (doc.languageId === 'mulk') scanText(doc.uri, doc.getText());
  });
  context.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument((doc) => { if (doc.languageId === 'mulk') scanText(doc.uri, doc.getText()); }),
    vscode.workspace.onDidSaveTextDocument((doc) => { if (doc.languageId === 'mulk') scanText(doc.uri, doc.getText()); }),
  );

  if (ctrl.createRunProfile && vscode.TestRunProfileKind) {
    ctrl.createRunProfile('Run Mulk Tests', vscode.TestRunProfileKind.Run, async (request, token) => {
      const run = ctrl.createTestRun(request);
      const targets = [];
      ctrl.items.forEach((item) => targets.push(item));
      const requested = request.include || targets;
      const cli = resolveCliPath();
      for (const item of requested) {
        if (token && token.isCancellationRequested) break;
        const targetUri = item.uri;
        if (!targetUri) continue;
        const leafItems = item.children && item.children.size > 0
          ? (() => { const a = []; item.children.forEach((c) => a.push(c)); return a; })()
          : [item];
        for (const ti of leafItems) run.started(ti);
        await new Promise((resolve) => {
          const t0 = Date.now();
          const child = spawn(cli, ['test', targetUri.fsPath], { cwd: findClosestManifestRoot(targetUri.fsPath) || path.dirname(targetUri.fsPath) });
          let out = '';
          child.stdout.on('data', (d) => { out += d.toString(); });
          child.stderr.on('data', (d) => { out += d.toString(); });
          child.on('close', (code) => {
            const elapsed = Date.now() - t0;
            for (const ti of leafItems) {
              const failed = code !== 0 || out.includes(`[FAIL] test ${ti.label}`) || out.includes('[FAIL]');
              if (failed) {
                const msg = vscode.TestMessage ? new vscode.TestMessage(out.trim() || 'mulk test failed') : { message: out.trim() };
                run.failed(ti, msg, elapsed);
              } else {
                run.passed(ti, elapsed);
              }
            }
            resolve();
          });
        });
      }
      run.end();
    }, true);

    ctrl.createRunProfile('Debug Mulk Test (MulkDbg)', vscode.TestRunProfileKind.Debug, async (request) => {
      const first = (request.include || [])[0];
      if (!first || !first.uri || !vscode.debug || !vscode.debug.startDebugging) return;
      const folder = vscode.workspace.getWorkspaceFolder ? vscode.workspace.getWorkspaceFolder(first.uri) : undefined;
      await vscode.debug.startDebugging(folder, {
        type: 'mulkdbg',
        request: 'launch',
        name: `Debug test: ${first.label}`,
        program: first.uri.fsPath,
        mode: 'test',
        testFilter: first.children && first.children.size > 0 ? '' : first.label,
        stopOnEntry: true,
        allowSecrets: false,
      });
    }, false);
  }
}

function activate(context) {
  if (vscode.window.createStatusBarItem) {
    statusBar = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 10);
    statusBar.command = 'mulk.openInspectorPanel';
    context.subscriptions.push(statusBar);
  }
  if (vscode.languages.createLanguageStatusItem) {
    langStatusItem = vscode.languages.createLanguageStatusItem('mulk.langStatus', { language: 'mulk' });
    langStatusItem.name = 'Mulk Toolchain & Zero-Trust Inspector';
    langStatusItem.command = { title: 'Open Inspector', command: 'mulk.openInspectorPanel' };
    context.subscriptions.push(langStatusItem);
  }
  updateStatusBar();
  if (vscode.workspace.createFileSystemWatcher) {
    const watcher = vscode.workspace.createFileSystemWatcher('**/*.{mlk,toml,lock}');
    const onFsEvent = () => {
      const ed = vscode.window.activeTextEditor;
      if (ed && ed.document.languageId === 'mulk') {
        scheduleSyncDoc(ed.document);
      } else if (inspectorTreeEmitter) {
        inspectorTreeEmitter.fire();
      }
    };
    context.subscriptions.push(
      watcher,
      watcher.onDidChange(onFsEvent),
      watcher.onDidCreate(onFsEvent),
      watcher.onDidDelete(onFsEvent),
    );
  }
  if (codeLensEmitter) context.subscriptions.push(codeLensEmitter);
  if (inlayHintEmitter) context.subscriptions.push(inlayHintEmitter);
  if (semanticTokensEmitter) context.subscriptions.push(semanticTokensEmitter);
  if (inspectorTreeEmitter) context.subscriptions.push(inspectorTreeEmitter);

  startLspProcess();

  const syncDoc = (doc) => {
    syncDocToLsp(doc);
    if (doc && doc.languageId === 'mulk') {
      refreshInspectCache(doc.uri.toString());
    }
    if (codeLensEmitter) codeLensEmitter.fire();
    if (inlayHintEmitter) inlayHintEmitter.fire();
    if (semanticTokensEmitter) semanticTokensEmitter.fire();
  };

  const scheduleSyncDoc = (doc) => {
    if (!doc) return;
    if (doc.languageId === 'markdown') {
      updateMdPreviewIfOpen(doc);
      return;
    }
    if (doc.languageId !== 'mulk') return;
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
      inspectCache.delete(key);
      docDiagnostics.delete(doc.uri);
      sendLsp({ jsonrpc: '2.0', method: 'textDocument/didClose', params: { textDocument: { uri: key } } });
      updateStatusBar();
    }),
  );

  if (vscode.window.onDidChangeActiveTextEditor) {
    context.subscriptions.push(
      vscode.window.onDidChangeActiveTextEditor((ed) => {
        if (ed && ed.document.languageId === 'mulk') {
          syncDoc(ed.document);
          applySecurityDecorations(ed);
          updateInspectorWebview();
        }
        updateStatusBar();
      }),
    );
  }

  // 1. Intelligent Auto-Completion Provider (imports, project modules, record literals, enum variants, locals, HAL caps, SI units)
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
              if (it.sortText) ci.sortText = it.sortText;
              if (it.filterText) ci.filterText = it.filterText;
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
        '.', ':', ' ', '@', '{',
      ),
    );
  }

  // 1b. Predictive Inline Ghost-Text Completion Provider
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

  // 3. Go-to-Definition & Type-Definition Providers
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
  if (vscode.languages.registerTypeDefinitionProvider) {
    context.subscriptions.push(
      vscode.languages.registerTypeDefinitionProvider('mulk', {
        async provideTypeDefinition(doc, pos) {
          const res = await sendRequest('textDocument/typeDefinition', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          if (!res || !res.uri || !res.range) return null;
          return new vscode.Location(vscode.Uri.parse(res.uri), toVscodeRange(res.range));
        },
      }),
    );
  }

  // 3b. Document Highlight Provider
  if (vscode.languages.registerDocumentHighlightProvider && vscode.DocumentHighlight) {
    context.subscriptions.push(
      vscode.languages.registerDocumentHighlightProvider('mulk', {
        async provideDocumentHighlights(doc, pos) {
          const res = await sendRequest('textDocument/documentHighlight', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          if (!Array.isArray(res)) return [];
          const K = vscode.DocumentHighlightKind || { Text: 0, Read: 1, Write: 2 };
          return res.map((h) => new vscode.DocumentHighlight(toVscodeRange(h.range), h.kind === 3 ? K.Write : K.Read));
        },
      }),
    );
  }

  // 3c. Call Hierarchy Provider
  if (vscode.languages.registerCallHierarchyProvider && vscode.CallHierarchyItem) {
    const toChItem = (it) => new vscode.CallHierarchyItem(
      mapSymbolKind(it.kind),
      it.name,
      it.detail || '',
      vscode.Uri.parse(it.uri),
      toVscodeRange(it.range),
      toVscodeRange(it.selectionRange || it.range),
    );
    context.subscriptions.push(
      vscode.languages.registerCallHierarchyProvider('mulk', {
        async prepareCallHierarchy(doc, pos) {
          const res = await sendRequest('textDocument/prepareCallHierarchy', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          return Array.isArray(res) ? res.map(toChItem) : [];
        },
        async provideCallHierarchyIncomingCalls(item) {
          const res = await sendRequest('callHierarchy/incomingCalls', { item: { name: item.name, uri: item.uri.toString() } });
          if (!Array.isArray(res) || !vscode.CallHierarchyIncomingCall) return [];
          return res.map((c) => new vscode.CallHierarchyIncomingCall(toChItem(c.from), (c.fromRanges || []).map(toVscodeRange)));
        },
        async provideCallHierarchyOutgoingCalls(item) {
          const res = await sendRequest('callHierarchy/outgoingCalls', { item: { name: item.name, uri: item.uri.toString() } });
          if (!Array.isArray(res) || !vscode.CallHierarchyOutgoingCall) return [];
          return res.map((c) => new vscode.CallHierarchyOutgoingCall(toChItem(c.to), (c.fromRanges || []).map(toVscodeRange)));
        },
      }),
    );
  }

  // 3d. Type Hierarchy, Selection Range & Linked Editing Range Providers
  if (vscode.languages.registerTypeHierarchyProvider && vscode.TypeHierarchyItem) {
    const toThItem = (it) => new vscode.TypeHierarchyItem(
      mapSymbolKind(it.kind),
      it.name,
      it.detail || '',
      vscode.Uri.parse(it.uri),
      toVscodeRange(it.range),
      toVscodeRange(it.selectionRange || it.range),
    );
    context.subscriptions.push(
      vscode.languages.registerTypeHierarchyProvider('mulk', {
        async prepareTypeHierarchy(doc, pos) {
          const res = await sendRequest('textDocument/prepareTypeHierarchy', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          return Array.isArray(res) ? res.map(toThItem) : [];
        },
        async provideTypeHierarchySupertypes(item) {
          const res = await sendRequest('typeHierarchy/supertypes', { item: { name: item.name, uri: item.uri.toString() } });
          return Array.isArray(res) ? res.map(toThItem) : [];
        },
        async provideTypeHierarchySubtypes(item) {
          const res = await sendRequest('typeHierarchy/subtypes', { item: { name: item.name, uri: item.uri.toString() } });
          return Array.isArray(res) ? res.map(toThItem) : [];
        },
      }),
    );
  }
  if (vscode.languages.registerSelectionRangeProvider && vscode.SelectionRange) {
    const toSelRange = (sr) => new vscode.SelectionRange(
      toVscodeRange(sr.range),
      sr.parent ? toSelRange(sr.parent) : undefined,
    );
    context.subscriptions.push(
      vscode.languages.registerSelectionRangeProvider('mulk', {
        async provideSelectionRanges(doc, positions) {
          const res = await sendRequest('textDocument/selectionRange', {
            textDocument: { uri: doc.uri.toString() },
            positions: (positions || []).map((p) => ({ line: p.line, character: p.character })),
          });
          return Array.isArray(res) ? res.map(toSelRange) : [];
        },
      }),
    );
  }
  if (vscode.languages.registerLinkedEditingRangeProvider && vscode.LinkedEditingRanges) {
    context.subscriptions.push(
      vscode.languages.registerLinkedEditingRangeProvider('mulk', {
        async provideLinkedEditingRanges(doc, pos) {
          const res = await sendRequest('textDocument/linkedEditingRange', {
            textDocument: { uri: doc.uri.toString() },
            position: { line: pos.line, character: pos.character },
          });
          if (!res || !Array.isArray(res.ranges)) return null;
          return new vscode.LinkedEditingRanges(
            res.ranges.map(toVscodeRange),
            res.wordPattern ? new RegExp(res.wordPattern) : undefined,
          );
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

  // 6. Security, Capability Quick-Fix & Organize Imports CodeAction Provider
  if (vscode.languages.registerCodeActionsProvider) {
    const codeActionMeta = vscode.CodeActionKind
      ? {
          providedCodeActionKinds: [
            vscode.CodeActionKind.QuickFix,
            vscode.CodeActionKind.SourceOrganizeImports,
          ].filter(Boolean),
        }
      : undefined;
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
            const actKind = a.kind === 'source.organizeImports' && vscode.CodeActionKind && vscode.CodeActionKind.SourceOrganizeImports
              ? vscode.CodeActionKind.SourceOrganizeImports
              : (vscode.CodeActionKind ? vscode.CodeActionKind.QuickFix : undefined);
            const act = new vscode.CodeAction(a.title, actKind);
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
      }, codeActionMeta),
    );
  }

  // 7. Signature Help Provider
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

  // 8. Cross-File Find All References Provider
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

  // 9. Cross-File Safe Symbol Rename Provider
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

  // 10. Inline CodeLens Actions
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
            if (h.tooltip && h.tooltip.value && vscode.MarkdownString) {
              hint.tooltip = new vscode.MarkdownString(h.tooltip.value);
            }
            return hint;
          });
        },
      }),
    );
  }

  // 11b. Code Folding Ranges Provider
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

  // 11d. Semantic Tokens Highlighting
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

  // 12. MulkDbg DAP Adapter, Zero-Config Debug Provider & Inline Debug Values
  if (vscode.debug) {
    if (vscode.debug.registerDebugAdapterDescriptorFactory) {
      context.subscriptions.push(
        vscode.debug.registerDebugAdapterDescriptorFactory('mulkdbg', {
          createDebugAdapterDescriptor() {
            return new vscode.DebugAdapterExecutable(resolveCliPath(), ['dap']);
          },
        }),
      );
    }
    if (vscode.debug.registerDebugConfigurationProvider) {
      context.subscriptions.push(
        vscode.debug.registerDebugConfigurationProvider('mulkdbg', {
          provideDebugConfigurations() {
            return [
              { type: 'mulkdbg', request: 'launch', name: 'MulkDbg: Debug Current File', program: '${file}', mode: 'run', allowSecrets: false },
              { type: 'mulkdbg', request: 'launch', name: 'MulkDbg: Debug Unit Tests', program: '${file}', mode: 'test', stopOnEntry: true },
              { type: 'mulkdbg', request: 'launch', name: 'MulkDbg: Debug Local Dev (Allow Secrets)', program: '${file}', mode: 'run', allowSecrets: true },
            ];
          },
          resolveDebugConfiguration(_folder, config) {
            if (!config.type && !config.request && !config.name) {
              const ed = vscode.window.activeTextEditor;
              if (ed && ed.document.languageId === 'mulk') {
                return {
                  type: 'mulkdbg',
                  request: 'launch',
                  name: 'MulkDbg: Debug Current File',
                  program: ed.document.uri.fsPath,
                  mode: 'run',
                  stopOnEntry: true,
                  allowSecrets: false,
                };
              }
            }
            if (!config.program && vscode.window.activeTextEditor) {
              config.program = vscode.window.activeTextEditor.document.uri.fsPath;
            }
            return config;
          },
        }),
      );
    }
    if (vscode.debug.registerDebugAdapterTrackerFactory) {
      context.subscriptions.push(
        vscode.debug.registerDebugAdapterTrackerFactory('mulkdbg', {
          createDebugAdapterTracker() {
            return {
              onDidSendMessage(m) {
                if (m && m.type === 'response' && m.command === 'stackTrace' && m.body && Array.isArray(m.body.stackFrames) && m.body.stackFrames[0]) {
                  activeDebugFrameId = m.body.stackFrames[0].id;
                }
                if (m && m.type === 'event' && (m.event === 'terminated' || m.event === 'exited')) {
                  activeDebugFrameId = null;
                }
              },
            };
          },
        }),
      );
    }
  }

  if (vscode.languages.registerInlineValuesProvider && vscode.InlineValueEvaluatableExpression) {
    context.subscriptions.push(
      vscode.languages.registerInlineValuesProvider('mulk', {
        provideInlineValues(doc, viewPort, ctx) {
          const stoppedLine = ctx && ctx.stoppedLocation ? ctx.stoppedLocation.start.line : viewPort.end.line;
          const out = [];
          const startL = Math.max(0, viewPort.start.line);
          const endL = Math.min(doc.lineCount - 1, stoppedLine);
          for (let l = startL; l <= endL; l++) {
            const txt = doc.lineAt(l).text;
            const m = /^\s*(?:let|var)\s+(?:secret\s+)?([A-Za-z_][A-Za-z0-9_]*)/.exec(txt);
            if (m) {
              const col = txt.indexOf(m[1]);
              if (col >= 0) {
                out.push(new vscode.InlineValueEvaluatableExpression(
                  new vscode.Range(l, col, l, col + m[1].length),
                  m[1],
                ));
              }
            }
          }
          return out;
        },
      }),
    );
  }

  // 13. Sidebar Inspectors (Project, Security, Real-Time) & Webview Dashboard
  if (vscode.window.registerTreeDataProvider) {
    context.subscriptions.push(
      vscode.window.registerTreeDataProvider('mulk.projectInspector', new MulkInspectorProvider('project')),
      vscode.window.registerTreeDataProvider('mulk.securityInspector', new MulkInspectorProvider('security')),
      vscode.window.registerTreeDataProvider('mulk.rtInspector', new MulkInspectorProvider('rt')),
    );
  }

  // 14. Native Test Controller & Task Provider
  setupTestController(context);
  if (vscode.tasks && vscode.tasks.registerTaskProvider && vscode.Task && vscode.ShellExecution) {
    context.subscriptions.push(
      vscode.tasks.registerTaskProvider('mulk', {
        provideTasks() {
          const cli = resolveCliPath();
          const scope = vscode.TaskScope ? vscode.TaskScope.Workspace : 2;
          return [
            ['check', 'Mulk: Check Project'],
            ['build --release', 'Mulk: Build Release'],
            ['test', 'Mulk: Run All Tests'],
            ['lint --strict', 'Mulk: Lint Strict'],
            ['audit --diag=json', 'Mulk: Security & WCET Audit'],
            ['selfhost --diag=json', 'Mulk: Verify Self-Hosting'],
          ].map(([cmdArg, label]) => new vscode.Task(
            { type: 'mulk', command: cmdArg },
            scope,
            label,
            'mulk',
            new vscode.ShellExecution(`${cli} ${cmdArg}`),
            '$mulk',
          ));
        },
        resolveTask(t) { return t; },
      }),
    );
  }

  // 14b. Native Markdown Intelligence (Outline, Mulk Code Fence Snippets & Completion inside .md)
  if (vscode.languages.registerDocumentSymbolProvider && vscode.DocumentSymbol) {
    context.subscriptions.push(
      vscode.languages.registerDocumentSymbolProvider('markdown', {
        provideDocumentSymbols(doc) {
          const { headings } = parseMarkdownBlocks(doc.getText());
          const K = vscode.SymbolKind ? vscode.SymbolKind.String : 14;
          return headings.map((h) => {
            const lineLen = doc.lineAt(h.line).text.length;
            const rng = new vscode.Range(h.line, 0, h.line, lineLen);
            return new vscode.DocumentSymbol(`${'#'.repeat(h.level)} ${h.text}`, `Heading ${h.level}`, K, rng, rng);
          });
        },
      }),
    );
  }
  if (vscode.languages.registerCodeLensProvider && vscode.CodeLens) {
    context.subscriptions.push(
      vscode.languages.registerCodeLensProvider('markdown', {
        provideCodeLenses(doc) {
          const { codeBlocks } = parseMarkdownBlocks(doc.getText());
          const lenses = [];
          for (const b of codeBlocks) {
            const lower = b.lang.toLowerCase ();
            if (lower === 'mulk' || lower === 'mlk') {
              const rng = new vscode.Range(b.line, 0, b.line, 0);
              lenses.push(new vscode.CodeLens(rng, { title: '▶ Run Mulk Snippet', command: 'mulk.mdRunSnippet', arguments: [b.code] }));
              lenses.push(new vscode.CodeLens(rng, { title: '✓ Check Mulk Snippet', command: 'mulk.mdCheckSnippet', arguments: [b.code] }));
            }
          }
          return lenses;
        },
      }),
    );
  }
  if (vscode.languages.registerCompletionItemProvider && vscode.CompletionItem) {
    context.subscriptions.push(
      vscode.languages.registerCompletionItemProvider('markdown', {
        provideCompletionItems(doc, pos) {
          const { codeBlocks } = parseMarkdownBlocks(doc.getText());
          const insideMulk = codeBlocks.some((b) => {
            const lg = b.lang.toLowerCase();
            return (lg === 'mulk' || lg === 'mlk') && pos.line > b.line && pos.line < b.endLine;
          });
          if (!insideMulk) return [];
          const CK = vscode.CompletionItemKind || {};
          return [
            ['task', 'task main\n    memory: noHeap\n    allow: [console]\n{\n    $0\n}', 'Zero-heap Mulk task'],
            ['func', 'func ${1:name}(${2:x: i64}) -> ${3:i64}\n    memory: noHeap\n    allow: []\n{\n    return ${4:x}\n}', 'Pure zero-heap Mulk function'],
            ['route', 'route GET "${1:/v1/health}"\n    expose: [.http]\n    allow: [console]\n{\n    $0\n}', 'Zero-heap mulk.web HTTP route'],
            ['std.fmt.markdown', 'import std.fmt.markdown.{mdToHtml, mdToDocumentHtml}', 'Native Markdown parser & preview'],
            ['mdToHtml', 'mdToHtml(${1:md})', 'Convert Markdown to XSS-safe HTML'],
          ].map(([label, snip, docTxt]) => {
            const ci = new vscode.CompletionItem(label, CK.Snippet || 14);
            ci.insertText = vscode.SnippetString ? new vscode.SnippetString(snip) : snip;
            ci.documentation = vscode.MarkdownString ? new vscode.MarkdownString(docTxt) : docTxt;
            return ci;
          });
        },
      }, '.', ' ', '\n'),
    );
  }

  // 15. Command Palette & Inspector Actions
  if (vscode.commands && vscode.commands.registerCommand) {
    context.subscriptions.push(
      vscode.commands.registerCommand('mulk.gotoLine', async (uriStr, line1) => {
        if (!uriStr) return;
        const doc = await vscode.workspace.openTextDocument(vscode.Uri.parse(uriStr));
        const ed = await vscode.window.showTextDocument(doc);
        const l0 = Math.max(0, (line1 || 1) - 1);
        const pos = new vscode.Position(l0, 0);
        ed.selection = new vscode.Selection(pos, pos);
        ed.revealRange(new vscode.Range(pos, pos));
      }),
      vscode.commands.registerCommand('mulk.refreshInspectors', () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') refreshInspectCache(ed.document.uri.toString());
        else if (inspectorTreeEmitter) inspectorTreeEmitter.fire();
      }),
      vscode.commands.registerCommand('mulk.openInspectorPanel', async () => {
        const ed = vscode.window.activeTextEditor;
        if (ed && ed.document.languageId === 'mulk') {
          await refreshInspectCache(ed.document.uri.toString());
        }
        if (inspectorPanel) {
          inspectorPanel.reveal();
        } else if (vscode.window.createWebviewPanel) {
          inspectorPanel = vscode.window.createWebviewPanel(
            'mulkInspector',
            'Mulk Architecture & Security Inspector',
            vscode.ViewColumn ? vscode.ViewColumn.Beside : 2,
            { enableScripts: false },
          );
          inspectorPanel.onDidDispose(() => { inspectorPanel = null; });
        }
        updateInspectorWebview();
      }),
      vscode.commands.registerCommand('mulk.debugFile', async (resourceUri) => {
        const uri = resourceUri && resourceUri.fsPath ? resourceUri : (vscode.window.activeTextEditor ? vscode.window.activeTextEditor.document.uri : null);
        if (!uri || !uri.fsPath || !uri.fsPath.endsWith('.mlk') || !vscode.debug || !vscode.debug.startDebugging) return;
        const folder = vscode.workspace.getWorkspaceFolder ? vscode.workspace.getWorkspaceFolder(uri) : undefined;
        await vscode.debug.startDebugging(folder, {
          type: 'mulkdbg',
          request: 'launch',
          name: `MulkDbg: ${path.basename(uri.fsPath)}`,
          program: uri.fsPath,
          mode: 'run',
          stopOnEntry: true,
          allowSecrets: false,
        });
      }),
      vscode.commands.registerCommand('mulk.debugTestFile', async (resourceUri) => {
        const uri = resourceUri && resourceUri.fsPath ? resourceUri : (vscode.window.activeTextEditor ? vscode.window.activeTextEditor.document.uri : null);
        if (!uri || !uri.fsPath || !uri.fsPath.endsWith('.mlk') || !vscode.debug || !vscode.debug.startDebugging) return;
        const folder = vscode.workspace.getWorkspaceFolder ? vscode.workspace.getWorkspaceFolder(uri) : undefined;
        await vscode.debug.startDebugging(folder, {
          type: 'mulkdbg',
          request: 'launch',
          name: `MulkDbg Test: ${path.basename(uri.fsPath)}`,
          program: uri.fsPath,
          mode: 'test',
          stopOnEntry: true,
          allowSecrets: false,
        });
      }),
      vscode.commands.registerCommand('mulk.runFile', (resourceUri) => {
        const uri = resourceUri && resourceUri.fsPath ? resourceUri : (vscode.window.activeTextEditor ? vscode.window.activeTextEditor.document.uri : null);
        if (uri && uri.fsPath && uri.fsPath.endsWith('.mlk')) {
          runMulkTerminalCommand(['run', JSON.stringify(uri.fsPath)]);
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
      vscode.commands.registerCommand('mulk.mdRunSnippet', (code) => {
        if (typeof code === 'string' && code.trim()) runMulkSnippetInTemp(code, 'run');
      }),
      vscode.commands.registerCommand('mulk.mdCheckSnippet', (code) => {
        if (typeof code === 'string' && code.trim()) runMulkSnippetInTemp(code, 'check');
      }),
      vscode.commands.registerCommand('mulk.mdPreview', (resourceUri) => {
        const ed = vscode.window.activeTextEditor;
        const targetUri = resourceUri && resourceUri.fsPath ? resourceUri : (ed && ed.document.languageId === 'markdown' ? ed.document.uri : null);
        if (!targetUri) return;
        const openDoc = vscode.workspace.textDocuments.find((d) => d.uri.toString() === targetUri.toString())
          || (ed && ed.document.uri.toString() === targetUri.toString() ? ed.document : null);
        const mdText = openDoc ? openDoc.getText() : fs.readFileSync(targetUri.fsPath, 'utf8');
        mdPreviewDocUri = targetUri.toString();
        if (mdPreviewPanel) {
          mdPreviewPanel.reveal();
        } else if (vscode.window.createWebviewPanel) {
          mdPreviewPanel = vscode.window.createWebviewPanel(
            'mulkMdPreview',
            `Preview: ${path.basename(targetUri.fsPath)}`,
            vscode.ViewColumn ? vscode.ViewColumn.Beside : 2,
            { enableScripts: true },
          );
          mdPreviewPanel.onDidDispose(() => { mdPreviewPanel = null; mdPreviewDocUri = null; });
          if (mdPreviewPanel.webview.onDidReceiveMessage) {
            mdPreviewPanel.webview.onDidReceiveMessage((msg) => {
              const latestText = openDoc ? openDoc.getText() : fs.readFileSync(targetUri.fsPath, 'utf8');
              const { codeBlocks } = parseMarkdownBlocks(latestText);
              const mulkBlocks = codeBlocks.filter((b) => ['mulk', 'mlk'].includes(b.lang.toLowerCase()));
              const blk = mulkBlocks[msg.idx];
              if (!blk) return;
              if (msg.type === 'runSnippet') runMulkSnippetInTemp(blk.code, 'run');
              else if (msg.type === 'checkSnippet') runMulkSnippetInTemp(blk.code, 'check');
            });
          }
        }
        if (mdPreviewPanel) {
          mdPreviewPanel.webview.html = renderMulkMarkdownPreview(mdText, path.basename(targetUri.fsPath));
        }
      }),
      vscode.commands.registerCommand('mulk.mdPreviewBrowser', (resourceUri) => {
        const uri = resourceUri && resourceUri.fsPath ? resourceUri : (vscode.window.activeTextEditor ? vscode.window.activeTextEditor.document.uri : null);
        if (uri && uri.fsPath) {
          runMulkTerminalCommand(['preview', JSON.stringify(uri.fsPath), '--open']);
        }
      }),
      vscode.commands.registerCommand('mulk.mdExportHtml', (resourceUri) => {
        const uri = resourceUri && resourceUri.fsPath ? resourceUri : (vscode.window.activeTextEditor ? vscode.window.activeTextEditor.document.uri : null);
        if (uri && uri.fsPath) {
          const outHtml = `${uri.fsPath.replace(/\.md$/i, '')}.html`;
          runMulkTerminalCommand(['md', 'render', JSON.stringify(uri.fsPath), '-o', JSON.stringify(outHtml)]);
        }
      }),
      vscode.commands.registerCommand('mulk.mdCheckFile', (resourceUri) => {
        const uri = resourceUri && resourceUri.fsPath ? resourceUri : (vscode.window.activeTextEditor ? vscode.window.activeTextEditor.document.uri : null);
        if (uri && uri.fsPath) {
          runMulkTerminalCommand(['md', 'check', JSON.stringify(uri.fsPath), '--verify-snippets']);
        }
      }),
    );
  }

  return {
    extendMarkdownIt(md) {
      const origFence = md && md.renderer && md.renderer.rules ? md.renderer.rules.fence : null;
      if (!md || !md.renderer || !md.renderer.rules) return md;
      md.renderer.rules.fence = (tokens, idx, options, env, self) => {
        const tok = tokens[idx];
        const info = (tok && tok.info ? tok.info.trim().toLowerCase() : '');
        if (info === 'mulk' || info === 'mlk') {
          return `<pre class="mulk-native-fence"><code class="language-mulk">${highlightMulkHtml(tok.content)}</code></pre>\n`;
        }
        return origFence ? origFence(tokens, idx, options, env, self) : self.renderToken(tokens, idx, options);
      };
      return md;
    },
  };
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

module.exports = { activate, deactivate, resolveLspPath, resolveCliPath, renderMulkMarkdownPreview, parseMarkdownBlocks };
