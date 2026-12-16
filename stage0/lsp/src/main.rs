mod intel;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, BufReader, Write};

use intel::{
    DocState, handle_code_actions, handle_code_lens, handle_completion, handle_definition,
    handle_document_symbols, handle_folding_ranges, handle_formatting, handle_hover,
    handle_inlay_hints, handle_inline_prediction, handle_prepare_rename, handle_references,
    handle_rename, handle_semantic_tokens, handle_signature_help, handle_workspace_symbols,
    json_escape,
};
use mulk_ast::{Diagnostic, Module, ModuleDocs, Severity, SourceFile, extract_module_docs};
use mulk_lexer::tokenize;
use mulk_parser::parse_tokens;
use mulk_sema::analyze_program_for_target_with_wcets;
use mulk_sema::imports::{
    collect_c_header_symbols_and_wcets_for_modules, collect_search_roots,
    find_module_import_candidates, find_workspace_root, lsp_uri_to_path,
};

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();
    let _ = run_server(&mut reader, &mut writer);
}

pub fn run_server<R: BufRead, W: Write>(reader: &mut R, writer: &mut W) -> io::Result<()> {
    let mut shutdown_requested = false;
    let mut docs: HashMap<String, DocState> = HashMap::new();

    while let Some(msg) = read_lsp_message(reader)? {
        let method = extract_json_string(&msg, "method").unwrap_or_default();
        let id = extract_json_raw_field(&msg, "id");

        match method.as_str() {
            "initialize" => {
                if let Some(req_id) = id {
                    let body = format!(
                        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"capabilities\":{{\"textDocumentSync\":1,\"completionProvider\":{{\"triggerCharacters\":[\".\",\":\",\" \",\"@\"]}},\"inlineCompletionProvider\":true,\"signatureHelpProvider\":{{\"triggerCharacters\":[\"(\",\",\"]}},\"hoverProvider\":true,\"definitionProvider\":true,\"referencesProvider\":true,\"renameProvider\":{{\"prepareProvider\":true}},\"documentSymbolProvider\":true,\"workspaceSymbolProvider\":true,\"foldingRangeProvider\":true,\"documentFormattingProvider\":true,\"codeActionProvider\":true,\"codeLensProvider\":{{\"resolveProvider\":false}},\"inlayHintProvider\":true,\"semanticTokensProvider\":{{\"legend\":{{\"tokenTypes\":[\"namespace\",\"type\",\"struct\",\"enum\",\"interface\",\"function\",\"method\",\"property\",\"variable\",\"parameter\",\"keyword\",\"modifier\",\"number\"],\"tokenModifiers\":[\"declaration\",\"readonly\",\"secret\",\"unit\"]}},\"full\":true}}}},\"serverInfo\":{{\"name\":\"mulk-lsp\",\"version\":\"{}\"}}}}}}",
                        req_id, mulk_ast::MULK_VERSION
                    );
                    write_lsp_message(writer, &body)?;
                }
            }
            "shutdown" => {
                shutdown_requested = true;
                if let Some(req_id) = id {
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":null}}", req_id);
                    write_lsp_message(writer, &body)?;
                }
            }
            "exit" => {
                let _ = shutdown_requested;
                break;
            }
            "textDocument/didOpen" | "textDocument/didChange" => {
                if let Some(uri) = extract_json_string(&msg, "uri") {
                    if let Some(text) = extract_json_string(&msg, "text") {
                        let state = build_doc_state(&uri, &text);
                        let notif = format_publish_diagnostics(&uri, &state.diags);
                        docs.insert(uri, state);
                        write_lsp_message(writer, &notif)?;
                    }
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = extract_json_string(&msg, "uri") {
                    docs.remove(&uri);
                    let notif = format_publish_diagnostics(&uri, &[]);
                    write_lsp_message(writer, &notif)?;
                }
            }
            "textDocument/completion" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_completion(d, line, ch))
                        .unwrap_or_else(|| "{\"isIncomplete\":false,\"items\":[]}".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/hover" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_hover(d, line, ch))
                        .unwrap_or_else(|| "null".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/definition" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_definition(d, line, ch))
                        .unwrap_or_else(|| "null".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/documentSymbol" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let res = docs
                        .get(&uri)
                        .map(handle_document_symbols)
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/formatting" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let res = docs
                        .get(&uri)
                        .map(handle_formatting)
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/codeAction" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let res = docs
                        .get(&uri)
                        .map(handle_code_actions)
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/signatureHelp" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_signature_help(d, line, ch))
                        .unwrap_or_else(|| "null".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/references" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_references(d, line, ch))
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/prepareRename" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_prepare_rename(d, line, ch))
                        .unwrap_or_else(|| "null".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/rename" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let new_name = extract_json_string(&msg, "newName").unwrap_or_default();
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_rename(d, line, ch, &new_name))
                        .unwrap_or_else(|| "null".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/codeLens" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let res = docs
                        .get(&uri)
                        .map(handle_code_lens)
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/inlayHint" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let res = docs
                        .get(&uri)
                        .map(handle_inlay_hints)
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/foldingRange" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let res = docs
                        .get(&uri)
                        .map(handle_folding_ranges)
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/semanticTokens/full" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let res = docs
                        .get(&uri)
                        .map(handle_semantic_tokens)
                        .unwrap_or_else(|| "{\"data\":[]}".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/inlineCompletion" | "mulk/predictCompletion" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_inline_prediction(d, line, ch))
                        .unwrap_or_else(|| "{\"items\":[]}".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "workspace/symbol" => {
                if let Some(req_id) = id {
                    let query = extract_json_string(&msg, "query").unwrap_or_default();
                    let res = handle_workspace_symbols(&docs, &query);
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            _ => {
                if let Some(req_id) = id {
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":null}}", req_id);
                    write_lsp_message(writer, &body)?;
                }
            }
        }
    }

    Ok(())
}

fn resolve_lsp_imports_rec(
    entry_path: &str,
    search_roots: &[std::path::PathBuf],
    module: &Module,
    visited: &mut HashSet<String>,
    loaded: &mut Vec<(String, Module)>,
    loaded_docs: &mut Vec<ModuleDocs>,
) {
    let entry_abs = fs::canonicalize(entry_path).ok();
    for p in find_module_import_candidates(search_roots, module) {
        if let (Some(eabs), Ok(pabs)) = (&entry_abs, fs::canonicalize(&p)) {
            if &pabs == eabs {
                continue;
            }
        }
        let key = fs::canonicalize(&p)
            .unwrap_or_else(|_| p.clone())
            .to_string_lossy()
            .into_owned();
        if !visited.insert(key.clone()) {
            continue;
        }
        if let Ok(src) = fs::read_to_string(&key) {
            let sf = SourceFile::new(0, &key, src);
            let lex = tokenize(&sf);
            let mut parsed = parse_tokens(&lex.tokens);
            parsed.module.source_file = Some(key.clone());
            let has_syntax_err = lex.diagnostics.iter().any(|d| d.severity == Severity::Error)
                || parsed
                    .diagnostics
                    .iter()
                    .any(|d| d.severity == Severity::Error);
            if !has_syntax_err {
                let imp_docs = extract_module_docs(&sf.src, &parsed.module);
                resolve_lsp_imports_rec(&key, search_roots, &parsed.module, visited, loaded, loaded_docs);
                let imp_uri = format!("file://{}", key);
                loaded.push((imp_uri, parsed.module));
                loaded_docs.push(imp_docs);
            }
        }
    }
}

pub fn build_doc_state(uri: &str, text: &str) -> DocState {
    let path = lsp_uri_to_path(uri);
    let source = SourceFile::new(0, &path, text);
    let lex = tokenize(&source);
    let mut parsed = parse_tokens(&lex.tokens);
    parsed.module.source_file = Some(path.clone());
    let module_docs = extract_module_docs(text, &parsed.module);

    let ws_root = find_workspace_root(&path);
    let search_roots = collect_search_roots(&ws_root);
    let mut imported_pairs = Vec::new();
    let mut imported_docs = Vec::new();
    let mut visited = HashSet::new();
    resolve_lsp_imports_rec(&path, &search_roots, &parsed.module, &mut visited, &mut imported_pairs, &mut imported_docs);
    let imported_mods: Vec<Module> = imported_pairs.iter().map(|(_, m)| m.clone()).collect();
    let (c_symbols, c_wcets) = collect_c_header_symbols_and_wcets_for_modules(
        &path,
        &search_roots,
        &parsed.module,
        &imported_mods,
    );
    let (sema, _, _) = analyze_program_for_target_with_wcets(
        &parsed.module,
        &imported_mods,
        None,
        &c_symbols,
        &c_wcets,
    );

    let mut diags = Vec::new();
    diags.extend(lex.diagnostics);
    diags.extend(parsed.diagnostics);
    diags.extend(sema.diagnostics);
    DocState {
        uri: uri.to_string(),
        text: text.to_string(),
        module: parsed.module,
        module_docs,
        imported: imported_pairs,
        imported_docs,
        diags,
    }
}

pub fn check_text(uri: &str, text: &str) -> Vec<Diagnostic> {
    build_doc_state(uri, text).diags
}

pub fn format_publish_diagnostics(uri: &str, diags: &[Diagnostic]) -> String {
    let mut items = Vec::with_capacity(diags.len());
    for d in diags {
        let line0 = d.span.line.saturating_sub(1);
        let col0 = d.span.col.saturating_sub(1);
        let end_col0 = col0 + d.span.len.max(1);
        let sev = match d.severity {
            Severity::Error => 1,
            Severity::Warning => 2,
        };
        items.push(format!(
            "{{\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}},\"severity\":{},\"code\":\"{}\",\"source\":\"mulk\",\"message\":\"{}\"}}",
            line0,
            col0,
            line0,
            end_col0,
            sev,
            json_escape(&d.code),
            json_escape(&d.message)
        ));
    }
    format!(
        "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/publishDiagnostics\",\"params\":{{\"uri\":\"{}\",\"diagnostics\":[{}]}}}}",
        json_escape(uri),
        items.join(",")
    )
}

fn read_lsp_message<R: BufRead>(reader: &mut R) -> io::Result<Option<String>> {
    let mut content_length: Option<usize> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
            if let Ok(len) = rest.trim().parse::<usize>() {
                content_length = Some(len);
            }
        }
    }

    let len = match content_length {
        Some(l) => l,
        None => return Ok(None),
    };
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

fn write_lsp_message<W: Write>(writer: &mut W, payload: &str) -> io::Result<()> {
    write!(
        writer,
        "Content-Length: {}\r\n\r\n{}",
        payload.len(),
        payload
    )?;
    writer.flush()
}

fn extract_json_usize(json: &str, key: &str) -> Option<usize> {
    let raw = extract_json_raw_field(json, key)?;
    raw.trim().parse::<usize>().ok()
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let mut search_from = 0usize;
    while let Some(pos) = json[search_from..].find(&needle) {
        let after_key = search_from + pos + needle.len();
        let rest = json[after_key..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let val_part = after_colon.trim_start();
            if let Some(after_quote) = val_part.strip_prefix('"') {
                return parse_json_str_body(after_quote);
            }
        }
        search_from = after_key;
    }
    None
}

fn parse_json_str_body(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

fn extract_json_raw_field(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let pos = json.find(&needle)?;
    let rest = json[pos + needle.len()..].trim_start();
    let after_colon = rest.strip_prefix(':')?.trim_start();
    if let Some(after_quote) = after_colon.strip_prefix('"') {
        let inner = parse_json_str_body(after_quote)?;
        Some(format!("\"{}\"", json_escape(&inner)))
    } else {
        let end = after_colon
            .find(|c: char| c == ',' || c == '}' || c.is_whitespace())
            .unwrap_or(after_colon.len());
        let token = &after_colon[..end];
        if token.is_empty() {
            None
        } else {
            Some(token.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn frame(body: &str) -> String {
        format!("Content-Length: {}\r\n\r\n{}", body.len(), body)
    }

    #[test]
    fn lsp_initialize_and_publish_diagnostics() {
        let init = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}";
        let did_open = "{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didOpen\",\"params\":{\"textDocument\":{\"uri\":\"file:///test.mlk\",\"text\":\"task t allow: [] {\\n  send 1 to net\\n}\"}}}";
        let shutdown = "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"shutdown\"}";
        let exit = "{\"jsonrpc\":\"2.0\",\"method\":\"exit\"}";

        let input = format!(
            "{}{}{}{}",
            frame(init),
            frame(did_open),
            frame(shutdown),
            frame(exit)
        );
        let mut reader = Cursor::new(input.into_bytes());
        let mut out = Vec::new();
        run_server(&mut reader, &mut out).unwrap();

        let resp = String::from_utf8(out).unwrap();
        assert!(resp.contains("\"mulk-lsp\""));
        assert!(resp.contains("completionProvider"));
        assert!(resp.contains("textDocument/publishDiagnostics"));
        assert!(resp.contains("\"E0501\""));
        assert!(resp.contains("\"id\":2"));
    }

    #[test]
    fn lsp_completion_hover_definition_symbols_formatting_and_quickfix() {
        let doc_text = "module demo.app\nimport std.units.{Meters}\nimport hal.{console}\nfunc addOne(x: i64) -> i64\n  memory: noHeap\n  allow: []\n{\n  return x + 1\n}\ntask t\n  memory: noHeap\n  allow: [console]\n{\n  let v = addOne(5)\n  send v to net\n}\n";
        let open_body = format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didOpen\",\"params\":{{\"textDocument\":{{\"uri\":\"file:///demo.mlk\",\"text\":\"{}\"}}}}}}",
            json_escape(doc_text)
        );
        let comp_imp = "{\"jsonrpc\":\"2.0\",\"id\":10,\"method\":\"textDocument/completion\",\"params\":{\"textDocument\":{\"uri\":\"file:///demo.mlk\"},\"position\":{\"line\":1,\"character\":7}}}";
        let hover_fn = "{\"jsonrpc\":\"2.0\",\"id\":11,\"method\":\"textDocument/hover\",\"params\":{\"textDocument\":{\"uri\":\"file:///demo.mlk\"},\"position\":{\"line\":13,\"character\":12}}}";
        let def_fn = "{\"jsonrpc\":\"2.0\",\"id\":12,\"method\":\"textDocument/definition\",\"params\":{\"textDocument\":{\"uri\":\"file:///demo.mlk\"},\"position\":{\"line\":13,\"character\":12}}}";
        let syms = "{\"jsonrpc\":\"2.0\",\"id\":13,\"method\":\"textDocument/documentSymbol\",\"params\":{\"textDocument\":{\"uri\":\"file:///demo.mlk\"}}}";
        let fmt_req = "{\"jsonrpc\":\"2.0\",\"id\":14,\"method\":\"textDocument/formatting\",\"params\":{\"textDocument\":{\"uri\":\"file:///demo.mlk\"}}}";
        let ca_req = "{\"jsonrpc\":\"2.0\",\"id\":15,\"method\":\"textDocument/codeAction\",\"params\":{\"textDocument\":{\"uri\":\"file:///demo.mlk\"}}}";
        let exit = "{\"jsonrpc\":\"2.0\",\"method\":\"exit\"}";

        let input = format!(
            "{}{}{}{}{}{}{}{}",
            frame(&open_body),
            frame(comp_imp),
            frame(hover_fn),
            frame(def_fn),
            frame(syms),
            frame(fmt_req),
            frame(ca_req),
            frame(exit)
        );
        let mut reader = Cursor::new(input.into_bytes());
        let mut out = Vec::new();
        run_server(&mut reader, &mut out).unwrap();

        let resp = String::from_utf8(out).unwrap();
        assert!(resp.contains("\"label\":\"std.data.redis\""), "resp={resp}");
        assert!(resp.contains("func addOne(x: i64) -> i64"), "resp={resp}");
        assert!(resp.contains("\"line\":3"), "expected addOne goto-def line 3 in {resp}");
        assert!(resp.contains("\"name\":\"addOne\""), "resp={resp}");
        assert!(resp.contains("newText"), "expected formatting edit in {resp}");
        assert!(resp.contains("Add `net` to `allow: [...]`"), "expected quickfix in {resp}");
    }

    #[test]
    fn lsp_clean_file_publishes_empty_diagnostics() {
        let diags = check_text("file:///ok.mlk", "task t allow: [console] {\n  send \"hi\" to console\n}\n");
        assert!(diags.is_empty());
        let msg = format_publish_diagnostics("file:///ok.mlk", &diags);
        assert!(msg.contains("\"diagnostics\":[]"));
    }

    #[test]
    fn lsp_cross_module_completion_hover_and_definition() {
        let repo_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
        let test_uri = format!("file://{}/tests/stdlib_test.mlk", repo_root.display());
        let src = std::fs::read_to_string(repo_root.join("tests/stdlib_test.mlk")).unwrap();
        let doc = build_doc_state(&test_uri, &src);
        assert!(!doc.imported.is_empty(), "expected imported std modules in DocState");
        assert!(doc.diags.iter().all(|d| d.severity != Severity::Error), "diags={:?}", doc.diags);
        let comp = handle_completion(&doc, 8, 4);
        assert!(comp.contains("clamp"), "expected cross-module std.math.clamp completion in {comp}");
        // Position of `abs` on 0-based line 12
        let hover = handle_hover(&doc, 12, 14);
        assert!(hover.contains("abs"), "expected cross-module hover for abs: {hover}");
        let def = handle_definition(&doc, 12, 14);
        assert!(def.contains("std/math/math.mlk"), "expected cross-module goto-definition to std/math/math.mlk: {def}");
    }

    #[test]
    fn lsp_recognizes_orm_web_muid_test_and_attributes() {
        let src = r#"module demo.ide
@tenantScoped("orgId")
table record Order {
    @key id: Muid<Order>
    orgId: Uuid
}
route POST "/v1/orders" expose: [.http] allow: [db, net] {
    let ok = true
}
test "orm and muid" allow: [clock, db, fs] {
    let o = muidNewFor(Order)
    db.
    @
    assertEq(1, 1)
}
"#;
        let doc = build_doc_state("file:///demo_ide.mlk", src);
        let syms = handle_document_symbols(&doc);
        assert!(syms.contains("\"detail\":\"route\""), "syms={syms}");
        assert!(syms.contains("\"detail\":\"test\""), "syms={syms}");

        let db_dot = handle_completion(&doc, 11, 7);
        assert!(db_dot.contains("scoped"), "missing db.scoped: {db_dot}");
        assert!(db_dot.contains("only"), "missing db.only: {db_dot}");

        let at_comp = handle_completion(&doc, 12, 5);
        assert!(at_comp.contains("@tenantScoped"), "missing @tenantScoped: {at_comp}");
        assert!(at_comp.contains("@systemAdmin"), "missing @systemAdmin: {at_comp}");

        let def_var = handle_definition(&doc, 10, 8);
        assert!(def_var.contains("demo_ide.mlk"), "missing goto-def inside test block: {def_var}");

        let hov_route = handle_hover(&doc, 6, 1);
        assert!(hov_route.contains("mulk.web"), "missing hover on route: {hov_route}");
        let hov_muid = handle_hover(&doc, 3, 14);
        assert!(hov_muid.contains("MUID-256"), "missing hover on Muid: {hov_muid}");
    }

    #[test]
    fn lsp_signature_help_references_rename_codelens_and_inlay_hints() {
        let src = r#"module demo.intel
import hal.{console}
@tenantScoped("orgId")
table record Ticket {
    @key id: Muid<Ticket>
    orgId: Uuid
}
func computeScaled(base: i64, gain: i64) -> i64
    memory: noHeap
    allow: []
{
    return base * gain
}
task main
    memory: noHeap
    allow: [console]
{
    let angle = 0.5.rad
    let total = computeScaled(10, 2)
    send angle to console
    send total to console
}
test "math check"
    allow: []
{
    assertEq(computeScaled(3, 4), 12)
}
"#;
        let open_body = format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didOpen\",\"params\":{{\"textDocument\":{{\"uri\":\"file:///intel.mlk\",\"text\":\"{}\"}}}}}}",
            json_escape(src)
        );
        // Line 18: `    let total = computeScaled(10, 2)` -> col 34 is inside 2nd arg after `,`
        let sig_req = "{\"jsonrpc\":\"2.0\",\"id\":21,\"method\":\"textDocument/signatureHelp\",\"params\":{\"textDocument\":{\"uri\":\"file:///intel.mlk\"},\"position\":{\"line\":18,\"character\":34}}}";
        let refs_req = "{\"jsonrpc\":\"2.0\",\"id\":22,\"method\":\"textDocument/references\",\"params\":{\"textDocument\":{\"uri\":\"file:///intel.mlk\"},\"position\":{\"line\":7,\"character\":8}}}";
        let prep_req = "{\"jsonrpc\":\"2.0\",\"id\":23,\"method\":\"textDocument/prepareRename\",\"params\":{\"textDocument\":{\"uri\":\"file:///intel.mlk\"},\"position\":{\"line\":7,\"character\":8}}}";
        let ren_req = "{\"jsonrpc\":\"2.0\",\"id\":24,\"method\":\"textDocument/rename\",\"params\":{\"textDocument\":{\"uri\":\"file:///intel.mlk\"},\"position\":{\"line\":7,\"character\":8},\"newName\":\"scaleValue\"}}";
        let lens_req = "{\"jsonrpc\":\"2.0\",\"id\":25,\"method\":\"textDocument/codeLens\",\"params\":{\"textDocument\":{\"uri\":\"file:///intel.mlk\"}}}";
        let hint_req = "{\"jsonrpc\":\"2.0\",\"id\":26,\"method\":\"textDocument/inlayHint\",\"params\":{\"textDocument\":{\"uri\":\"file:///intel.mlk\"}}}";
        let exit = "{\"jsonrpc\":\"2.0\",\"method\":\"exit\"}";

        let input = format!(
            "{}{}{}{}{}{}{}{}",
            frame(&open_body),
            frame(sig_req),
            frame(refs_req),
            frame(prep_req),
            frame(ren_req),
            frame(lens_req),
            frame(hint_req),
            frame(exit)
        );
        let mut reader = Cursor::new(input.into_bytes());
        let mut out = Vec::new();
        run_server(&mut reader, &mut out).unwrap();

        let resp = String::from_utf8(out).unwrap();
        assert!(resp.contains("computeScaled(base: i64, gain: i64)"), "sig: {resp}");
        assert!(resp.contains("\"activeParameter\":1"), "activeParam: {resp}");
        assert!(resp.contains("\"line\":25"), "expected ref in test at line 25: {resp}");
        assert!(resp.contains("\"placeholder\":\"computeScaled\""), "prep: {resp}");
        assert!(resp.contains("\"newText\":\"scaleValue\""), "rename: {resp}");
        assert!(resp.contains("\"command\":\"mulk.runFile\""), "codeLens run: {resp}");
        assert!(resp.contains("\"command\":\"mulk.testFile\""), "codeLens test: {resp}");
        assert!(resp.contains("\"command\":\"mulk.dbVerify\""), "codeLens dbVerify: {resp}");
        assert!(resp.contains("\": Radians\""), "inlay hint Radians: {resp}");
    }

    #[test]
    fn lsp_super_intelligence_containers_temps_folding_semantic_tokens() {
        let src = r#"module demo.super_intel
import hal.{console}

record Node {
    val: i64
}

func useBadNoHeap() -> i64
    memory: noHeap
    allow: []
{
    let items = List.new()
    return items.len()
}

task main
    memory: heap
    allow: [console]
{
    let secret apiKey = "sk-live"
    let t = 25.0.degC
    let xs = List.new()
    let p = Own.new(Node { val: 7 })
    always {
        Own.free(p)
    }
    send t to console
    send xs.len() to console
}
"#;
        let open_body = format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didOpen\",\"params\":{{\"textDocument\":{{\"uri\":\"file:///super.mlk\",\"text\":\"{}\"}}}}}}",
            json_escape(src)
        );
        // `xs.` completion at line 27 col 12 (`    send xs.`)
        let dot_req = "{\"jsonrpc\":\"2.0\",\"id\":31,\"method\":\"textDocument/completion\",\"params\":{\"textDocument\":{\"uri\":\"file:///super.mlk\"},\"position\":{\"line\":27,\"character\":12}}}";
        let mem_req = "{\"jsonrpc\":\"2.0\",\"id\":32,\"method\":\"textDocument/completion\",\"params\":{\"textDocument\":{\"uri\":\"file:///super.mlk\"},\"position\":{\"line\":8,\"character\":11}}}";
        let hint_req = "{\"jsonrpc\":\"2.0\",\"id\":33,\"method\":\"textDocument/inlayHint\",\"params\":{\"textDocument\":{\"uri\":\"file:///super.mlk\"}}}";
        let act_req = "{\"jsonrpc\":\"2.0\",\"id\":34,\"method\":\"textDocument/codeAction\",\"params\":{\"textDocument\":{\"uri\":\"file:///super.mlk\"}}}";
        let fold_req = "{\"jsonrpc\":\"2.0\",\"id\":35,\"method\":\"textDocument/foldingRange\",\"params\":{\"textDocument\":{\"uri\":\"file:///super.mlk\"}}}";
        let sem_req = "{\"jsonrpc\":\"2.0\",\"id\":36,\"method\":\"textDocument/semanticTokens/full\",\"params\":{\"textDocument\":{\"uri\":\"file:///super.mlk\"}}}";
        let ws_req = "{\"jsonrpc\":\"2.0\",\"id\":37,\"method\":\"workspace/symbol\",\"params\":{\"query\":\"Node\"}}";
        let exit = "{\"jsonrpc\":\"2.0\",\"method\":\"exit\"}";

        let input = format!(
            "{}{}{}{}{}{}{}{}{}",
            frame(&open_body),
            frame(dot_req),
            frame(mem_req),
            frame(hint_req),
            frame(act_req),
            frame(fold_req),
            frame(sem_req),
            frame(ws_req),
            frame(exit)
        );
        let mut reader = Cursor::new(input.into_bytes());
        let mut out = Vec::new();
        run_server(&mut reader, &mut out).unwrap();

        let resp = String::from_utf8(out).unwrap();
        assert!(resp.contains("\"label\":\"push\""), "List receiver dot completion: {resp}");
        assert!(resp.contains("\"label\":\"arena\""), "memory: completion: {resp}");
        assert!(resp.contains("\": TempC\""), "TempC inlay hint: {resp}");
        assert!(resp.contains("\": Own<Node>\""), "Own<Node> inlay hint: {resp}");
        assert!(resp.contains("memory: heap"), "E0401 noHeap->heap quickfix: {resp}");
        assert!(resp.contains("\"startLine\":23"), "always block fold range: {resp}");
        assert!(resp.contains("\"data\":["), "semantic tokens data: {resp}");
        assert!(resp.contains("\"name\":\"Node\""), "workspace/symbol Node: {resp}");
    }

    #[test]
    fn lsp_renders_docstrings_in_hover_and_completion() {
        let src = r#"//! Telemetry math utilities.
module demo.telemetry

/// Clamp motor torque to safe physical actuator limits.
/// - `val`: desired output
func clampTorque(val: i64) -> i64
    memory: noHeap
    allow: []
{
    return val
}

task main
    memory: noHeap
    allow: [console]
{
    let out = clampTorque(10)
    send out to console
}
"#;
        let doc = build_doc_state("file:///telemetry_doc.mlk", src);
        let hover = handle_hover(&doc, 16, 15);
        assert!(
            hover.contains("Clamp motor torque to safe physical actuator limits."),
            "expected docstring in hover: {hover}"
        );
        let comp = handle_completion(&doc, 17, 4);
        assert!(
            comp.contains("Clamp motor torque to safe physical actuator limits."),
            "expected docstring summary in completion: {comp}"
        );
    }

    #[test]
    fn lsp_v05_rt_telemetry_pqc_wcet_quickfix_and_profile_codelens() {
        let src = "\
module v05.probe

import std.crypto.pq.{mlkem768SelfTest}
import c \"sensor.h\" as sensor

func readSensor() -> i64
    allow: [ffi]
{
    return 1
}

task main
    allow: [console]
{
    let a: Atomic<i64> = Atomic.new(0)
    let b = a.
    let q = mlkem768SelfTest()
    let ticks = rtTicks()
    let p99 = rtP99JitterNs()
    let ok = withinOk()
}

task loop_rt
    every: 500.us
    memory: noHeap
    allow: [ffi]
{
    let v = readSensor()
}

@";
        let doc = build_doc_state("file:///v05_probe.mlk", src);
        let line_of = |needle: &str| {
            src.lines()
                .position(|l| l.contains(needle))
                .expect(needle)
        };

        // 1. Attribute completion for @wcet
        let attr_line = src.lines().position(|l| l == "@").expect("@ line");
        let attr_comp = handle_completion(&doc, attr_line, 1);
        assert!(
            attr_comp.contains("\"label\":\"@wcet\""),
            "expected @wcet attribute completion: {attr_comp}"
        );

        // 2. Dot completion on Atomic<i64> includes wrappingAdd
        let dot_line = line_of("let b = a.");
        let atomic_comp = handle_completion(&doc, dot_line, 10);
        assert!(
            atomic_comp.contains("\"label\":\"wrappingAdd\""),
            "expected Atomic.wrappingAdd completion: {atomic_comp}"
        );

        // 3. Stdlib completion includes rtTicks & mlkem768SelfTest
        let fn_line = line_of("let ticks = rtTicks()");
        let fn_comp = handle_completion(&doc, fn_line, 19);
        assert!(
            fn_comp.contains("\"label\":\"rtTicks\""),
            "expected rtTicks completion: {fn_comp}"
        );
        assert!(
            fn_comp.contains("\"label\":\"mlkem768SelfTest\""),
            "expected mlkem768SelfTest completion: {fn_comp}"
        );

        // 4. Hover docs for rtP99JitterNs and mlkem768SelfTest
        let p99_line = line_of("let p99 = rtP99JitterNs()");
        let p99_col = src.lines().nth(p99_line).unwrap().find("rtP99JitterNs").unwrap() + 2;
        let hover_p99 = handle_hover(&doc, p99_line, p99_col);
        assert!(
            hover_p99.contains("Hard Real-Time Scheduler Telemetry"),
            "expected RT telemetry hover doc: {hover_p99}"
        );
        let pqc_line = line_of("let q = mlkem768SelfTest()");
        let pqc_col = src.lines().nth(pqc_line).unwrap().find("mlkem768SelfTest").unwrap() + 2;
        let hover_pqc = handle_hover(&doc, pqc_line, pqc_col);
        assert!(
            hover_pqc.contains("ML-KEM-768"),
            "expected FIPS 203 ML-KEM-768 hover doc: {hover_pqc}"
        );

        // 5. Inlay hints infer : i64 on rtTicks/rtP99JitterNs and : bool on withinOk/mlkem768SelfTest
        let hints = handle_inlay_hints(&doc);
        assert!(hints.contains(": i64"), "expected : i64 inlay hint: {hints}");
        assert!(hints.contains(": bool"), "expected : bool inlay hint: {hints}");

        // 6. CodeLens on task main includes Profile
        let lenses = handle_code_lens(&doc);
        assert!(
            lenses.contains("\"title\":\"Profile\",\"command\":\"mulk.profileFile\""),
            "expected Profile CodeLens on task main: {lenses}"
        );

        // 7. Quick Fix for E0407 on import c "..." when unannotated C FFI fails WCET
        let qf_dir = std::env::temp_dir().join("mulk_lsp_v05_qf_test");
        let _ = std::fs::create_dir_all(&qf_dir);
        let hdr_path = qf_dir.join("sensor_bus.h");
        std::fs::write(&hdr_path, "static inline long long readSample(void) { return 1; }\n")
            .expect("write temp header");
        let mlk_path = qf_dir.join("qf.mlk");
        let e0407_src = "\
module v05.qf

import c \"sensor_bus.h\"

task tick
    every: 500.us
    memory: noHeap
    allow: [ffi, console]
{
    let x = readSample()
    send x to console
}";
        let e0407_uri = format!("file://{}", mlk_path.display());
        let e0407_doc = build_doc_state(&e0407_uri, e0407_src);
        let actions = handle_code_actions(&e0407_doc);
        let _ = std::fs::remove_dir_all(&qf_dir);
        assert!(
            actions.contains("@wcet(ns: 1000) "),
            "expected E0407 @wcet(ns: 1000) quickfix when unannotated import c fails WCET: {actions}"
        );
    }

    #[test]
    fn lsp_predictive_intelligence_and_milestone3_coverage() {
        let src = "\
module m3.predict

import std.crypto.pq.{mlkem768KeyGen, mldsa65Sign}

enum ConnState {
    Ready(i64)
    Empty
    Failed(str)
}

record TelemetryReq {
    id: Uuid
    port: Port
}

func matLayer(read a: Tensor<[2, 2], f16>, read b: Tensor<[2, 2], f16>) -> Tensor<[2, 2], f16>
    allow: []
{
    return matmul(a, b)
}

task main
    memory: heap
    allow: [console]
{
    let secret deviceKey = \"dev-secret-32-bytes-key-material!\"
    let kp = mlkem768KeyGen()
    let cdeg = toCelsius(25.0.degC)
    let buf = Text.new()
    
    let s = encrypt(
    let stVal: ConnState = ConnState.Ready(1)
    match stVal {
    
    let r = parse(
}";
        let doc = build_doc_state("file:///m3_predict.mlk", src);
        let line_of = |needle: &str| {
            src.lines()
                .position(|l| l.contains(needle))
                .expect(needle)
        };

        // 1. Predictive resource cleanup (`always { buf.free() }`) right after `let buf = Text.new()`
        let buf_line = line_of("let buf = Text.new()") + 1;
        let pred_always = handle_inline_prediction(&doc, buf_line, 4);
        assert!(
            pred_always.contains("always {") && pred_always.contains("buf.free()"),
            "expected predictive always cleanup: {pred_always}"
        );

        // 2. Predictive AEAD secret key inside `encrypt(`
        let enc_line = line_of("let s = encrypt(");
        let pred_enc = handle_inline_prediction(&doc, enc_line, 20);
        assert!(
            pred_enc.contains("using: deviceKey"),
            "expected predictive encrypt key completion: {pred_enc}"
        );

        // 3. Predictive exhaustive enum `match` arms
        let match_line = line_of("match stVal {") + 1;
        let pred_match = handle_inline_prediction(&doc, match_line, 4);
        assert!(
            pred_match.contains("Ready(") && pred_match.contains("Empty") && pred_match.contains("Failed("),
            "expected exhaustive enum match arm prediction: {pred_match}"
        );

        // 4. Contextual record name completion inside `parse(`
        let parse_line = line_of("let r = parse(");
        let parse_comp = handle_completion(&doc, parse_line, 18);
        assert!(
            parse_comp.contains("\"label\":\"TelemetryReq\""),
            "expected contextual TelemetryReq completion inside parse(: {parse_comp}"
        );

        // 5. PQC & Unit inlay hints (`MlKem768KeyPair`, `f64` for `toCelsius`)
        let hints = handle_inlay_hints(&doc);
        assert!(hints.contains(": MlKem768KeyPair"), "expected MlKem768KeyPair hint: {hints}");
        assert!(hints.contains(": f64"), "expected f64 hint for toCelsius: {hints}");

        // 6. CodeLens includes GPU Kernels on matLayer and Play WASI / Bench on task main
        let lenses = handle_code_lens(&doc);
        assert!(lenses.contains("\"command\":\"mulk.playWasi\""), "expected Play WASI lens: {lenses}");
        assert!(lenses.contains("\"command\":\"mulk.kernelInspect\""), "expected GPU Kernels lens: {lenses}");

        // 7. Quick fixes for E0510 secret leak & E0402 while in realtime
        let qf_src = "\
module m3.qffix
import hal.{console}

task loop_rt
    every: 500.us
    memory: noHeap
    allow: [console]
{
    let secret tok = \"tok_secret\"
    send tok to console
    while true {
        break
    }
}";
        let qf_doc = build_doc_state("file:///m3_qf.mlk", qf_src);
        let actions = handle_code_actions(&qf_doc);
        assert!(actions.contains("declassify("), "expected E0510 quick fix: {actions}");
        assert!(actions.contains("for _i in 0..<"), "expected E0402 quick fix: {actions}");
    }
}
