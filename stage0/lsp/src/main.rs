mod intel;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, BufReader, Write};

use intel::{
    DocState, format_publish_diagnostics_enriched, handle_code_actions, handle_code_lens,
    handle_completion, handle_definition, handle_document_highlight, handle_document_symbols,
    handle_folding_ranges, handle_formatting, handle_hover, handle_incoming_calls,
    handle_inlay_hints, handle_inline_prediction, handle_inspect_file,
    handle_linked_editing_range, handle_outgoing_calls, handle_prepare_call_hierarchy,
    handle_prepare_rename, handle_prepare_type_hierarchy, handle_references_workspace,
    handle_rename_workspace, handle_selection_ranges, handle_semantic_tokens,
    handle_signature_help, handle_type_definition, handle_type_hierarchy_subtypes,
    handle_type_hierarchy_supertypes, handle_workspace_symbols, json_escape,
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
                        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"capabilities\":{{\"textDocumentSync\":1,\"completionProvider\":{{\"triggerCharacters\":[\".\",\":\",\" \",\"@\"]}},\"inlineCompletionProvider\":true,\"signatureHelpProvider\":{{\"triggerCharacters\":[\"(\",\",\"]}},\"hoverProvider\":true,\"definitionProvider\":true,\"typeDefinitionProvider\":true,\"documentHighlightProvider\":true,\"selectionRangeProvider\":true,\"linkedEditingRangeProvider\":true,\"typeHierarchyProvider\":true,\"referencesProvider\":true,\"renameProvider\":{{\"prepareProvider\":true}},\"documentSymbolProvider\":true,\"workspaceSymbolProvider\":true,\"callHierarchyProvider\":true,\"foldingRangeProvider\":true,\"documentFormattingProvider\":true,\"codeActionProvider\":{{\"codeActionKinds\":[\"quickfix\",\"source.organizeImports\"]}},\"codeLensProvider\":{{\"resolveProvider\":false}},\"inlayHintProvider\":true,\"semanticTokensProvider\":{{\"legend\":{{\"tokenTypes\":[\"namespace\",\"type\",\"struct\",\"enum\",\"interface\",\"function\",\"method\",\"property\",\"variable\",\"parameter\",\"keyword\",\"modifier\",\"number\"],\"tokenModifiers\":[\"declaration\",\"readonly\",\"secret\",\"unit\"]}},\"full\":true}}}},\"serverInfo\":{{\"name\":\"mulk-lsp\",\"version\":\"{}\"}}}}}}",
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
                        let notif = format_publish_diagnostics_enriched(&state);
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
                        .map(|d| handle_references_workspace(d, &docs, line, ch))
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/documentHighlight" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_document_highlight(d, line, ch))
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/typeDefinition" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_type_definition(d, line, ch))
                        .unwrap_or_else(|| "null".to_string());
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
                        .map(|d| handle_rename_workspace(d, &docs, line, ch, &new_name))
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
            "textDocument/prepareCallHierarchy" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_prepare_call_hierarchy(d, line, ch))
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "callHierarchy/incomingCalls" => {
                if let Some(req_id) = id {
                    let name = extract_json_string(&msg, "name").unwrap_or_default();
                    let res = handle_incoming_calls(&docs, &name);
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "callHierarchy/outgoingCalls" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let name = extract_json_string(&msg, "name").unwrap_or_default();
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_outgoing_calls(d, &name))
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/selectionRange" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let positions = extract_json_positions(&msg);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_selection_ranges(d, &positions))
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/linkedEditingRange" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_linked_editing_range(d, line, ch))
                        .unwrap_or_else(|| "null".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "textDocument/prepareTypeHierarchy" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let line = extract_json_usize(&msg, "line").unwrap_or(0);
                    let ch = extract_json_usize(&msg, "character").unwrap_or(0);
                    let res = docs
                        .get(&uri)
                        .map(|d| handle_prepare_type_hierarchy(d, line, ch))
                        .unwrap_or_else(|| "[]".to_string());
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "typeHierarchy/supertypes" => {
                if let Some(req_id) = id {
                    let name = extract_json_string(&msg, "name").unwrap_or_default();
                    let res = handle_type_hierarchy_supertypes(&docs, &name);
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "typeHierarchy/subtypes" => {
                if let Some(req_id) = id {
                    let name = extract_json_string(&msg, "name").unwrap_or_default();
                    let res = handle_type_hierarchy_subtypes(&docs, &name);
                    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}", req_id, res);
                    write_lsp_message(writer, &body)?;
                }
            }
            "mulk/inspectFile" => {
                if let Some(req_id) = id {
                    let uri = extract_json_string(&msg, "uri").unwrap_or_default();
                    let res = docs
                        .get(&uri)
                        .map(handle_inspect_file)
                        .unwrap_or_else(|| "null".to_string());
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
            let imp_file_id = visited.len() as u32;
            let sf = SourceFile::new(imp_file_id, &key, src);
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
    diags.extend(sema.diagnostics.into_iter().filter(|d| d.span.file_id == 0));
    DocState {
        uri: uri.to_string(),
        text: text.to_string(),
        module: parsed.module,
        module_docs,
        imported: imported_pairs,
        imported_docs,
        diags,
        workspace_root: ws_root.to_string_lossy().into_owned(),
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

fn extract_json_positions(json: &str) -> Vec<(usize, usize)> {
    let mut positions = Vec::new();
    let mut search = 0usize;
    while let Some(pos) = json[search..].find("\"line\"") {
        let abs = search + pos;
        if let Some(l) = extract_json_usize(&json[abs..], "line") {
            let c = extract_json_usize(&json[abs..], "character").unwrap_or(0);
            positions.push((l, c));
        }
        search = abs + 6;
    }
    if positions.is_empty() {
        positions.push((0, 0));
    }
    positions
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
                '/' => out.push('/'),
                'b' => out.push('\u{0008}'),
                'f' => out.push('\u{000c}'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let mut hex = String::with_capacity(4);
                    for _ in 0..4 {
                        hex.push(chars.next()?);
                    }
                    if let Ok(code) = u16::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(code as u32) {
                            out.push(ch);
                        }
                    }
                }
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
        let comp_line = src.lines().position(|l| l.starts_with("test ")).unwrap().saturating_sub(1);
        let comp = handle_completion(&doc, comp_line, 4);
        assert!(comp.contains("clamp"), "expected cross-module std.math.clamp completion in {comp}");
        let abs_line = src.lines().position(|l| l.contains("abs(-12.5)")).unwrap();
        let abs_col = src.lines().nth(abs_line).unwrap().find("abs(").unwrap() + 1;
        let hover = handle_hover(&doc, abs_line, abs_col);
        assert!(hover.contains("abs"), "expected cross-module hover for abs: {hover}");
        let def = handle_definition(&doc, abs_line, abs_col);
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

    #[test]
    fn lsp_super_intel_v07_multi_file_call_hierarchy_and_inspect() {
        let repo_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
        let main_path = repo_root.join("examples/nexus_edge_gateway/src/main.mlk");
        let main_uri = format!("file://{}", main_path.display());
        let main_src = std::fs::read_to_string(&main_path).unwrap();
        let main_doc = build_doc_state(&main_uri, &main_src);
        assert!(
            main_doc.diags.iter().all(|d| d.severity != Severity::Error),
            "nexus main diags={:?}",
            main_doc.diags
        );

        // 1. Inspect file JSON includes capabilities, imports, secrets, rtItems
        let inspect = handle_inspect_file(&main_doc);
        assert!(inspect.contains("\"moduleName\":\"src.main\""), "inspect={inspect}");
        assert!(inspect.contains("\"capabilities\":["), "inspect={inspect}");
        assert!(inspect.contains("\"secrets\":["), "inspect={inspect}");

        // 2. Call hierarchy on `checkRequestAuth` across routes/functions
        let call_line = main_src
            .lines()
            .position(|l| l.contains("checkRequestAuth("))
            .unwrap();
        let call_col = main_src.lines().nth(call_line).unwrap().find("checkRequestAuth").unwrap() + 2;
        let prep = handle_prepare_call_hierarchy(&main_doc, call_line, call_col);
        assert!(prep.contains("\"name\":\"checkRequestAuth\""), "prep={prep}");
        let mut docs_map = HashMap::new();
        docs_map.insert(main_uri.clone(), main_doc.clone());
        let incoming = handle_incoming_calls(&docs_map, "checkRequestAuth");
        assert!(incoming.contains("\"from\":"), "incoming={incoming}");
        let outgoing = handle_outgoing_calls(&main_doc, "checkRequestAuth");
        assert!(outgoing.contains("\"to\":"), "outgoing={outgoing}");

        // 3. Local variable completion, record literal fields, Enum.Variant, import braces & project discovery
        let synth_src = "\
module nexus.scratch
import src.storage.wal_ledger.{}
import src.core.telemetry.{TelemetrySample, AlertState}
func helperDemo(countLimit: i64) -> i64
    allow: []
{
    let localStep = countLimit + 1
    let st = AlertState.
    let f = TelemetrySample {
        
    }
    return localStep
}
";
        let synth_uri = format!("file://{}/examples/nexus_edge_gateway/src/scratch_test.mlk", repo_root.display());
        let synth_doc = build_doc_state(&synth_uri, synth_src);

        // Local var completion on return line
        let ret_line = synth_src.lines().position(|l| l.contains("return localStep")).unwrap();
        let gen_comp = handle_completion(&synth_doc, ret_line, 11);
        assert!(gen_comp.contains("\"label\":\"localStep\""), "missing local var: {gen_comp}");
        assert!(gen_comp.contains("\"label\":\"countLimit\""), "missing param var: {gen_comp}");

        // Enum.Variant dot completion
        let enum_line = synth_src.lines().position(|l| l.contains("let st = AlertState.")).unwrap();
        let enum_comp = handle_completion(&synth_doc, enum_line, 24);
        assert!(enum_comp.contains("\"label\":\"Critical\""), "missing enum variant: {enum_comp}");

        // Record literal field completion inside `TelemetrySample {`
        let rec_empty_line = synth_src.lines().position(|l| l.contains("let f = TelemetrySample {")).unwrap() + 1;
        let rec_comp = handle_completion(&synth_doc, rec_empty_line, 8);
        assert!(rec_comp.contains("\"label\":\"tempMilliC\""), "missing record field: {rec_comp}");

        // Inline next-field prediction inside `TelemetrySample {`
        let rec_pred = handle_inline_prediction(&synth_doc, rec_empty_line, 8);
        assert!(rec_pred.contains("seq: "), "missing record field inline prediction: {rec_pred}");

        // Braced import symbol completion (`import src.storage.wal_ledger.{`)
        let imp_line = synth_src.lines().position(|l| l.contains("import src.storage.wal_ledger.{")).unwrap();
        let imp_col = synth_src.lines().nth(imp_line).unwrap().find('{').unwrap() + 1;
        let imp_comp = handle_completion(&synth_doc, imp_line, imp_col);
        assert!(imp_comp.contains("\"label\":\"EdgeEvent\"") || imp_comp.contains("\"label\":\"ingestWalBatch\""), "missing imported brace symbol: {imp_comp}");

        // Cross-file workspace symbols (`Cmd+T`) finds unread symbols like EdgeEvent in nexus_edge_gateway
        let ws_syms = handle_workspace_symbols(&docs_map, "EdgeEvent");
        assert!(ws_syms.contains("\"name\":\"EdgeEvent\""), "ws_syms={ws_syms}");

        // TypeDefinition & DocumentHighlight & Cross-file references
        let local_def_line = synth_src.lines().position(|l| l.contains("let localStep =")).unwrap();
        let local_col = synth_src.lines().nth(local_def_line).unwrap().find("localStep").unwrap() + 1;
        let hl = handle_document_highlight(&synth_doc, local_def_line, local_col);
        assert!(hl.contains("\"kind\":3") && hl.contains("\"kind\":2"), "hl={hl}");

        let st_line = synth_src.lines().position(|l| l.contains("let f = TelemetrySample")).unwrap();
        let st_col = synth_src.lines().nth(st_line).unwrap().find("TelemetrySample").unwrap() + 2;
        let td = handle_type_definition(&synth_doc, st_line, st_col);
        assert!(td.contains("telemetry.mlk"), "td={td}");

        // JSON \uXXXX unescaping check
        let unescaped = parse_json_str_body("a\\u003cb\\/c\\\"\"").unwrap();
        assert_eq!(unescaped, "a<b/c\"");

        // Type Hierarchy, Selection Range, Linked Editing Range, Organize Imports & E0510 relatedInformation
        let adv_src = "\
module demo.adv
import std.units.{Meters}
import hal.{console}
import src.core.telemetry.{AlertState}
trait SensorCodec {
    func label() -> str
}
record CustomFrame {
    val: i64
}
impl SensorCodec for CustomFrame {
    func label() -> str
        allow: []
    {
        return \"ok\"
    }
}
task main
    allow: [console]
{
    let localCounter = 1
    let doubleVal = localCounter + 1
    let secret secKey = \"sk_123\"
    send secKey to console
}
";
        let adv_doc = build_doc_state("file:///adv.mlk", adv_src);
        let mut adv_map = HashMap::new();
        adv_map.insert(adv_doc.uri.clone(), adv_doc.clone());

        let tr_line = adv_src.lines().position(|l| l.contains("trait SensorCodec")).unwrap();
        let tr_col = adv_src.lines().nth(tr_line).unwrap().find("SensorCodec").unwrap() + 2;
        let th_prep = handle_prepare_type_hierarchy(&adv_doc, tr_line, tr_col);
        assert!(th_prep.contains("\"name\":\"SensorCodec\""), "th_prep={th_prep}");
        let subs = handle_type_hierarchy_subtypes(&adv_map, "SensorCodec");
        assert!(subs.contains("\"name\":\"CustomFrame\""), "subs={subs}");
        let sups = handle_type_hierarchy_supertypes(&adv_map, "CustomFrame");
        assert!(sups.contains("\"name\":\"SensorCodec\""), "sups={sups}");

        let lc_line = adv_src.lines().position(|l| l.contains("let localCounter = 1")).unwrap();
        let lc_col = adv_src.lines().nth(lc_line).unwrap().find("localCounter").unwrap() + 2;
        let sel = handle_selection_ranges(&adv_doc, &[(lc_line, lc_col)]);
        assert!(sel.contains("\"parent\":"), "sel={sel}");
        let linked = handle_linked_editing_range(&adv_doc, lc_line, lc_col);
        assert!(linked.contains("\"wordPattern\""), "linked={linked}");

        let actions = handle_code_actions(&adv_doc);
        assert!(actions.contains("\"kind\":\"source.organizeImports\""), "org_imp={actions}");

        let pub_diag = format_publish_diagnostics_enriched(&adv_doc);
        assert!(pub_diag.contains("originally declared here"), "related={pub_diag}");
    }

    #[test]
    fn lsp_route_memory_default_and_cross_file_diags_isolated() {
        let dir = std::env::temp_dir().join(format!("mulk_lsp_e1_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let dep_path = dir.join("dep.mlk");
        let main_path = dir.join("main.mlk");
        // Put a net capability violation inside dep.mlk so sema sees a foreign-file error.
        std::fs::write(
            &dep_path,
            "module dep\nimport hal.{net}\nfunc helper() -> i64 allow: [] {\n    let _ = net\n    return 1\n}\n",
        )
        .unwrap();
        let main_src = "\
module main
import dep.{helper}
import hal.{console}
route GET \"/v1/health\" expose: [.http] allow: [console] {
    let bs = Bytes.new()
    var i: i64 = 0
    while i < 2 {
        i = i + 1
    }
    bs.free()
    send \"ok\" to console
}
";
        std::fs::write(&main_path, main_src).unwrap();
        let main_uri = format!("file://{}", main_path.display());
        let doc = build_doc_state(&main_uri, main_src);

        let inspect = handle_inspect_file(&doc);
        assert!(
            inspect.contains("\"kind\":\"route\"") && !inspect.contains("\"memory\":\"noHeap\""),
            "route inspect must not claim noHeap: {inspect}"
        );
        assert!(
            doc.diags.iter().all(|d| d.span.file_id == 0),
            "foreign diagnostics leaked into open document state: {:?}",
            doc.diags
        );
        let pub_diag = format_publish_diagnostics_enriched(&doc);
        assert!(
            pub_diag.contains("\"diagnostics\":[]"),
            "expected clean open doc without foreign E0401/E0501 bleed: {pub_diag}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lsp_batch2_scoped_dot_rename_type_def_and_predictions() {
        let dir = std::env::temp_dir().join(format!("mulk_lsp_batch2_{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("demo"));
        std::fs::write(
            dir.join("Mulk.toml"),
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2027\"\n",
        )
        .unwrap();
        let types_path = dir.join("demo").join("models.mlk");
        let types_src = "\
module demo.models
public record SensorReading {
    temp: i64
}
";
        std::fs::write(&types_path, types_src).unwrap();

        let main_path = dir.join("main.mlk");
        let main_src = "\
module demo.main
import std.net.http
import demo.models.{SensorReading}

func readSensor() -> SensorReading throws(str)
    allow: []
{
    return SensorReading { temp: 42 }
}

func compute() -> i64
    allow: []
{
    let reading = readSensor() // café
    let tmp = 7
    ret
}

task main
    allow: [net]
{
    let res = http.
    let unk = zzUnknown.
    let emptyLine = 0
    
}
";
        std::fs::write(&main_path, main_src).unwrap();
        let main_uri = format!("file://{}", main_path.display());
        let doc = build_doc_state(&main_uri, main_src);

        // 1. Scoped dot completion on imported module qualifier `http.` without dumping user globals
        let http_line = main_src.lines().position(|l| l.contains("http.")).unwrap();
        let http_col = main_src.lines().nth(http_line).unwrap().find("http.").unwrap() + 5;
        let http_comp = handle_completion(&doc, http_line, http_col);
        assert!(http_comp.contains("httpGet"), "expected std.net.http completion: {http_comp}");
        assert!(
            !http_comp.contains("\"label\":\"readSensor\""),
            "http. must not dump unrelated file globals: {http_comp}"
        );

        let unk_line = main_src.lines().position(|l| l.contains("zzUnknown.")).unwrap();
        let unk_col = main_src.lines().nth(unk_line).unwrap().find("zzUnknown.").unwrap() + 10;
        let unk_comp = handle_completion(&doc, unk_line, unk_col);
        assert!(
            !unk_comp.contains("\"label\":\"readSensor\""),
            "unknown dot receiver must not dump globals: {unk_comp}"
        );

        // 2. prepareRename works cleanly with UTF-8 comments on the same line
        let ren_line = main_src.lines().position(|l| l.contains("// café")).unwrap();
        let ren_col = main_src.lines().nth(ren_line).unwrap().find("reading").unwrap() + 2;
        let prep_ren = handle_prepare_rename(&doc, ren_line, ren_col);
        assert!(
            prep_ren.contains("\"placeholder\":\"reading\""),
            "prepareRename failed on line with UTF-8 comment: {prep_ren}"
        );

        // 3. typeDefinition unwraps Result<SensorReading, str> across imported modules
        let td = handle_type_definition(&doc, ren_line, ren_col);
        assert!(
            td.contains("models.mlk"),
            "typeDefinition should jump to SensorReading in models.mlk: {td}"
        );

        // 4. Inline predictions on partial `ret` and empty line inside task
        let ret_line = main_src.lines().position(|l| l.trim() == "ret").unwrap();
        let pred_ret = handle_inline_prediction(&doc, ret_line, 7);
        assert!(
            pred_ret.contains("\"insertText\":\"urn \""),
            "expected suffix `urn ` prediction for partial `ret`: {pred_ret}"
        );
        let empty_task_line = main_src.lines().position(|l| l.contains("let emptyLine = 0")).unwrap() + 1;
        let pred_empty = handle_inline_prediction(&doc, empty_task_line, 4);
        assert!(
            pred_empty.contains("items"),
            "expected valid prediction payload on empty line: {pred_empty}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lsp_v074_clean_syntax_tojson_textbuf_and_if_expr() {
        let src = "\
module demo.syntax_v074
import hal.{console}

record Verdict {
    symbol: str
    approved: bool
    score: f64
}

func formatVerdict(sym: str, ok: bool) -> i64
    memory: heap
    allow: [console]
{
    let chosen = if strLen(sym) > 0 { sym } else { \"BTCUSD\" }
    let v = Verdict { symbol: chosen, approved: ok, score: 98.5 }
    let j = toJson(v)
    send j to console
    var tb = Text.new()
    tb.
    return 0
}
";
        let doc = build_doc_state("file:///tmp/syntax_v074.mlk", src);
        let diags = format_publish_diagnostics_enriched(&doc);
        let dot_line = src.lines().position(|l| l.trim() == "tb.").unwrap();
        let dot_col = src.lines().nth(dot_line).unwrap().find("tb.").unwrap() + 3;
        let comp = handle_completion(&doc, dot_line, dot_col);
        assert!(comp.contains("\"addBool\""), "missing TextBuf.addBool: {comp}");
        assert!(comp.contains("\"addF64\""), "missing TextBuf.addF64: {comp}");
        assert!(comp.contains("\"addJsonStr\""), "missing TextBuf.addJsonStr: {comp}");
        assert!(comp.contains("\"addLine\""), "missing TextBuf.addLine: {comp}");
        assert!(comp.contains("\"toStrOwned\""), "missing TextBuf.toStrOwned: {comp}");

        let hints = handle_inlay_hints(&doc);
        assert!(hints.contains(": Text"), "expected IfExpr Text inlay hint: {hints}");
        assert!(diags.contains("syntax_v074.mlk"), "unexpected diag payload: {diags}");
    }
}
