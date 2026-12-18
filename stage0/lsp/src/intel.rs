use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use mulk_ast::{
    Block, Diagnostic, EnumDecl, Expr, ExprKind, FuncDecl, Item, Module, ModuleDocs, RecordDecl,
    Severity, SourceFile, Span, Stmt, TaskDecl, TraitDecl, TypeExpr, first_summary_line,
    format_module,
};
use mulk_lexer::{Keyword, TokenKind, tokenize};
use mulk_parser::parse_tokens;

#[derive(Debug, Clone)]
pub struct DocState {
    pub uri: String,
    pub text: String,
    pub module: Module,
    pub module_docs: ModuleDocs,
    pub imported: Vec<(String, Module)>,
    pub imported_docs: Vec<ModuleDocs>,
    pub diags: Vec<Diagnostic>,
    pub workspace_root: String,
}

pub fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn span_to_range_json(s: Span) -> String {
    let l0 = s.line.saturating_sub(1);
    let c0 = s.col.saturating_sub(1);
    let c1 = c0 + s.len.max(1);
    format!(
        "{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}}",
        l0, c0, l0, c1
    )
}

fn format_dim(d: &mulk_ast::DimArg) -> String {
    match d {
        mulk_ast::DimArg::Const(n) => n.to_string(),
        mulk_ast::DimArg::Named(s) => s.clone(),
    }
}

fn format_type(t: &TypeExpr) -> String {
    let mut s = t.name.clone();
    if !t.generics.is_empty() {
        let gs: Vec<String> = t
            .generics
            .iter()
            .map(|g| match g {
                mulk_ast::TypeArg::Type(sub) => format_type(sub),
                mulk_ast::TypeArg::Dim(d) => format_dim(d),
                mulk_ast::TypeArg::Shape(ds) => format!(
                    "[{}]",
                    ds.iter().map(format_dim).collect::<Vec<_>>().join(", ")
                ),
            })
            .collect();
        s.push('<');
        s.push_str(&gs.join(", "));
        s.push('>');
    }
    if t.optional {
        s.push('?');
    }
    s
}

fn strip_generic_base(ty: &str) -> &str {
    ty.split('<').next().unwrap_or(ty).trim_end_matches('?').trim()
}

fn strip_prefix_generic<'a>(ty: &'a str, wrapper: &str) -> Option<&'a str> {
    let trimmed = ty.trim().trim_end_matches('?');
    let rest = trimmed.strip_prefix(wrapper)?.strip_prefix('<')?.strip_suffix('>')?;
    Some(rest.trim())
}

fn find_var_type_in_block(doc: &DocState, block: &Block, name: &str) -> Option<String> {
    for st in &block.stmts {
        match st {
            Stmt::Let { name: vname, ty, value, .. } if vname == name => {
                if let Some(t) = ty {
                    return Some(format_type(t));
                }
                return infer_expr_inlay(doc, value);
            }
            Stmt::For { var, body, .. } => {
                if var == name {
                    return Some("i64".to_string());
                }
                if let Some(t) = find_var_type_in_block(doc, body, name) {
                    return Some(t);
                }
            }
            Stmt::ForEach { var, iter, body, .. } => {
                if var == name {
                    if let Some(iter_ty) = infer_expr_inlay(doc, iter) {
                        if let Some(inner) = strip_prefix_generic(&iter_ty, "List")
                            .or_else(|| strip_prefix_generic(&iter_ty, "Set"))
                        {
                            return Some(inner.to_string());
                        }
                    }
                    return None;
                }
                if let Some(t) = find_var_type_in_block(doc, body, name) {
                    return Some(t);
                }
            }
            Stmt::If { then_block, else_block, .. } => {
                if let Some(t) = find_var_type_in_block(doc, then_block, name) {
                    return Some(t);
                }
                if let Some(eb) = else_block {
                    if let Some(t) = find_var_type_in_block(doc, eb, name) {
                        return Some(t);
                    }
                }
            }
            Stmt::IfLet { name: bind_name, expr, then_block, else_block, .. } => {
                if bind_name == name {
                    if let Some(et) = infer_expr_inlay(doc, expr) {
                        if let Some(inner) = strip_prefix_generic(&et, "Option")
                            .or_else(|| {
                                strip_prefix_generic(&et, "Result")
                                    .and_then(|s| s.split(',').next())
                            })
                            .or_else(|| et.strip_suffix('?'))
                        {
                            return Some(inner.trim().to_string());
                        }
                    }
                }
                if let Some(t) = find_var_type_in_block(doc, then_block, name) {
                    return Some(t);
                }
                if let Some(eb) = else_block {
                    if let Some(t) = find_var_type_in_block(doc, eb, name) {
                        return Some(t);
                    }
                }
            }
            Stmt::While { body, .. }
            | Stmt::Structured { body, .. }
            | Stmt::Cleanup { body, .. }
            | Stmt::Block(body) => {
                if let Some(t) = find_var_type_in_block(doc, body, name) {
                    return Some(t);
                }
            }
            _ => {}
        }
    }
    None
}

fn collect_vars_in_block_until(
    doc: &DocState,
    block: &Block,
    max_line1: usize,
    out: &mut Vec<(String, Option<String>, bool)>,
) {
    for st in &block.stmts {
        match st {
            Stmt::Let { name, ty, value, is_secret, span, .. } => {
                if span.line <= max_line1 {
                    let inferred = ty.as_ref().map(format_type).or_else(|| infer_expr_inlay(doc, value));
                    out.push((name.clone(), inferred, *is_secret));
                }
            }
            Stmt::For { var, body, span, .. } => {
                if span.line <= max_line1 {
                    out.push((var.clone(), Some("i64".to_string()), false));
                    collect_vars_in_block_until(doc, body, max_line1, out);
                }
            }
            Stmt::ForEach { var, body, span, .. } => {
                if span.line <= max_line1 {
                    out.push((var.clone(), None, false));
                    collect_vars_in_block_until(doc, body, max_line1, out);
                }
            }
            Stmt::If { then_block, else_block, .. } => {
                collect_vars_in_block_until(doc, then_block, max_line1, out);
                if let Some(eb) = else_block {
                    collect_vars_in_block_until(doc, eb, max_line1, out);
                }
            }
            Stmt::IfLet { name, then_block, else_block, span, .. } => {
                if span.line <= max_line1 {
                    out.push((name.clone(), None, false));
                }
                collect_vars_in_block_until(doc, then_block, max_line1, out);
                if let Some(eb) = else_block {
                    collect_vars_in_block_until(doc, eb, max_line1, out);
                }
            }
            Stmt::While { body, .. }
            | Stmt::Structured { body, .. }
            | Stmt::Cleanup { body, .. }
            | Stmt::Block(body) => collect_vars_in_block_until(doc, body, max_line1, out),
            _ => {}
        }
    }
}

fn find_enclosing_item_range(module: &Module, line1: usize) -> Option<(usize, usize)> {
    let mut starts: Vec<(usize, &Item)> = module
        .items
        .iter()
        .map(|it| {
            let l = match it {
                Item::Func(f) => f.span.line,
                Item::Task(t) => t.span.line,
                Item::Record(r) => r.span.line,
                Item::Enum(e) => e.span.line,
                Item::Trait(tr) => tr.span.line,
                Item::Impl(im) => im.span.line,
                Item::Test(t) => t.span.line,
                Item::Route(rt) => rt.span.line,
            };
            (l, it)
        })
        .collect();
    starts.sort_by_key(|(l, _)| *l);
    for idx in 0..starts.len() {
        let s = starts[idx].0;
        let e = starts.get(idx + 1).map(|(nl, _)| nl.saturating_sub(1)).unwrap_or(usize::MAX);
        if line1 >= s && line1 <= e {
            return Some((s, e));
        }
    }
    None
}

fn collect_local_vars_in_scope(doc: &DocState, line0: usize) -> Vec<(String, Option<String>, bool)> {
    let line1 = line0 + 1;
    let mut out = Vec::new();
    let enclosing = find_enclosing_item_range(&doc.module, line1);
    for item in &doc.module.items {
        let (item_start, body_opt, params_opt) = match item {
            Item::Func(f) => (f.span.line, Some(&f.body), Some(&f.params[..])),
            Item::Task(t) => (t.span.line, Some(&t.body), Some(&t.params[..])),
            Item::Test(t) => (t.span.line, Some(&t.body), None),
            Item::Route(rt) => (rt.span.line, Some(&rt.body), None),
            Item::Impl(im) => {
                for m in &im.methods {
                    if line1 >= m.span.line {
                        for p in &m.params {
                            out.push((p.name.clone(), Some(format_type(&p.ty)), p.is_secret));
                        }
                        collect_vars_in_block_until(doc, &m.body, line1, &mut out);
                    }
                }
                continue;
            }
            _ => continue,
        };
        if let Some((s, e)) = enclosing {
            if item_start < s || item_start > e {
                continue;
            }
        }
        if let Some(ps) = params_opt {
            for p in ps {
                out.push((p.name.clone(), Some(format_type(&p.ty)), p.is_secret));
            }
        }
        if let Some(body) = body_opt {
            collect_vars_in_block_until(doc, body, line1, &mut out);
        }
    }
    out
}

fn should_skip_workspace_dir(name: &str) -> bool {
    matches!(
        name,
        "stage0" | "target" | ".mulk-cache" | "node_modules" | ".git" | "dist" | "experiments"
    )
}

fn walk_mlk_files_rec(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 6 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut subs = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(nm) = p.file_name().and_then(|s| s.to_str()) {
                if !should_skip_workspace_dir(nm) {
                    subs.push(p);
                }
            }
        } else if p.extension().and_then(|s| s.to_str()) == Some("mlk") {
            out.push(p);
        }
    }
    subs.sort();
    for s in subs {
        walk_mlk_files_rec(&s, depth + 1, out);
    }
}

/// Discovers `.mlk` module paths relative to `ws_root` as `(dot_module_path, file_path)`.
pub fn discover_workspace_modules(ws_root: &str) -> Vec<(String, PathBuf)> {
    let root = Path::new(ws_root);
    if !root.is_dir() {
        return Vec::new();
    }
    let mut files = Vec::new();
    walk_mlk_files_rec(root, 0, &mut files);
    files.sort();
    let mut mods = Vec::new();
    for f in files {
        if let Ok(rel) = f.strip_prefix(root) {
            let dot = rel
                .with_extension("")
                .iter()
                .filter_map(|s| s.to_str())
                .collect::<Vec<_>>()
                .join(".");
            if !dot.is_empty() {
                mods.push((dot, f));
            }
        }
    }
    mods
}

fn resolve_receiver_type(doc: &DocState, name: &str) -> Option<String> {
    for item in &doc.module.items {
        match item {
            Item::Func(f) => {
                for p in &f.params {
                    if p.name == name {
                        return Some(format_type(&p.ty));
                    }
                }
                if let Some(t) = find_var_type_in_block(doc, &f.body, name) {
                    return Some(t);
                }
            }
            Item::Task(t) => {
                for p in &t.params {
                    if p.name == name {
                        return Some(format_type(&p.ty));
                    }
                }
                if let Some(ty) = find_var_type_in_block(doc, &t.body, name) {
                    return Some(ty);
                }
            }
            Item::Test(t) => {
                if let Some(ty) = find_var_type_in_block(doc, &t.body, name) {
                    return Some(ty);
                }
            }
            Item::Route(rt) => {
                if let Some(ty) = find_var_type_in_block(doc, &rt.body, name) {
                    return Some(ty);
                }
            }
            Item::Impl(im) => {
                if name == "self" {
                    return Some(format_type(&im.target));
                }
                for m in &im.methods {
                    for p in &m.params {
                        if p.name == name {
                            return Some(format_type(&p.ty));
                        }
                    }
                    if let Some(ty) = find_var_type_in_block(doc, &m.body, name) {
                        return Some(ty);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn resolve_receiver_type_at(doc: &DocState, name: &str, line0: usize) -> Option<String> {
    let line1 = line0 + 1;
    if let Some((s, e)) = find_enclosing_item_range(&doc.module, line1) {
        for item in &doc.module.items {
            let item_line = match item {
                Item::Func(f) => f.span.line,
                Item::Task(t) => t.span.line,
                Item::Test(t) => t.span.line,
                Item::Route(rt) => rt.span.line,
                Item::Impl(im) => im.span.line,
                _ => 0,
            };
            if item_line < s || item_line > e {
                continue;
            }
            match item {
                Item::Func(f) => {
                    for p in &f.params {
                        if p.name == name {
                            return Some(format_type(&p.ty));
                        }
                    }
                    if let Some(t) = find_var_type_in_block(doc, &f.body, name) {
                        return Some(t);
                    }
                }
                Item::Task(t) => {
                    for p in &t.params {
                        if p.name == name {
                            return Some(format_type(&p.ty));
                        }
                    }
                    if let Some(ty) = find_var_type_in_block(doc, &t.body, name) {
                        return Some(ty);
                    }
                }
                Item::Test(t) => {
                    if let Some(ty) = find_var_type_in_block(doc, &t.body, name) {
                        return Some(ty);
                    }
                }
                Item::Route(rt) => {
                    if let Some(ty) = find_var_type_in_block(doc, &rt.body, name) {
                        return Some(ty);
                    }
                }
                Item::Impl(im) => {
                    if name == "self" {
                        return Some(format_type(&im.target));
                    }
                    for m in &im.methods {
                        if m.span.line <= line1 {
                            for p in &m.params {
                                if p.name == name {
                                    return Some(format_type(&p.ty));
                                }
                            }
                            if let Some(ty) = find_var_type_in_block(doc, &m.body, name) {
                                return Some(ty);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    resolve_receiver_type(doc, name)
}

fn line_at_index(text: &str, line0: usize) -> Option<&str> {
    text.split('\n').nth(line0).map(|l| l.trim_end_matches('\r'))
}

fn line_prefix(text: &str, line0: usize, char0: usize) -> String {
    let Some(line_str) = line_at_index(text, line0) else {
        return String::new();
    };
    line_str.chars().take(char0).collect()
}

pub fn word_span_at_position(text: &str, line0: usize, char0: usize) -> Option<(String, usize, usize)> {
    let line_str = line_at_index(text, line0)?;
    let chars: Vec<char> = line_str.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let mut idx = char0.min(chars.len().saturating_sub(1));
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '@';
    if !is_word(chars[idx]) && idx > 0 && is_word(chars[idx - 1]) {
        idx -= 1;
    }
    if !is_word(chars[idx]) {
        return None;
    }
    let mut start = idx;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    let mut end = idx + 1;
    while end < chars.len() && is_word(chars[end]) {
        end += 1;
    }
    Some((chars[start..end].iter().collect(), start, end))
}

pub fn word_at_position(text: &str, line0: usize, char0: usize) -> String {
    word_span_at_position(text, line0, char0)
        .map(|(w, _, _)| w)
        .unwrap_or_default()
}

struct CompItem<'a> {
    label: &'a str,
    kind: u8, // 3=Function, 6=Variable, 7=Class/Record, 14=Keyword, 15=Snippet, 22=Struct, 25=TypeParam/Unit
    detail: &'a str,
    doc: &'a str,
    insert: Option<&'a str>,
    is_snippet: bool,
}

fn push_comp_json(
    out: &mut Vec<String>,
    label: &str,
    kind: u8,
    detail: &str,
    doc: &str,
    insert: Option<&str>,
    is_snippet: bool,
) {
    let ins_fmt = if is_snippet { 2 } else { 1 };
    let ins_text = insert.unwrap_or(label);
    let rank = match kind {
        5 | 6 | 20 => "00",
        2 | 7 | 8 | 9 | 11 | 12 | 13 => "01",
        3 | 22 | 25 => "02",
        15 => "04",
        14 => "09",
        _ => "05",
    };
    let sort_text = format!("{}_{}", rank, label);
    out.push(format!(
        "{{\"label\":\"{}\",\"kind\":{},\"sortText\":\"{}\",\"detail\":\"{}\",\"documentation\":{{\"kind\":\"markdown\",\"value\":\"{}\"}},\"insertText\":\"{}\",\"insertTextFormat\":{}}}",
        json_escape(label),
        kind,
        json_escape(&sort_text),
        json_escape(detail),
        json_escape(doc),
        json_escape(ins_text),
        ins_fmt
    ));
}

pub fn handle_completion(doc: &DocState, line0: usize, char0: usize) -> String {
    let prefix = line_prefix(&doc.text, line0, char0);
    let trimmed = prefix.trim_start();
    let mut items = Vec::new();

    // 0. `@` Attribute completion
    if let Some(at_tail) = trimmed.rsplit('@').next() {
        if trimmed.ends_with('@') || (!at_tail.contains(' ') && trimmed.contains('@')) {
            let attrs = [
                ("key", "Primary key column in `table record` (`@key id: Muid<T>`)"),
                ("unique", "Unique SQL index constraint (`@unique code: Text`)"),
                ("index", "Secondary / composite / HNSW index (`@index` or `@index(col1, col2)`)"),
                ("foreign", "Referential foreign key (`@foreign(Customer.id, onDelete: .restrict)`)"),
                ("tenantScoped", "Enforce compile-time multi-tenant isolation `[E0602]` (`@tenantScoped(\"orgId\")`)"),
                ("primaryKey", "Composite table primary key (`@primaryKey(orgId, seqId)`)"),
                ("encrypted", "AEAD column encryption + `[E0510]` secret tainting (`@encrypted(.aead)`)"),
                ("version", "Optimistic concurrency revision column (`@version rev: u64 = 1`)"),
                ("outbox", "Edge-to-Cloud local WAL outbox table generation (`@outbox`)"),
                ("systemAdmin", "Exempt cross-tenant query from `[E0602]` `@tenantScoped` requirement"),
                ("idempotent", "Safe retry & 0-RTT QUIC route opt-in (`[E0702]`)"),
                ("receipt", "Cryptographic SCITT route receipt trail (`@receipt(.scitt)`)"),
                ("abi", "Stable C ABI symbol visibility export (`@abi(stable)`)"),
                ("wcet", "Hard real-time FFI execution bound on C header imports (`@wcet(ns: 1000) import c ...`)"),
                ("mmio", "Volatile memory-mapped I/O field or bare-metal peripheral symbol (`@mmio`)"),
                ("wire", "Packed fixed wire endianness (`@wire(endian: .little)`)"),
                ("aligned", "Cache-line struct alignment (`@aligned(64)`)"),
            ];
            let ins_prefix = if trimmed.ends_with('@') { "" } else { "@" };
            for (name, doc_s) in attrs {
                let lbl = format!("@{}", name);
                let ins = if ins_prefix.is_empty() { name.to_string() } else { lbl.clone() };
                push_comp_json(&mut items, &lbl, 12, "Mulk Attribute", doc_s, Some(&ins), false);
            }
            return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
        }
    }

    // 1. `import ...` completion
    if trimmed.starts_with("import ") && !trimmed.contains("import c") {
        let std_mods = [
            ("std.core.str", "Zero-heap UTF-8 string utilities (`strEq`, `strLen`, `strContains`, `strStartsWith`, `parseI64`)"),
            ("std.core.env", "Zero-heap .env loader & env getters (`loadDotEnv`, `envString`, `envInt`)"),
            ("std.crypto", "Constant-time `ctSelectU64`, RFC 8439 ChaCha20-Poly1305 AEAD, SHA-256, HMAC-SHA256 & X25519 ECDH"),
            ("std.crypto.aead", "Authenticated encryption telemetry sealers"),
            ("std.crypto.pq", "Constant-time zero-heap NIST FIPS 202 (SHA3/SHAKE), FIPS 203 ML-KEM-768 & FIPS 204 ML-DSA-65"),
            ("std.id", "Post-Quantum MUID-256 PQ & MUID-128s UUIDv7 (`muidNew`, `muidNewFor`, `muidFrom`, `muidMask`)"),
            ("std.math", "Deterministic scalar math & trigonometry (`abs`, `min`, `max`, `clamp`, `sqrt`, `pow`, `sin`, `cos`)"),
            ("std.time.clock", "Monotonic nanosecond & Unix millisecond clocks (`monotonicNs`, `unixMs`)"),
            ("std.fs.file", "Zero-heap scoped file & directory I/O (`readFileStr`, `writeFileStr`, `fsMkdirAll`, `fsRename`, `fsListDir`)"),
            ("std.os.os", "POSIX process, CLI args, cwd, hostname, pid, platform/arch & exec (`osArgsCount`, `osArg`, `osCwd`, `osHostname`)"),
            ("std.fmt.text", "Zero-heap JSON/JSONC/NDJSON, TOML v1.0, YAML 1.2, CSV/TSV, XML & INI parsers"),
            ("std.fmt.markdown", "Zero-heap GitHub-Flavored Markdown parser, heading/snippet extractor & XSS-safe HTML5 preview renderer"),
            ("std.fmt.bin", "Zero-heap MessagePack, CBOR, Protobuf wire & MZCF zero-copy frames"),
            ("std.fmt.columnar", "HuggingFace Safetensors F32 weights & Apache Arrow IPC columnar streams"),
            ("mulk.db", "Compile-time ORM (`dbAutoMigrate`, `dbInsertRecord`, `sql`, `libsqlite3`, PG Wire v3, Arrow, C11 pool)"),
            ("std.db.vector", "Zero-heap VectorDB (up to 4096D HNSW ANN, Cosine/L2/Dot, Int8 quant, MVEC2 snapshots)"),
            ("std.data.mongo", "Zero-heap MongoDB live TCP/TLS `OP_MSG` + BSON driver (`mongoConnect`, `mongoInsertOne`, `mongoFindOne`)"),
            ("std.data.dynamo", "Zero-heap DynamoDB-compatible PK/SK partition store, conditional puts & SigV4 helper (`dynamoOpen`, `dynamoPutIfAbsent`)"),
            ("mulk.web", "7-layer zero-heap HTTP engine (`route`, RFC 6455 WS, SSE, durable steps, virtual actors, OpenAPI 3.1, MOQT)"),
            ("std.net.reactor", "OS-adaptive non-blocking kqueue / io_uring / epoll event reactor"),
            ("std.net.websearch", "Zero-heap HTTP/1.1 + libcurl HTTPS web fetch, HTML/link parser & Okapi BM25 search index"),
            ("std.data.redis", "Redis / Valkey RESP3 client (`redisConnect`, `redisSet`, `redisGet`, `redisIncr`)"),
            ("std.data.sqlite", "Embedded persistent SQLite3 engine (`sqliteOpen`, `sqliteExec`, `sqliteInsert`)"),
            ("std.data.postgres", "PostgreSQL Wire v3 transactional client (`pgConnect`, `pgInsertLedger`)"),
            ("std.data.bullmq", "BullMQ distributed queue backed by Redis/Valkey (`queueOpen`, `queueAdd`)"),
            ("std.data.drivers", "Enterprise Arrow ADBC, Kafka, RESP3, MQTT5 & PG3 wire framing"),
            ("std.net.http", "HTTP/1.1 & TLS 1.3-default client (`httpGet`, `httpPost`, `httpRequest`, `httpLastStatus`) + HTTP/3 primitives"),
            ("std.net.socket", "POSIX TCP & TLS 1.3-default sockets (OpenSSL & SecureTransport + strict `ca_file` pinning)"),
            ("std.net.auth", "Zero-trust OIDC/JWT HS256 & asymmetric JWKS RS256/ES256 verification (`verifyOidcFromJwksUrl`)"),
            ("std.net.otel", "Vendor-neutral OpenTelemetry OTLP/HTTP traces & metrics (`otelExportSpan`, `otelExportMetrics`)"),
            ("std.net.agent", "AI Agent structured tool-loop dispatch (`dispatchAgentTool`)"),
            ("std.net.quic", "Encrypted telemetry & non-blocking POSIX UDP/QUIC loopback transport"),
            ("std.robot.bus", "Zero-heap CAN actuator bus dispatch"),
            ("std.robot.fieldbus", "SocketCAN-FD 64-byte BRS + EtherCAT PDO cyclic frames"),
            ("std.robot.realtime", "Deterministic OS real-time scheduling (`lockMemory`, `setFifoPriority`, `pinCpu`)"),
            ("std.robot.supervisor", "Fault-isolated POSIX worker supervision (`superviseIsolatedWorker`, `decideSupervisorAction`)"),
            ("std.sync", "Lock-free C11 atomic SPSC wait-free ring buffer (`ringOpen`, `ringPush`, `ringPop`, `ringClose`)"),
            ("std.tensor", "Compile-time shape-verified Tensor<[R, C], f16> & BF16/INT8/INT4 quantized kernels"),
            ("std.units", "6D SI dimensional physics types (`Meters`, `Radians`, `NewtonMeters`, `NmPerRad`)"),
            ("mulk.schema", "Zero-GC JSON/Form/Env/@wire boundary validator & OpenAPI 3.1 generator"),
            ("hal", "Hardware & OS capabilities (`console`, `db`, `clock`, `fs`, `env`, `net`, `canBus`, `npu0`, `radio`)"),
        ];
        if trimmed.contains('{') && !trimmed.contains('}') {
            let after_import = trimmed.strip_prefix("import ").unwrap_or("").trim();
            if let Some(mod_part) = after_import.split('{').next() {
                let mod_path = mod_part.trim().trim_end_matches('.');
                if mod_path == "hal" {
                    for (c, d) in [
                        ("console", "Console / terminal stdout capability"),
                        ("db", "Database relational ORM capability"),
                        ("clock", "Monotonic & wall-clock timing capability"),
                        ("fs", "Local filesystem read/write capability"),
                        ("env", "OS environment / `.env` access capability"),
                        ("net", "Networking / sockets / HTTP/3 capability"),
                        ("canBus", "SocketCAN / CAN-FD actuator bus capability"),
                        ("npu0", "Primary Edge NPU capability"),
                        ("ffi", "C header FFI interop capability"),
                        ("radio", "Telemetry radio transmission capability"),
                    ] {
                        push_comp_json(&mut items, c, 12, "HAL Capability", d, None, false);
                    }
                    return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
                }
                for (dot_m, fpath) in discover_workspace_modules(&doc.workspace_root) {
                    if dot_m == mod_path {
                        if let Ok(src) = fs::read_to_string(&fpath) {
                            let sf = SourceFile::new(0, fpath.to_string_lossy().as_ref(), &src);
                            let lex = tokenize(&sf);
                            let parsed = parse_tokens(&lex.tokens);
                            let mdocs = mulk_ast::extract_module_docs(&src, &parsed.module);
                            for (i_idx, item) in parsed.module.items.iter().enumerate() {
                                let sum = mdocs
                                    .doc_for_item(&parsed.module, i_idx)
                                    .map(first_summary_line)
                                    .unwrap_or_default();
                                match item {
                                    Item::Func(f) => {
                                        let ps: Vec<String> = f.params.iter().map(|p| format!("{}: {}", p.name, format_type(&p.ty))).collect();
                                        let ret = f.return_type.as_ref().map(format_type).unwrap_or_else(|| "void".to_string());
                                        push_comp_json(&mut items, &f.name, 3, &format!("func {}({}) -> {}", f.name, ps.join(", "), ret), &sum, None, false);
                                    }
                                    Item::Record(r) => push_comp_json(&mut items, &r.name, 7, "record", &sum, None, false),
                                    Item::Enum(e) => push_comp_json(&mut items, &e.name, 13, "enum", &sum, None, false),
                                    Item::Trait(tr) => push_comp_json(&mut items, &tr.name, 8, "trait", &sum, None, false),
                                    _ => {}
                                }
                            }
                        }
                    }
                }
                for (idx, (_, imp_mod)) in doc.imported.iter().enumerate() {
                    let imp_name = imp_mod.path.as_ref().map(|p| p.path.join(".")).unwrap_or_default();
                    if imp_name == mod_path || imp_name.ends_with(mod_path) {
                        let empty = ModuleDocs::default();
                        let imp_docs = doc.imported_docs.get(idx).unwrap_or(&empty);
                        for (i_idx, item) in imp_mod.items.iter().enumerate() {
                            let sum = imp_docs.doc_for_item(imp_mod, i_idx).map(first_summary_line).unwrap_or_default();
                            match item {
                                Item::Func(f) => {
                                    let ps: Vec<String> = f.params.iter().map(|p| format!("{}: {}", p.name, format_type(&p.ty))).collect();
                                    let ret = f.return_type.as_ref().map(format_type).unwrap_or_else(|| "void".to_string());
                                    push_comp_json(&mut items, &f.name, 3, &format!("func {}({}) -> {}", f.name, ps.join(", "), ret), &sum, None, false);
                                }
                                Item::Record(r) => push_comp_json(&mut items, &r.name, 7, "record", &sum, None, false),
                                Item::Enum(e) => push_comp_json(&mut items, &e.name, 13, "enum", &sum, None, false),
                                Item::Trait(tr) => push_comp_json(&mut items, &tr.name, 8, "trait", &sum, None, false),
                                _ => {}
                            }
                        }
                    }
                }
                if !items.is_empty() {
                    return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
                }
            }
        }
        for (dot_m, fpath) in discover_workspace_modules(&doc.workspace_root) {
            push_comp_json(
                &mut items,
                &dot_m,
                9,
                "Project module",
                &format!("Workspace `.mlk` module (`{}`)", fpath.file_name().and_then(|s| s.to_str()).unwrap_or("")),
                Some(&dot_m),
                false,
            );
        }
        for (m, d) in std_mods {
            push_comp_json(&mut items, m, 9, "Mulk stdlib module", d, Some(m), false);
        }
        return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
    }

    // 1b. Record literal field completion (`RecordName { | }`)
    if !trimmed.starts_with("func ") && !trimmed.starts_with("task ") && !trimmed.starts_with("record ") && !trimmed.starts_with("enum ") {
        if let Some((rec_name, used_fields)) = detect_enclosing_record_literal(&doc.text, line0, char0) {
            for item in doc.module.items.iter().chain(doc.imported.iter().flat_map(|(_, m)| m.items.iter())) {
                if let Item::Record(r) = item {
                    if r.name == rec_name {
                        for f in &r.fields {
                            if !used_fields.contains(&f.name) {
                                let ty_s = format_type(&f.ty);
                                let ins = format!("{}: ${{1:{}}}", f.name, ty_s);
                                push_comp_json(
                                    &mut items,
                                    &f.name,
                                    5,
                                    &format!("{}.{}: {}", r.name, f.name, ty_s),
                                    &format!("Field of `{}` (`{}`)", r.name, ty_s),
                                    Some(&ins),
                                    true,
                                );
                            }
                        }
                        if !items.is_empty() {
                            return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
                        }
                    }
                }
            }
        }
    }

    // 2. Capabilities inside `allow: [...]` or `hal.{...}`
    if (trimmed.contains("allow:") && !trimmed.contains(']'))
        || trimmed.contains("hal.{")
    {
        let caps = [
            ("console", "Console / terminal stdout output capability"),
            ("db", "Database relational ORM capability (`mulk.db`, or narrow via `db.only(tables: [...])`)"),
            ("clock", "Monotonic & wall-clock timing + MUID-256 entropy timestamp capability"),
            ("fs", "Local filesystem read/write capability"),
            ("files", "Project file access capability"),
            ("env", "OS environment / `.env` configuration access capability"),
            ("net", "Networking / sockets / Redis / Postgres / HTTP/3 capability"),
            ("canBus", "Deterministic SocketCAN / CAN-FD actuator bus capability"),
            ("npu0", "Primary Edge NPU hardware accelerator capability"),
            ("npu1", "Secondary Edge NPU hardware accelerator capability"),
            ("gpu0", "GPU PTX / SPIR-V compute capability"),
            ("ffi", "C header FFI interop capability (`import c \"...\"`, requires `@wcet` inside `every:` tasks)"),
            ("radio", "Telemetry radio / wireless transmission capability"),
        ];
        for (c, d) in caps {
            push_comp_json(&mut items, c, 12, "HAL Capability", d, None, false);
        }
        return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
    }

    // 2b. `memory:` policy completion
    if trimmed.starts_with("memory:") {
        for (pol, doc_s) in [
            ("noHeap", "Deterministic stack/arena allocation only (`[E0401]` rejects `Own`/`List`/`Map`/`Set`/`Lock`)"),
            ("arena", "Request-scoped bump arena reclaimed automatically at request/task end"),
            ("heap", "Dynamic heap mode enabling `Own<T>`, `List<T>`, `Map<K, V>`, `Set<T>`, `TextBuf`, `Lock<T>`, `ReadWrite<T>`"),
        ] {
            push_comp_json(&mut items, pol, 12, "Mulk Memory Mode", doc_s, None, false);
        }
        return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
    }

    // 3. Dot-triggered completion (unit literals, namespaces, imported module qualifiers, receiver-typed methods, AST record fields)
    let dot_ctx: Option<(&str, &str)> = prefix.strip_suffix('.').map(|b| (b, "")).or_else(|| {
        let (before, after) = prefix.rsplit_once('.')?;
        if !after.is_empty() && after.chars().all(|c| c.is_alphanumeric() || c == '_') {
            let has_prev = before
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
            let prev_digits_only = before
                .chars()
                .rev()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .all(|c| c.is_ascii_digit() || c == '_');
            if has_prev && !prev_digits_only {
                return Some((before, after));
            }
        }
        None
    });
    if let Some((before_dot, partial_after_dot)) = dot_ctx {
        let tok: String = before_dot
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        let matches_partial = |cand: &str| {
            partial_after_dot.is_empty()
                || cand
                    .to_ascii_lowercase()
                    .starts_with(&partial_after_dot.to_ascii_lowercase())
        };
        if !tok.is_empty() && tok.chars().all(|c| c.is_ascii_digit() || c == '_') {
            let units = [
                ("us", "Microseconds (`every: 500.us`)"),
                ("ms", "Milliseconds (`every: 1.ms`)"),
                ("ns", "Nanoseconds (`Duration`)"),
                ("s", "Seconds (`Seconds`)"),
                ("m", "Meters (`Meters`)"),
                ("km", "Kilometers (`Meters`)"),
                ("mps", "Meters per second (`MetersPerSec`)"),
                ("rad", "Radians (`Radians`)"),
                ("Nm", "Newton-meters torque (`NewtonMeters`)"),
                ("NmPerRad", "Rotational stiffness (`Nm/rad`)"),
                ("kg", "Kilograms (`Kilograms`)"),
                ("Hz", "Hertz frequency (`Hertz`)"),
                ("kHz", "Kilohertz frequency (`Hertz`)"),
                ("MHz", "Megahertz frequency (`Hertz`)"),
                ("degC", "Affine Celsius temperature (`TempC` °C)"),
                ("degF", "Affine Fahrenheit temperature (`TempF` °F)"),
                ("DeltaC", "Relative Celsius temperature delta (`DeltaC` Δ°C)"),
                ("K", "Absolute Kelvin temperature (`Kelvin` K)"),
            ];
            for (u, d) in units {
                push_comp_json(&mut items, u, 11, "Unit Suffix", d, None, false);
            }
            return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
        }

        // Constructor namespaces (`Own.`, `List.`, `Map.`, `Set.`, `Text.`, `Bytes.`, `Lock.`, `ReadWrite.`, `Atomic.`, `Option.`, `Result.`)
        match tok.as_str() {
            "Own" => {
                push_comp_json(&mut items, "new", 3, "Own.new(val: T) -> Own<T>", "Heap-allocate owned child pointer (free inside `always { ... }`)", Some("new(${1:val})"), true);
                push_comp_json(&mut items, "free", 3, "Own.free(ptr: Own<T>)", "Explicitly release owned heap pointer (`E0301` guards UAF/double-free)", Some("free(${1:ptr})"), true);
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            "List" => {
                push_comp_json(&mut items, "new", 3, "List.new() -> List<T>", "Create dynamic growable vector (`memory: heap`)", Some("new()"), true);
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            "Map" => {
                push_comp_json(&mut items, "new", 3, "Map.new() -> Map<K, V>", "Create dynamic hash map (`memory: heap`)", Some("new()"), true);
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            "Set" => {
                push_comp_json(&mut items, "new", 3, "Set.new() -> Set<T>", "Create dynamic deduplicated set (`memory: heap`)", Some("new()"), true);
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            "Text" => {
                push_comp_json(&mut items, "new", 3, "Text.new() -> TextBuf", "Create mutable UTF-8 string builder (`memory: heap`)", Some("new()"), true);
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            "Bytes" => {
                push_comp_json(&mut items, "new", 3, "Bytes.new() -> Bytes", "Create mutable byte buffer (`addByte` validates `0..255`)", Some("new()"), true);
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            "Lock" => {
                push_comp_json(&mut items, "new", 3, "Lock.new(val: T) -> Lock<T>", "Create mutex-guarded shared value (allowed in `parallel`, rejected in `realtime`)", Some("new(${1:val})"), true);
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            "ReadWrite" => {
                push_comp_json(&mut items, "new", 3, "ReadWrite.new(val: T) -> ReadWrite<T>", "Create multi-reader / single-writer lock (`withRead` / `withWrite`)", Some("new(${1:val})"), true);
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            "Atomic" => {
                push_comp_json(&mut items, "new", 3, "Atomic.new(val: T) -> Atomic<T>", "Create lock-free C11 atomic cell (safe in `noHeap` & `realtime`)", Some("new(${1:0})"), true);
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            _ => {}
        }

        // Imported module qualifier completion (`http.` after `import std.net.http`)
        if !tok.is_empty() {
            let mut mod_items = Vec::new();
            for (idx, (_, imp_mod)) in doc.imported.iter().enumerate() {
                let imp_name = imp_mod.path.as_ref().map(|p| p.path.join(".")).unwrap_or_default();
                let leaf = imp_name.rsplit('.').next().unwrap_or("");
                if !imp_name.is_empty() && (leaf == tok || imp_name == tok) {
                    let empty = ModuleDocs::default();
                    let imp_docs = doc.imported_docs.get(idx).unwrap_or(&empty);
                    for (i_idx, item) in imp_mod.items.iter().enumerate() {
                        let sum = imp_docs.doc_for_item(imp_mod, i_idx).map(first_summary_line).unwrap_or_default();
                        match item {
                            Item::Func(f) if matches_partial(&f.name) => {
                                let ps: Vec<String> = f.params.iter().map(|p| format!("{}: {}", p.name, format_type(&p.ty))).collect();
                                let ret = f.return_type.as_ref().map(format_type).unwrap_or_else(|| "void".to_string());
                                push_comp_json(&mut mod_items, &f.name, 3, &format!("func {}({}) -> {}", f.name, ps.join(", "), ret), &sum, None, false);
                            }
                            Item::Record(r) if matches_partial(&r.name) => push_comp_json(&mut mod_items, &r.name, 7, "record", &sum, None, false),
                            Item::Enum(e) if matches_partial(&e.name) => push_comp_json(&mut mod_items, &e.name, 13, "enum", &sum, None, false),
                            Item::Trait(tr) if matches_partial(&tr.name) => push_comp_json(&mut mod_items, &tr.name, 8, "trait", &sum, None, false),
                            _ => {}
                        }
                    }
                }
            }
            if !mod_items.is_empty() {
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", mod_items.join(","));
            }
        }

        // Enum variant completion (`EnumName.`)
        if let Some(variants) = collect_enum_variants(doc, &tok) {
            for (vname, arity) in variants {
                let (sig, ins, is_snip) = if arity == 0 {
                    (format!("{}.{}", tok, vname), None, false)
                } else {
                    let phs: Vec<String> = (1..=arity).map(|i| format!("${{{}:v{}}}", i, i)).collect();
                    (
                        format!("{}.{}({} args)", tok, vname, arity),
                        Some(format!("{}({})", vname, phs.join(", "))),
                        true,
                    )
                };
                push_comp_json(&mut items, &vname, 20, &sig, "Enum variant", ins.as_deref(), is_snip);
            }
            return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
        }

        // Receiver-type-aware method & field suggestions
        let recv_ty = resolve_receiver_type_at(doc, &tok, line0);
        let base_ty = recv_ty.as_deref().map(strip_generic_base).unwrap_or("");
        let inner_own = recv_ty
            .as_deref()
            .and_then(|t| strip_prefix_generic(t, "Own"))
            .unwrap_or("");

        if tok == "db" {
            for (meth, sig, doc_s, ins) in [
                ("only", "db.only(tables: [\"...\"])", "Least-privilege table capability whitelist `[E0603]`", "only(tables: [\"${1:orders}\"])"),
                ("readOnly", "db.readOnly(tables: [\"...\"])", "Read-only table capability whitelist `[E0603]`", "readOnly(tables: [\"${1:orders}\"])"),
                ("scoped", "db.scoped(to: orgId)", "Attach multi-tenant `@tenantScoped` filter `[E0602]`", "scoped(to: ${1:org})"),
                ("from", "db.from(TableRecord)", "Begin typed query builder against `table record`", "from(${1:Orders})"),
            ] {
                push_comp_json(&mut items, meth, 2, sig, doc_s, Some(ins), true);
            }
            return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
        }

        if let Some(ty) = recv_ty.as_deref() {
            if base_ty == "List" {
                for (meth, sig, doc_s, ins) in [
                    ("push", "push(item: T)", "Append element to `List<T>`", "push(${1:item})"),
                    ("get", "get(idx: i64) -> T", "Bounds-checked element read (traps out of range)", "get(${1:0})"),
                    ("set", "set(idx: i64, val: T)", "Bounds-checked element update", "set(${1:0}, ${2:val})"),
                    ("remove", "remove(idx: i64) -> T", "Remove element at index", "remove(${1:0})"),
                    ("len", "len() -> i64", "Number of elements in list", "len()"),
                    ("isEmpty", "isEmpty() -> bool", "True if list has 0 elements", "isEmpty()"),
                    ("clear", "clear()", "Remove all elements cleanly", "clear()"),
                ] {
                    push_comp_json(&mut items, meth, 2, sig, doc_s, Some(ins), true);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "Map" {
                for (meth, sig, doc_s, ins) in [
                    ("set", "set(key: K, val: V)", "Insert or overwrite key/value entry", "set(${1:key}, ${2:val})"),
                    ("get", "get(key: K) -> V?", "Look up optional value for key", "get(${1:key})"),
                    ("contains", "contains(key: K) -> bool", "True if key exists in map", "contains(${1:key})"),
                    ("remove", "remove(key: K) -> bool", "Remove key from map", "remove(${1:key})"),
                    ("keys", "keys() -> List<K>", "List of keys in map", "keys()"),
                    ("values", "values() -> List<V>", "List of values in map", "values()"),
                    ("len", "len() -> i64", "Entry count", "len()"),
                    ("isEmpty", "isEmpty() -> bool", "True if empty", "isEmpty()"),
                ] {
                    push_comp_json(&mut items, meth, 2, sig, doc_s, Some(ins), true);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "Set" {
                for (meth, sig, doc_s, ins) in [
                    ("add", "add(val: T) -> bool", "Insert unique element into `Set<T>`", "add(${1:val})"),
                    ("contains", "contains(val: T) -> bool", "Membership check", "contains(${1:val})"),
                    ("remove", "remove(val: T) -> bool", "Remove element if present", "remove(${1:val})"),
                    ("len", "len() -> i64", "Element count", "len()"),
                    ("isEmpty", "isEmpty() -> bool", "True if empty", "isEmpty()"),
                ] {
                    push_comp_json(&mut items, meth, 2, sig, doc_s, Some(ins), true);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "TextBuf" || ty == "Text" {
                for (meth, sig, doc_s, ins) in [
                    ("add", "add(s: str) -> i64", "Append UTF-8 slice returning new length", "add(${1:s})"),
                    ("addLine", "addLine(s: str) -> i64", "Append UTF-8 line + newline onto `TextBuf`", "addLine(${1:s})"),
                    ("addInt", "addInt(n: i64) -> i64", "Format integer onto `TextBuf` zero-alloc", "addInt(${1:n})"),
                    ("addBool", "addBool(b: bool) -> i64", "Append `true` or `false` onto `TextBuf`", "addBool(${1:b})"),
                    ("addF64", "addF64(x: f64) -> i64", "Format `f64` cleanly onto `TextBuf`", "addF64(${1:x})"),
                    ("addJsonStr", "addJsonStr(s: str) -> i64", "Append JSON-quoted and escaped string (`\"...\"`) onto `TextBuf`", "addJsonStr(${1:s})"),
                    ("addByte", "addByte(b: i64) -> i64", "Append byte `0..255` onto `TextBuf`", "addByte(${1:b})"),
                    ("byteAt", "byteAt(idx: i64) -> i64", "Read byte at bounds-checked index", "byteAt(${1:0})"),
                    ("asStr", "asStr() -> str", "Borrow temporary `str` view (lifetime-checked `[E0302]`)", "asStr()"),
                    ("toStrOwned", "toStrOwned() -> str", "Copy `TextBuf` contents into a safe TLS-pooled `str` (survives `.free()`)", "toStrOwned()"),
                    ("len", "len() -> i64", "Byte length of text buffer", "len()"),
                    ("isEmpty", "isEmpty() -> bool", "True if empty", "isEmpty()"),
                    ("clear", "clear()", "Clear text buffer contents", "clear()"),
                    ("free", "free()", "Release owned `TextBuf` buffer cleanly", "free()"),
                    ("push", "push(s: str)", "Append UTF-8 slice to `TextBuf`", "push(${1:s})"),
                    ("toBytes", "toBytes() -> Bytes", "Copy UTF-8 bytes into `Bytes`", "toBytes()"),
                ] {
                    push_comp_json(&mut items, meth, 2, sig, doc_s, Some(ins), true);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "Bytes" {
                for (meth, sig, doc_s, ins) in [
                    ("addByte", "addByte(b: i64)", "Append byte `0..255` (traps out of range)", "addByte(${1:0})"),
                    ("addStr", "addStr(s: str)", "Append raw UTF-8 string bytes to `Bytes`", "addStr(${1:s})"),
                    ("get", "get(idx: i64) -> i64", "Read byte at bounds-checked index", "get(${1:0})"),
                    ("set", "set(idx: i64, b: i64)", "Write byte `0..255` at bounds-checked index", "set(${1:0}, ${2:0})"),
                    ("len", "len() -> i64", "Byte count", "len()"),
                    ("isEmpty", "isEmpty() -> bool", "True if empty", "isEmpty()"),
                    ("free", "free()", "Release owned `Bytes` buffer cleanly", "free()"),
                ] {
                    push_comp_json(&mut items, meth, 2, sig, doc_s, Some(ins), true);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "Lock" {
                for (meth, sig, doc_s, ins) in [
                    ("withLock", "withLock(fn(v: T) -> R) -> R", "Run closure while holding mutex (`parallel` safe)", "withLock(fn(${1:v}: ${2:i64}) -> ${3:i64} => ${4:v + 1})"),
                    ("update", "update(fn(v: T) -> T)", "Atomically transform guarded value", "update(fn(${1:v}: ${2:i64}) -> ${2:i64} => ${3:v + 1})"),
                    ("get", "get() -> T", "Read copy under lock", "get()"),
                    ("set", "set(val: T)", "Write value under lock", "set(${1:val})"),
                ] {
                    push_comp_json(&mut items, meth, 2, sig, doc_s, Some(ins), true);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "ReadWrite" {
                for (meth, sig, doc_s, ins) in [
                    ("withRead", "withRead(fn(v: T) -> R) -> R", "Run closure under shared read lock", "withRead(fn(${1:v}: ${2:i64}) -> ${3:i64} => ${4:v})"),
                    ("withWrite", "withWrite(fn(v: T) -> T)", "Run closure under exclusive write lock", "withWrite(fn(${1:v}: ${2:i64}) -> ${2:i64} => ${3:v + 1})"),
                    ("get", "get() -> T", "Read copy under read lock", "get()"),
                    ("set", "set(val: T)", "Write value under write lock", "set(${1:val})"),
                ] {
                    push_comp_json(&mut items, meth, 2, sig, doc_s, Some(ins), true);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "Atomic" {
                for (meth, sig, doc_s, ins) in [
                    ("add", "add(delta: T) -> T", "Checked lock-free atomic add (traps signed overflow)", "add(${1:1})"),
                    ("wrappingAdd", "wrappingAdd(delta: T) -> T", "Explicit two's-complement wraparound atomic add", "wrappingAdd(${1:1})"),
                    ("swap", "swap(val: T) -> T", "Atomic exchange returning prior value", "swap(${1:val})"),
                    ("compareExchange", "compareExchange(expected: T, next: T) -> bool", "CAS update returning true on match", "compareExchange(${1:expected}, ${2:next})"),
                    ("get", "get() -> T", "Atomic acquire load", "get()"),
                    ("set", "set(val: T)", "Atomic release store", "set(${1:val})"),
                ] {
                    push_comp_json(&mut items, meth, 2, sig, doc_s, Some(ins), true);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "MlKem768KeyPair" || base_ty == "MlDsa65KeyPair" {
                for (fld, sig, doc_s) in [
                    ("publicKey", "publicKey: Bytes", "Public key bytes for verification / encapsulation"),
                    ("secretKey", "secretKey: Bytes (secret)", "Secret key bytes (const-time zero-trust guarded)"),
                ] {
                    push_comp_json(&mut items, fld, 5, sig, doc_s, None, false);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "MlKem768Encapsulation" {
                for (fld, sig, doc_s) in [
                    ("ciphertext", "ciphertext: Bytes", "ML-KEM-768 ciphertext buffer"),
                    ("sharedSecret", "sharedSecret: Bytes (secret)", "32-byte shared secret key material"),
                ] {
                    push_comp_json(&mut items, fld, 5, sig, doc_s, None, false);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "Tensor" {
                for (fld, sig, doc_s) in [
                    ("rows", "rows: i64", "Row count of Tensor"),
                    ("cols", "cols: i64", "Column count of Tensor"),
                ] {
                    push_comp_json(&mut items, fld, 5, sig, doc_s, None, false);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "Result" {
                for (fld, sig, doc_s) in [
                    ("ok", "ok: bool", "True when fallible call succeeded without `fail`"),
                    ("value", "value: T", "Success payload when `.ok` is true"),
                    ("err", "err: E", "Typed error value when `.ok` is false"),
                ] {
                    push_comp_json(&mut items, fld, 5, sig, doc_s, None, false);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "StaticArena" {
                for (meth, sig, doc_s) in [
                    ("alloc", "alloc(bytes: i64) -> i64", "Allocate fixed bytes in `StaticArena<N>` (zero heap)"),
                    ("remaining", "remaining() -> i64", "Remaining scratchpad bytes in `StaticArena<N>`"),
                    ("reset", "reset() -> void", "Reset `StaticArena<N>` cursor"),
                ] {
                    push_comp_json(&mut items, meth, 2, sig, doc_s, None, false);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            if base_ty == "Channel" {
                for (meth, sig, doc_s) in [
                    ("send", "send(val: T) -> bool", "Push message onto bounded `Channel<T, limit: N>`"),
                    ("recv", "recv() -> T?", "Pop optional message from `Channel<T, limit: N>`"),
                    ("tryRecv", "tryRecv() -> T?", "Non-blocking atomic pop returning `T?`"),
                ] {
                    push_comp_json(&mut items, meth, 2, sig, doc_s, None, false);
                }
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
            let target_rec = if !inner_own.is_empty() {
                push_comp_json(&mut items, "free", 2, "free()", "Release owned heap box (`E0301` guards UAF/double-free)", Some("free()"), true);
                push_comp_json(&mut items, "get", 2, &format!("get() -> {}", inner_own), "Borrow value inside `Own<T>`", Some("get()"), true);
                strip_generic_base(inner_own)
            } else {
                base_ty
            };
            let mut matched_rec = false;
            for item in doc.module.items.iter().chain(doc.imported.iter().flat_map(|(_, m)| m.items.iter())) {
                if let Item::Record(r) = item {
                    if r.name == target_rec {
                        matched_rec = true;
                        for f in &r.fields {
                            push_comp_json(
                                &mut items,
                                &f.name,
                                5,
                                &format!("{}.{}", r.name, f.name),
                                &format!("Record field `{}`: `{}`", f.name, format_type(&f.ty)),
                                None,
                                false,
                            );
                        }
                    }
                } else if let Item::Impl(im) = item {
                    if format_type(&im.target) == target_rec {
                        for m in &im.methods {
                            if m.name != "new" {
                                push_comp_json(&mut items, &m.name, 2, &format!("method {}()", m.name), "Method on type", None, false);
                            }
                        }
                    }
                }
            }
            if matched_rec {
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
        }

        if !tok.is_empty() {
            // Do not dump unrelated global record fields/ORM methods onto unrecognized dot receivers (e.g. `http.`).
            return "{\"isIncomplete\":false,\"items\":[]}".to_string();
        }
        // Fallback record fields + ORM / Channel / Arena methods when using leading `.` or chain without receiver token
        for item in &doc.module.items {
            if let Item::Record(r) = item {
                for f in &r.fields {
                    push_comp_json(
                        &mut items,
                        &f.name,
                        5,
                        &format!("{}.{}", r.name, f.name),
                        &format!("Record field `{}`: `{}`", f.name, format_type(&f.ty)),
                        None,
                        false,
                    );
                }
            }
        }
        for (meth, sig, doc_s) in [
            ("scoped", "scoped(to: tenantId)", "Apply `@tenantScoped` filter to satisfy `[E0602]`"),
            ("from", "from(TableRecord)", "Select primary `table record` target in query chain"),
            ("join", "join(OtherTable)", "Eager FK INNER JOIN (prevents N+1 `[E0605]`)"),
            ("include", "include(RelatedTable)", "Eagerly load relation to prevent N+1 `[E0605]`"),
            ("select", "select(SummaryRecord)", "Project validated columns into stack `SummaryRecord` (`[E0604]`)"),
            ("where", "where(col: str, val)", "Add prepared `?k` equality filter clause"),
            ("whereIf", "whereIf(cond: bool, col: str, val)", "Conditionally append prepared `?k` predicate"),
            ("orderBy", "orderBy(\"col DESC\")", "Sort query results statically checked against schema"),
            ("limit", "limit(n: i64)", "Cap query row count (`LIMIT n`)"),
            ("first", "first() -> Table?", "Execute query with `LIMIT 1` & hydrate `MulkOpt_<Table>`"),
            ("count", "count() -> i64", "Execute `SELECT COUNT(*)` with bound params"),
            ("all", "all() -> i64", "Execute query and stream matching rows"),
            ("delete", "delete() -> i64", "Execute scoped prepared `DELETE` returning changes"),
            ("transaction", "transaction { ... }", "Lexical SQL transaction (`BEGIN`/`COMMIT`)"),
            ("savepoint", "savepoint(\"sp\") { ... }", "Lexical SQL `SAVEPOINT` / `RELEASE` block"),
            ("alloc", "alloc(bytes: i64) -> i64", "Allocate fixed bytes in `StaticArena<N>` (zero heap)"),
            ("remaining", "remaining() -> i64", "Remaining scratchpad bytes in `StaticArena<N>`"),
            ("reset", "reset() -> void", "Reset `StaticArena<N>` cursor"),
            ("send", "send(val: T) -> bool", "Push message onto bounded `Channel<T, limit: N>`"),
            ("recv", "recv() -> T?", "Pop optional message from `Channel<T, limit: N>`"),
            ("tryRecv", "tryRecv() -> T?", "Non-blocking atomic pop returning `T?` (pair with `latest ch.tryRecv() or fallback`)"),
            ("limit", "limit(between: lo, and: hi)", "Clamp numeric or SI value inclusively between physical bounds"),
        ] {
            push_comp_json(&mut items, meth, 2, sig, doc_s, None, false);
        }
        if trimmed.contains("check(")
            || trimmed.contains("parse(")
            || trimmed.contains("tryParse(")
            || trimmed.contains(".from(")
            || trimmed.contains("dbAutoMigrate(")
            || trimmed.contains("dbInsertRecord(")
            || trimmed.contains("muidNewFor(")
            || trimmed.contains("toOpenApiSchema(")
            || trimmed.contains("toJsonSchema(")
        {
            for item in doc.module.items.iter().chain(doc.imported.iter().flat_map(|(_, m)| m.items.iter())) {
                if let Item::Record(r) = item {
                    let kind_lbl = if r.is_table { "ORM Table Record" } else { "Mulk Schema Record" };
                    push_comp_json(&mut items, &r.name, 22, kind_lbl, "Record type in workspace/imports", None, false);
                }
            }
            if !items.is_empty() {
                return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
            }
        }
        if trimmed.ends_with('.') || trimmed.ends_with(": .") || trimmed.ends_with(", .") || trimmed.ends_with("[.") {
            for sym in [
                "restrict", "cascade", "setNull", "aead", "http", "mcpTool", "a2aAgent",
                "pqcHybrid", "zeroRtt", "little", "big", "hnsw", "cosine", "int8", "bf16",
            ] {
                push_comp_json(&mut items, sym, 20, "Leading-dot modifier", "Mulk enum/modifier symbol", None, false);
            }
        }
        return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
    }

    // 4. Type position (`: `, `-> `, `throws(`)
    let after_colon_only = trimmed.ends_with(':') || trimmed.ends_with(": ") || trimmed.ends_with("-> ") || trimmed.ends_with("->");
    if after_colon_only && !trimmed.starts_with("allow:") && !trimmed.starts_with("memory:") && !trimmed.starts_with("every:") {
        let builtins = [
            ("i64", "64-bit signed integer"),
            ("i32", "32-bit signed integer"),
            ("u64", "64-bit unsigned integer"),
            ("u32", "32-bit unsigned integer"),
            ("u8", "8-bit unsigned byte"),
            ("f64", "64-bit IEEE-754 float"),
            ("f32", "32-bit IEEE-754 float"),
            ("f16", "16-bit half-precision Edge NPU float"),
            ("bool", "Boolean (`true` / `false`)"),
            ("str", "UTF-8 string slice"),
            ("Text", "UTF-8 relational/schema string type"),
            ("Muid", "Post-Quantum 256-bit sortable Crockford Base32 ID (`std.id`)"),
            ("Muid<Record>", "Phantom entity-typed PQ MUID preventing cross-entity ID mix-ups `[E0308]`"),
            ("Uuid", "Legacy 128-bit RFC 4122 / 9562 UUID validator"),
            ("Decimal", "High-precision decimal column type"),
            ("Money", "Integer minor-unit currency type"),
            ("Timestamp", "ISO/UTC timestamp column type"),
            ("Bytes", "Binary byte buffer (`Bytes.new()` / BLOB)"),
            ("TextBuf", "Growable heap UTF-8 string builder (`Text.new()`)"),
            ("Own<Node>", "Heap-owned unique box freed explicitly in `always { ... }` (`[E0301]`)"),
            ("List<i64>", "Growable generic dynamic list (`memory: heap`)"),
            ("Map<str, i64>", "Generic hash map (`memory: heap`)"),
            ("Set<str>", "Generic unique set (`memory: heap`)"),
            ("Lock<i64>", "Mutex-protected shared state (`withLock` / `update`, safe in `parallel`)"),
            ("ReadWrite<i64>", "Multiple-reader single-writer lock (`withRead` / `withWrite`)"),
            ("Atomic<i64>", "Lock-free C11 atomic cell (safe in `noHeap` & `realtime`)"),
            ("Option<i64>", "Optional `Some(T)` / `None` value"),
            ("Result<i64, str>", "Fallible `Ok(T)` / `Err(E)` result"),
            ("fn(i64) -> i64", "First-class capturing function/closure type"),
            ("bf16", "Brain float 16 NPU quantized scalar"),
            ("int8", "8-bit quantized NPU integer scalar"),
            ("int4", "4-bit packed NPU quantized integer scalar"),
            ("OwnerScope", "Multi-tenant scope proof token for `@tenantScoped` ORM tables"),
            ("Email", "mulk.schema RFC email validator"),
            ("Url", "mulk.schema HTTP/HTTPS URI validator"),
            ("Ipv4", "mulk.schema IPv4 address validator"),
            ("Hostname", "mulk.schema DNS hostname validator"),
            ("Slug", "mulk.schema URL slug validator (`[a-z0-9-]`)"),
            ("MacAddress", "mulk.schema IEEE 802 MAC address validator"),
            ("IsoDate", "mulk.schema ISO-8601 `YYYY-MM-DD` date validator"),
            ("SemVer", "mulk.schema Semantic Version `X.Y.Z` validator"),
            ("Port", "mulk.schema TCP/UDP port (`1..65535`)"),
            ("TempC", "Affine Celsius temperature (°C on console; subtractive delta -> `DeltaC`)"),
            ("TempF", "Affine Fahrenheit temperature (°F on console)"),
            ("DeltaC", "Relative temperature difference (Δ°C on console)"),
            ("Kelvin", "Absolute Kelvin temperature (K on console)"),
            ("Duration", "Monotonic time duration (`us`, `ms`, `s`, `ns`)"),
            ("Kilograms", "6D SI Mass (`kg`)"),
            ("Hertz", "Frequency (`Hz`, `kHz`, `MHz`)"),
            ("MetersPerSec", "Velocity (`mps`)"),
            ("Meters", "6D SI Length (`m`)"),
            ("Radians", "SI Angle (`rad`)"),
            ("NewtonMeters", "6D SI Torque (`N*m`)"),
            ("NmPerRad", "Rotational spring constant (`Nm/rad`)"),
            ("Tensor<[2, 4], f16>", "Compile-time shape-verified 2D tensor"),
            ("StaticArena<512>", "Zero-heap deterministic scratchpad arena"),
            ("Channel<i64, limit: 16>", "Bounded wait-free channel"),
        ];
        for (t, d) in builtins {
            push_comp_json(&mut items, t, 25, "Mulk Type", d, None, false);
        }
        for item in &doc.module.items {
            match item {
                Item::Record(r) => push_comp_json(&mut items, &r.name, 7, "record", "User-defined record type", None, false),
                Item::Enum(e) => push_comp_json(&mut items, &e.name, 13, "enum", "User-defined enum type", None, false),
                Item::Trait(tr) => push_comp_json(&mut items, &tr.name, 8, "trait", "User-defined trait", None, false),
                _ => {}
            }
        }
        return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
    }

    // 5. General completions: Local variables in scope + AST declarations + imported symbols + stdlib + snippets + keywords
    let locals = collect_local_vars_in_scope(doc, line0);
    let mut seen_locals = HashSet::new();
    for (lname, lty, is_sec) in locals {
        if seen_locals.insert(lname.clone()) {
            let det = match (&lty, is_sec) {
                (Some(t), true) => format!("secret {}: {}", lname, t),
                (Some(t), false) => format!("{}: {}", lname, t),
                (None, true) => format!("secret {}", lname),
                (None, false) => "local variable".to_string(),
            };
            push_comp_json(&mut items, &lname, 6, &det, "Local binding in scope", None, false);
        }
    }
    for (m_idx, (_, imp_mod)) in doc.imported.iter().enumerate() {
        let imp_docs = doc.imported_docs.get(m_idx);
        let imp_mod_name = imp_mod.path.as_ref().map(|p| p.path.join(".")).unwrap_or_else(|| "imported".to_string());
        for (i_idx, item) in imp_mod.items.iter().enumerate() {
            let item_doc_summary = imp_docs
                .and_then(|d| d.doc_for_item(imp_mod, i_idx))
                .map(first_summary_line)
                .filter(|s| !s.is_empty());
            match item {
                Item::Func(f) => {
                    let ps: Vec<String> = f.params.iter().map(|p| format!("{}: {}", p.name, format_type(&p.ty))).collect();
                    let ret = f.return_type.as_ref().map(format_type).unwrap_or_else(|| "void".to_string());
                    let sig = format!("func {}({}) -> {}", f.name, ps.join(", "), ret);
                    let desc = item_doc_summary.unwrap_or_else(|| format!("Imported from `{}`", imp_mod_name));
                    let phs: Vec<String> = f.params.iter().enumerate().map(|(i, p)| format!("${{{}:{}}}", i + 1, p.name)).collect();
                    let ins = format!("{}({})", f.name, phs.join(", "));
                    push_comp_json(&mut items, &f.name, 3, &sig, &desc, Some(&ins), true);
                }
                Item::Record(r) => {
                    let desc = item_doc_summary.unwrap_or_else(|| format!("Imported record from `{}`", imp_mod_name));
                    push_comp_json(&mut items, &r.name, 7, "record", &desc, None, false);
                }
                Item::Enum(e) => {
                    let desc = item_doc_summary.unwrap_or_else(|| format!("Imported enum from `{}`", imp_mod_name));
                    push_comp_json(&mut items, &e.name, 13, "enum", &desc, None, false);
                }
                Item::Trait(tr) => {
                    let desc = item_doc_summary.unwrap_or_else(|| format!("Imported trait from `{}`", imp_mod_name));
                    push_comp_json(&mut items, &tr.name, 8, "trait", &desc, None, false);
                }
                _ => {}
            }
        }
    }
    for (i_idx, item) in doc.module.items.iter().enumerate() {
        let item_doc_summary = doc
            .module_docs
            .doc_for_item(&doc.module, i_idx)
            .map(first_summary_line)
            .filter(|s| !s.is_empty());
        match item {
            Item::Func(f) => {
                let ps: Vec<String> = f.params.iter().map(|p| format!("{}: {}", p.name, format_type(&p.ty))).collect();
                let sig = format!("func {}({})", f.name, ps.join(", "));
                let desc = item_doc_summary.as_deref().unwrap_or("Function declared in current module");
                let phs: Vec<String> = f.params.iter().enumerate().map(|(i, p)| format!("${{{}:{}}}", i + 1, p.name)).collect();
                let ins = format!("{}({})", f.name, phs.join(", "));
                push_comp_json(&mut items, &f.name, 3, &sig, desc, Some(&ins), true);
            }
            Item::Task(t) => {
                let desc = item_doc_summary.as_deref().unwrap_or("Task declared in current module");
                push_comp_json(&mut items, &t.name, 3, "task", desc, None, false);
            }
            Item::Record(r) => {
                let desc = item_doc_summary.as_deref().unwrap_or("Record schema/struct");
                push_comp_json(&mut items, &r.name, 7, "record", desc, None, false);
            }
            Item::Enum(e) => {
                let desc = item_doc_summary.as_deref().unwrap_or("Algebraic enum");
                push_comp_json(&mut items, &e.name, 13, "enum", desc, None, false);
                for v in &e.variants {
                    let vdesc = doc
                        .module_docs
                        .variant_docs
                        .get(&(e.name.clone(), v.name.clone()))
                        .map(|s| first_summary_line(s))
                        .filter(|s| !s.is_empty());
                    push_comp_json(
                        &mut items,
                        &v.name,
                        20,
                        &format!("{}.{}", e.name, v.name),
                        vdesc.as_deref().unwrap_or("Enum variant"),
                        None,
                        false,
                    );
                }
            }
            _ => {}
        }
    }

    // Standard library & runtime intrinsics
    let std_fns: &[CompItem<'_>] = &[
        CompItem { label: "loadDotEnv", kind: 3, detail: "loadDotEnv(path: str) -> i64", doc: "Read `.env` file (`allow: [fs, env]`) cleanly with OS env precedence.", insert: Some("loadDotEnv(\"${1:.env}\")"), is_snippet: true },
        CompItem { label: "envString", kind: 3, detail: "envString(key: str, fallback: str) -> str", doc: "Read env/dotenv string (`allow: [env]`).", insert: Some("envString(\"${1:KEY}\", \"${2:default}\")"), is_snippet: true },
        CompItem { label: "redisConnect", kind: 3, detail: "redisConnect(url: str) -> i64", doc: "Connect to Redis/Valkey (`redis://`, `rediss://` TLS 1.3, `valkeys://`, or `memory://`).", insert: Some("redisConnect(\"${1:rediss://127.0.0.1:6379?verify=full}\")"), is_snippet: true },
        CompItem { label: "redisSet", kind: 3, detail: "redisSet(conn: i64, key: str, value: str) -> i64", doc: "Store key/value in Redis/Valkey.", insert: None, is_snippet: false },
        CompItem { label: "redisGet", kind: 3, detail: "redisGet(conn: i64, key: str) -> str", doc: "Fetch string value from Redis/Valkey.", insert: None, is_snippet: false },
        CompItem { label: "redisIncr", kind: 3, detail: "redisIncr(conn: i64, key: str) -> i64", doc: "Atomically increment counter in Redis/Valkey.", insert: None, is_snippet: false },
        CompItem { label: "sqliteOpen", kind: 3, detail: "sqliteOpen(path: str) -> i64", doc: "Open SQLite3-format persistent file or `:memory:`.", insert: Some("sqliteOpen(\"${1::memory:}\")"), is_snippet: true },
        CompItem { label: "sqliteInsert", kind: 3, detail: "sqliteInsert(db: i64, table: str, key: str, value: str, amount: i64) -> i64", doc: "Insert row into embedded SQLite3 DB.", insert: None, is_snippet: false },
        CompItem { label: "muidNew", kind: 3, detail: "muidNew() -> Muid", doc: "Generate 256-bit Post-Quantum monotonic Crockford Base32 MUID with CRC-16 check.", insert: Some("muidNew()"), is_snippet: true },
        CompItem { label: "muidNewFor", kind: 3, detail: "muidNewFor(Record) -> Muid<Record>", doc: "Generate entity-prefixed 256-bit PQ MUID bound statically to `Record` phantom type.", insert: Some("muidNewFor(${1:Customer})"), is_snippet: true },
        CompItem { label: "muidFrom", kind: 3, detail: "muidFrom(ns: str, payload: str) -> Muid", doc: "Compute deterministic SHA-256 content-addressed v8 MUID (`cid_...`).", insert: Some("muidFrom(\"${1:mulk.ota}\", ${2:payload})"), is_snippet: true },
        CompItem { label: "muidMask", kind: 3, detail: "muidMask(id: Muid, secret key: str) -> Muid", doc: "Cryptographically blind internal timestamp & node fingerprint for public API export.", insert: Some("muidMask(${1:id}, secret \"${2:key}\")"), is_snippet: true },
        CompItem { label: "muidUnmask", kind: 3, detail: "muidUnmask(masked: Muid, secret key: str, prefix: str) -> Muid", doc: "Recover original MUID and entity prefix from a blinded public token.", insert: Some("muidUnmask(${1:pubId}, secret \"${2:key}\", \"${3:customer}\")"), is_snippet: true },
        CompItem { label: "muidIsValid", kind: 3, detail: "muidIsValid(id: str) -> bool", doc: "Verify Crockford Base32 encoding and CRC-16-CCITT checksum.", insert: None, is_snippet: false },
        CompItem { label: "dbAutoMigrate", kind: 3, detail: "dbAutoMigrate(conn: i64, TableRecord) -> i64", doc: "Create table, constraints (`CHECK`/`FK`), indexes & `_mulk_outbox` on live SQLite3.", insert: Some("dbAutoMigrate(${1:db}, ${2:Orders})"), is_snippet: true },
        CompItem { label: "dbInsertRecord", kind: 3, detail: "dbInsertRecord(conn: i64, row: TableRecord) -> i64", doc: "Insert typed record via prepared `sqlite3_prepare_v2` / `bind_*`.", insert: Some("dbInsertRecord(${1:db}, ${2:row})"), is_snippet: true },
        CompItem { label: "dbOpenSqlite", kind: 3, detail: "dbOpenSqlite(path: str) -> i64", doc: "Open real embedded SQLite3 DB (`libsqlite3` via POSIX `dlopen`, `\":memory:\"` supported).", insert: Some("dbOpenSqlite(\"${1::memory:}\")"), is_snippet: true },
        CompItem { label: "dbClose", kind: 3, detail: "dbClose(conn: i64) -> i64", doc: "Finalize statements and close `mulk.db` connection.", insert: None, is_snippet: false },
        CompItem { label: "dbSavepoint", kind: 3, detail: "dbSavepoint(conn: i64, name: str) -> i64", doc: "Create nested SQLite/PG `SAVEPOINT`.", insert: Some("dbSavepoint(${1:db}, \"${2:sp0}\")"), is_snippet: true },
        CompItem { label: "dbRollbackTo", kind: 3, detail: "dbRollbackTo(conn: i64, name: str) -> i64", doc: "Roll back to named SQL `SAVEPOINT`.", insert: None, is_snippet: false },
        CompItem { label: "dbOutboxPush", kind: 3, detail: "dbOutboxPush(conn: i64, topic: str, payload: str) -> i64", doc: "Push mutation reliably into local `@outbox` WAL queue.", insert: None, is_snippet: false },
        CompItem { label: "dbPgWireCheck", kind: 3, detail: "dbPgWireCheck(sql: str, orgId: str) -> i64", doc: "Encode & validate PostgreSQL Wire v3 binary `Parse`+`Bind` frame.", insert: None, is_snippet: false },
        CompItem { label: "dbArrowSumI64", kind: 3, detail: "dbArrowSumI64(a0..a3: i64) -> i64", doc: "Zero-copy Apache Arrow C Data Interface i64 columnar reduction.", insert: None, is_snippet: false },
        CompItem { label: "dbArrowDotF64", kind: 3, detail: "dbArrowDotF64(a0, a1, b0, b1: f64) -> f64", doc: "Zero-copy Apache Arrow columnar vector dot product.", insert: None, is_snippet: false },
        CompItem { label: "dbVectorCosineDist", kind: 3, detail: "dbVectorCosineDist(a0..a3, b0..b3) -> f64", doc: "pgvector `<=>` native cosine distance operator.", insert: None, is_snippet: false },
        CompItem { label: "vecOpen", kind: 3, detail: "vecOpen(collection: str, dims: i64, metric: str) -> i64", doc: "Open zero-heap VectorDB collection (`cosine`, `l2`, or `dot`, up to 4096D HNSW).", insert: Some("vecOpen(\"${1:embeddings}\", ${2:8}, \"${3:cosine}\")"), is_snippet: true },
        CompItem { label: "vecUpsert", kind: 3, detail: "vecUpsert(col: i64, id: str, vectorCsv: str, metaJson: str) -> i64", doc: "Insert or update vector embedding + JSON metadata in VectorDB.", insert: None, is_snippet: false },
        CompItem { label: "vecSearch", kind: 3, detail: "vecSearch(col: i64, queryCsv: str, topK: i64, filterKey: str, filterVal: str) -> str", doc: "Search top-K nearest vectors with optional pre-filtered metadata predicate.", insert: None, is_snippet: false },
        CompItem { label: "vecBestId", kind: 3, detail: "vecBestId(col: i64, queryCsv: str, filterKey: str, filterVal: str) -> str", doc: "Return ID of top-1 matching nearest embedding in VectorDB.", insert: None, is_snippet: false },
        CompItem { label: "vecSaveSnapshot", kind: 3, detail: "vecSaveSnapshot(col: i64, path: str) -> i64", doc: "Persist VectorDB collection to crash-safe binary `MVEC1` snapshot.", insert: None, is_snippet: false },
        CompItem { label: "mongoConnect", kind: 3, detail: "mongoConnect(uri: str) -> i64", doc: "Connect zero-heap MongoDB (`mongodb+srv://` / `?tls=true` TLS 1.3 handshake + collection CRUD).", insert: Some("mongoConnect(\"${1:mongodb+srv://127.0.0.1:27017/app}\")"), is_snippet: true },
        CompItem { label: "mongoInsertOne", kind: 3, detail: "mongoInsertOne(conn: i64, col: str, id: str, docJson: str) -> i64", doc: "Insert BSON/JSON document into MongoDB collection (`-2` on duplicate `_id`).", insert: None, is_snippet: false },
        CompItem { label: "mongoFindOne", kind: 3, detail: "mongoFindOne(conn: i64, col: str, filterKey: str, filterVal: str) -> str", doc: "Query MongoDB collection by `_id` or JSON attribute filter.", insert: None, is_snippet: false },
        CompItem { label: "dynamoOpen", kind: 3, detail: "dynamoOpen(tableName: str, endpoint: str) -> i64", doc: "Open zero-heap DynamoDB PK/SK partition table + Change Streams.", insert: Some("dynamoOpen(\"${1:Orders}\", \"${2:local://dynamodb}\")"), is_snippet: true },
        CompItem { label: "dynamoPutIfAbsent", kind: 3, detail: "dynamoPutIfAbsent(tbl: i64, pk: str, sk: str, attrsJson: str) -> i64", doc: "DynamoDB conditional put (`attribute_not_exists(pk)`, `-2` on conflict).", insert: None, is_snippet: false },
        CompItem { label: "dynamoQueryPkPrefix", kind: 3, detail: "dynamoQueryPkPrefix(tbl: i64, pk: str, skPrefix: str) -> str", doc: "Query DynamoDB items matching partition key + `begins_with(sk, prefix)`.", insert: None, is_snippet: false },
        CompItem { label: "dynamoSignSigV4", kind: 3, detail: "dynamoSignSigV4(secret key: str, date: str, region: str, target: str, payload: str) -> str", doc: "Compute cryptographic AWS SigV4 HMAC-SHA256 request signature.", insert: None, is_snippet: false },
        CompItem { label: "webFetch", kind: 3, detail: "webFetch(url: str) -> str", doc: "Fetch HTTP/1.1 (POSIX TCP) or HTTPS (`libcurl` via `dlopen`) web page.", insert: Some("webFetch(\"${1:https://docs.mulklang.org}\")"), is_snippet: true },
        CompItem { label: "webFetchWithProto", kind: 3, detail: "webFetchWithProto(url: str, proto: str) -> str", doc: "Fetch web URL targeting HTTP/1.0, 1.1, 1.2, 1.3, h2c, h2, or h3 (libcurl ALPN).", insert: Some("webFetchWithProto(\"${1:https://docs.mulklang.org}\", \"${2:h3}\")"), is_snippet: true },
        CompItem { label: "webRobotsAllowed", kind: 3, detail: "webRobotsAllowed(robotsTxt: str, userAgent: str, path: str) -> i64", doc: "Evaluate RFC 9309 `robots.txt` Allow/Disallow prefix rules.", insert: None, is_snippet: false },
        CompItem { label: "webResolveUrl", kind: 3, detail: "webResolveUrl(baseUrl: str, href: str) -> str", doc: "Resolve relative/root-relative hrefs against canonical base URL.", insert: None, is_snippet: false },
        CompItem { label: "webSearchSnippet", kind: 3, detail: "webSearchSnippet(cleanText: str, query: str, maxLen: i64) -> str", doc: "Extract query-centered context snippet for search results.", insert: None, is_snippet: false },
        CompItem { label: "webOriginReset", kind: 3, detail: "webOriginReset() -> i64", doc: "Reset multi-route local HTML/robots origin table.", insert: None, is_snippet: false },
        CompItem { label: "webOriginRoute", kind: 3, detail: "webOriginRoute(path: str, contentType: str, body: str) -> i64", doc: "Register local origin page route for multi-version crawler tests.", insert: None, is_snippet: false },
        CompItem { label: "webOriginServeN", kind: 3, detail: "webOriginServeN(listenFd: i64, maxReqs: i64, timeoutMs: i64) -> i64", doc: "Serve multi-route local site supporting HTTP/1.0..1.3, Upgrade: h2c, and binary h2.", insert: None, is_snippet: false },
        CompItem { label: "webHtmlToText", kind: 3, detail: "webHtmlToText(html: str) -> str", doc: "Zero-heap HTML tag/script/style stripper with entity decoding.", insert: None, is_snippet: false },
        CompItem { label: "searchIndexOpen", kind: 3, detail: "searchIndexOpen(name: str) -> i64", doc: "Open zero-heap Okapi BM25 full-text web search index.", insert: Some("searchIndexOpen(\"${1:web}\")"), is_snippet: true },
        CompItem { label: "searchQueryBM25", kind: 3, detail: "searchQueryBM25(idx: i64, query: str, topK: i64) -> str", doc: "Run Okapi BM25 relevance ranking over crawled web pages.", insert: None, is_snippet: false },
        CompItem { label: "searchQueryJson", kind: 3, detail: "searchQueryJson(idx: i64, query: str, topK: i64) -> str", doc: "Run Okapi BM25 ranking and emit structured JSON hits + snippets.", insert: None, is_snippet: false },
        CompItem { label: "webFetchGatewayJson", kind: 3, detail: "webFetchGatewayJson(url: str, proto: str) -> str", doc: "Live multi-version HTTP/HTTPS fetch returning status, title, and snippet JSON.", insert: Some("webFetchGatewayJson(\"${1:https://mulklang.org}\", \"${2:h2}\")"), is_snippet: true },
        CompItem { label: "webReqQueryParam", kind: 3, detail: "webReqQueryParam(key: str) -> str", doc: "Read URL-decoded query string parameter (`?key=val`) inside `mulk.web` route.", insert: Some("webReqQueryParam(\"${1:q}\")"), is_snippet: true },
        CompItem { label: "webReqBody", kind: 3, detail: "webReqBody() -> str", doc: "Read raw HTTP request payload inside `mulk.web` route.", insert: None, is_snippet: false },
        CompItem { label: "webReqPath", kind: 3, detail: "webReqPath() -> str", doc: "Read normalized request path inside `mulk.web` route.", insert: None, is_snippet: false },
        CompItem { label: "jsonGetStr", kind: 3, detail: "jsonGetStr(json: str, path: str) -> str", doc: "Extract string or literal at nested JSON dot/array path (`user.roles[0].id`) zero-heap.", insert: Some("jsonGetStr(${1:json}, \"${2:service.name}\")"), is_snippet: true },
        CompItem { label: "mdToHtml", kind: 3, detail: "mdToHtml(md: str) -> str", doc: "Convert GitHub-Flavored Markdown into XSS-safe HTML (`std.fmt.markdown`).", insert: Some("mdToHtml(${1:mdText})"), is_snippet: true },
        CompItem { label: "mdToDocumentHtml", kind: 3, detail: "mdToDocumentHtml(title: str, md: str) -> str", doc: "Render standalone dark/light HTML5 preview page from Markdown (`std.fmt.markdown`).", insert: Some("mdToDocumentHtml(\"${1:Preview}\", ${2:mdText})"), is_snippet: true },
        CompItem { label: "mdExtractHeadingsJson", kind: 3, detail: "mdExtractHeadingsJson(md: str) -> str", doc: "Extract Markdown headings (`level`, `line`, `text`, `slug`) as JSON (`std.fmt.markdown`).", insert: Some("mdExtractHeadingsJson(${1:mdText})"), is_snippet: true },
        CompItem { label: "mdExtractCodeBlocksJson", kind: 3, detail: "mdExtractCodeBlocksJson(md: str, langFilter: str) -> str", doc: "Extract fenced Markdown code blocks as JSON (`std.fmt.markdown`).", insert: Some("mdExtractCodeBlocksJson(${1:mdText}, \"${2:mulk}\")"), is_snippet: true },
        CompItem { label: "mdCountWords", kind: 3, detail: "mdCountWords(md: str) -> i64", doc: "Count prose words in Markdown excluding code fences (`std.fmt.markdown`).", insert: Some("mdCountWords(${1:mdText})"), is_snippet: true },
        CompItem { label: "jsonStripComments", kind: 3, detail: "jsonStripComments(jsonc: str) -> str", doc: "Strip `//`/`/* */` comments and trailing commas from JSONC/JSON5 into strict RFC 8259 JSON.", insert: None, is_snippet: false },
        CompItem { label: "tomlGetStr", kind: 3, detail: "tomlGetStr(toml: str, keyPath: str) -> str", doc: "Zero-heap TOML v1.0 `[section.key]` lookup with comment stripping.", insert: Some("tomlGetStr(${1:toml}, \"${2:server.host}\")"), is_snippet: true },
        CompItem { label: "tomlToJson", kind: 3, detail: "tomlToJson(toml: str) -> str", doc: "Convert TOML v1.0 document cleanly to structured RFC 8259 JSON.", insert: None, is_snippet: false },
        CompItem { label: "yamlGetStr", kind: 3, detail: "yamlGetStr(yaml: str, keyPath: str) -> str", doc: "Zero-heap YAML 1.2 indentation-aware key path reader.", insert: Some("yamlGetStr(${1:yaml}, \"${2:service.name}\")"), is_snippet: true },
        CompItem { label: "yamlToJson", kind: 3, detail: "yamlToJson(yaml: str) -> str", doc: "Convert indented YAML 1.2 map hierarchy into nested JSON.", insert: None, is_snippet: false },
        CompItem { label: "csvCellByCol", kind: 3, detail: "csvCellByCol(csv: str, dataRowIdx: i64, colName: str, delim: str) -> str", doc: "RFC 4180 CSV/TSV column-named cell lookup handling quoted escapes.", insert: None, is_snippet: false },
        CompItem { label: "mpackEncodeMap2Hex", kind: 3, detail: "mpackEncodeMap2Hex(k1: str, v1: str, k2: str, v2: i64) -> str", doc: "Pack binary MessagePack map frame zero-heap.", insert: None, is_snippet: false },
        CompItem { label: "cborEncodeMap2Hex", kind: 3, detail: "cborEncodeMap2Hex(k1: str, v1: str, k2: str, v2: i64) -> str", doc: "Pack RFC 8949 deterministic CBOR binary map frame.", insert: None, is_snippet: false },
        CompItem { label: "pbEncodeMsg3Hex", kind: 3, detail: "pbEncodeMsg3Hex(f1Str: str, f2Int: i64, f3Str: str) -> str", doc: "Encode Protocol Buffers varint/ZigZag + length-delimited wire frame.", insert: None, is_snippet: false },
        CompItem { label: "zcPackHex", kind: 3, detail: "zcPackHex(slot0: i64, slot1: i64, valF64: f64, str0: str, str1: str) -> str", doc: "Pack FlatBuffers-style zero-copy little-endian `MZCF` frame.", insert: None, is_snippet: false },
        CompItem { label: "stPackF32Weights4Hex", kind: 3, detail: "stPackF32Weights4Hex(name: str, w0: f64, w1: f64, w2: f64, w3: f64, rows: i64, cols: i64) -> str", doc: "Pack HuggingFace `safetensors` binary F32 weights + JSON header.", insert: None, is_snippet: false },
        CompItem { label: "colExportArrowIpcHex", kind: 3, detail: "colExportArrowIpcHex(tbl: i64) -> str", doc: "Export zero-heap columnar table batch into Arrow IPC `ARROW1` stream.", insert: None, is_snippet: false },
        CompItem { label: "webRegisterRoute", kind: 3, detail: "webRegisterRoute(method: str, path: str, status: i64, body: str) -> i64", doc: "Register `mulk.web` dual-tier HTTP route.", insert: Some("webRegisterRoute(\"${1:GET}\", \"${2:/v1/health}\", 200, \"${3:{\\\"ok\\\":true}}\")"), is_snippet: true },
        CompItem { label: "webTestRequest", kind: 3, detail: "webTestRequest(rawHttp: str) -> str", doc: "Dispatch in-process request through `mulk.web` anti-smuggling + 7 security headers.", insert: None, is_snippet: false },
        CompItem { label: "webDurableStep", kind: 3, detail: "webDurableStep(stepName: str, val: str) -> i64", doc: "Execute idempotent durable workflow WAL step.", insert: None, is_snippet: false },
        CompItem { label: "webActorSend", kind: 3, detail: "webActorSend(actorId: str, delta: i64, state: str) -> i64", doc: "Send serialized state message to `mulk.web` virtual actor.", insert: None, is_snippet: false },
        CompItem { label: "webScittReceipt", kind: 3, detail: "webScittReceipt(action: str, subject: str) -> str", doc: "Generate SHA-256 SCITT audit receipt.", insert: None, is_snippet: false },
        CompItem { label: "webMoqPublish", kind: 3, detail: "webMoqPublish(track: str, seq: i64, payload: str) -> str", doc: "Publish low-latency MOQT media/telemetry frame.", insert: None, is_snippet: false },
        CompItem { label: "webWsAcceptKey", kind: 3, detail: "webWsAcceptKey(clientKey: str) -> str", doc: "Compute RFC 6455 Sec-WebSocket-Accept key (`Base64(SHA-1(key + GUID))`).", insert: None, is_snippet: false },
        CompItem { label: "webWsHandshake", kind: 3, detail: "webWsHandshake(rawHttpReq: str) -> str", doc: "Validate WebSocket Upgrade HTTP request and return `101 Switching Protocols`.", insert: None, is_snippet: false },
        CompItem { label: "webWsEncodeFrameHex", kind: 3, detail: "webWsEncodeFrameHex(opcode: i64, fin: i64, maskKey: i64, payload: str) -> str", doc: "Encode RFC 6455 binary WebSocket frame (7-bit/16-bit length + optional XOR mask) as hex.", insert: None, is_snippet: false },
        CompItem { label: "webWsDecodeFrameHex", kind: 3, detail: "webWsDecodeFrameHex(frameHex: str) -> str", doc: "Decode & unmask RFC 6455 binary WebSocket frame into `ok|opcode|fin|masked|payload`.", insert: None, is_snippet: false },
        CompItem { label: "webWsListenLocal", kind: 3, detail: "webWsListenLocal(port: i64) -> i64", doc: "Bind local TCP WebSocket listener on `127.0.0.1:<port>` (`0` for ephemeral).", insert: Some("webWsListenLocal(${1:0})"), is_snippet: true },
        CompItem { label: "webWsAcceptClient", kind: 3, detail: "webWsAcceptClient(listenFd: i64, timeoutMs: i64) -> i64", doc: "Accept client TCP connection, verify RFC 6455 Upgrade handshake, return WS channel.", insert: None, is_snippet: false },
        CompItem { label: "webWsConnectLocal", kind: 3, detail: "webWsConnectLocal(port: i64, path: str, clientKey: str) -> i64", doc: "Connect TCP WebSocket client, perform RFC 6455 handshake, return WS channel.", insert: None, is_snippet: false },
        CompItem { label: "webWsSendText", kind: 3, detail: "webWsSendText(channel: i64, text: str) -> i64", doc: "Send RFC 6455 text frame over in-memory or POSIX socket WebSocket channel.", insert: None, is_snippet: false },
        CompItem { label: "webWsRecvText", kind: 3, detail: "webWsRecvText(channel: i64) -> str", doc: "Receive & unmask next RFC 6455 message (auto-replies Pong on Ping frames).", insert: None, is_snippet: false },
        CompItem { label: "webWsClose", kind: 3, detail: "webWsClose(channel: i64, code: i64) -> i64", doc: "Send RFC 6455 Close (`0x8`) frame and close WebSocket channel.", insert: None, is_snippet: false },
        CompItem { label: "webSseHeaders", kind: 3, detail: "webSseHeaders(corsOrigin: str) -> str", doc: "Build HTTP/1.1 `Content-Type: text/event-stream` SSE response headers.", insert: None, is_snippet: false },
        CompItem { label: "webSseFormatEvent", kind: 3, detail: "webSseFormatEvent(id: i64, eventName: str, data: str, retryMs: i64) -> str", doc: "Format zero-heap SSE frame (`id:`, `event:`, `retry:`, multiline `data:` + `\\n\\n`).", insert: Some("webSseFormatEvent(${1:1}, \"${2:telemetry}\", ${3:payload}, 3000)"), is_snippet: true },
        CompItem { label: "webSseStreamOpen", kind: 3, detail: "webSseStreamOpen(topic: str) -> i64", doc: "Open zero-heap SSE circular replay stream supporting `Last-Event-ID`.", insert: Some("webSseStreamOpen(\"${1:/v1/events}\")"), is_snippet: true },
        CompItem { label: "webSsePublish", kind: 3, detail: "webSsePublish(streamId: i64, eventName: str, data: str, retryMs: i64) -> i64", doc: "Publish monotonic SSE event into stream ring buffer and return assigned ID.", insert: None, is_snippet: false },
        CompItem { label: "webSsePollSince", kind: 3, detail: "webSsePollSince(streamId: i64, lastEventId: i64) -> str", doc: "Render buffered SSE wire events after `lastEventId` for `Last-Event-ID` reconnects.", insert: None, is_snippet: false },
        CompItem { label: "webSseServeOnce", kind: 3, detail: "webSseServeOnce(listenFd: i64, streamId: i64, timeoutMs: i64) -> i64", doc: "Serve live HTTP `text/event-stream` response honoring client `Last-Event-ID` header.", insert: None, is_snippet: false },
        CompItem { label: "webSseFetchLocal", kind: 3, detail: "webSseFetchLocal(port: i64, path: str, lastEventId: i64) -> str", doc: "Fetch live SSE frames over TCP (`Accept: text/event-stream` + `Last-Event-ID`).", insert: None, is_snippet: false },
        CompItem { label: "webAlpnSelect", kind: 3, detail: "webAlpnSelect(offers: str) -> str", doc: "Negotiate TLS 1.3 / multi-version ALPN protocol (`h3`, `h2`, `h2c`, `http/1.3..1.0`, or registered `h4+`).", insert: None, is_snippet: false },
        CompItem { label: "webTlsHandshake", kind: 3, detail: "webTlsHandshake(sni: str, offers: str, zeroRtt: i64, idempotent: i64) -> str", doc: "Validate TLS 1.3 SNI, ALPN, and 0-RTT anti-replay posture.", insert: None, is_snippet: false },
        CompItem { label: "webReactorOpen", kind: 3, detail: "webReactorOpen() -> i64", doc: "Open OS-adaptive kernel event reactor (`kqueue`, `io_uring`, or `epoll`).", insert: None, is_snippet: false },
        CompItem { label: "webReactorPoll", kind: 3, detail: "webReactorPoll(timeoutMs: i64) -> i64", doc: "Poll OS kernel reactor timer/IO readiness.", insert: None, is_snippet: false },
        CompItem { label: "webReactorBackend", kind: 3, detail: "webReactorBackend() -> str", doc: "Inspect active kernel reactor backend (`kqueue` / `io_uring` / `epoll`).", insert: None, is_snippet: false },
        CompItem { label: "webServeLive", kind: 3, detail: "webServeLive(port: i64, maxConns: i64) -> i64", doc: "Start multi-worker HTTP/1.1 keep-alive + HTTP/2 + WS + SSE + TLS 1.3 (`MULK_TLS_CERT`/`MULK_TLS_KEY`) server with `/healthz` & `/readyz`.", insert: None, is_snippet: false },
        CompItem { label: "webProtoRegister", kind: 3, detail: "webProtoRegister(alpn: str, label: str, major: i64, minor: i64) -> i64", doc: "Register future HTTP protocol version (`HTTP/4.0`, `h4`, etc.) into live ALPN/dispatch registry.", insert: Some("webProtoRegister(\"${1:h4}\", \"${2:HTTP/4.0}\", ${3:4}, ${4:0})"), is_snippet: true },
        CompItem { label: "webProtoNegotiate", kind: 3, detail: "webProtoNegotiate(offers: str) -> str", doc: "Negotiate highest-priority HTTP protocol from client offers (`h3`, `h2`, `http/1.2`, `h4`, etc.).", insert: None, is_snippet: false },
        CompItem { label: "webHttpDetectVersion", kind: 3, detail: "webHttpDetectVersion(rawPacket: str) -> str", doc: "Detect HTTP version (`HTTP/1.0`, `1.1`, `1.2`, `1.3`, `HTTP/2.0`, `HTTP/3.0`, `HTTP/4.0`) from wire bytes.", insert: None, is_snippet: false },
        CompItem { label: "webH2EncodeFrameHex", kind: 3, detail: "webH2EncodeFrameHex(frameType: i64, flags: i64, streamId: i64, payload: str) -> str", doc: "Encode RFC 9113 HTTP/2 binary 9-byte frame header + payload as hex.", insert: None, is_snippet: false },
        CompItem { label: "webH2DecodeFrameHex", kind: 3, detail: "webH2DecodeFrameHex(frameHex: str) -> str", doc: "Decode RFC 9113 HTTP/2 binary frame hex into `ok|type|flags|stream|len|payload`.", insert: None, is_snippet: false },
        CompItem { label: "webH3EncodeHeadersHex", kind: 3, detail: "webH3EncodeHeadersHex(method: str, path: str, authority: str) -> str", doc: "Encode RFC 9114/9204 HTTP/3 QUIC varint HEADERS frame + QPACK fields as hex.", insert: None, is_snippet: false },
        CompItem { label: "webH3DecodeFrameHex", kind: 3, detail: "webH3DecodeFrameHex(frameHex: str) -> str", doc: "Decode RFC 9114 HTTP/3 QUIC varint frame hex.", insert: None, is_snippet: false },
        CompItem { label: "webDispatchVersioned", kind: 3, detail: "webDispatchVersioned(protoOffers: str, method: str, path: str, authority: str) -> str", doc: "Semantic protocol-agnostic dispatch across HTTP/1.0..1.3, HTTP/2 binary frames, HTTP/3 QPACK, and future registered versions.", insert: None, is_snippet: false },
        CompItem { label: "route (mulk.web)", kind: 15, detail: "mulk.web HTTP/MCP endpoint template", doc: "Declare capability-checked HTTP/MCP endpoint (`[E0701]`–`[E0702]`).", insert: Some("route ${1:POST} \"${2:/v1/orders}\"\n    expose: [.http, .mcpTool]\n    crypto: .pqcHybrid\n    allow: [${3:db, net, console}]\n    within: ${4:2.s}\n{\n    $0\n}"), is_snippet: true },
        CompItem { label: "route WS (WebSocket)", kind: 15, detail: "mulk.web RFC 6455 WebSocket route template", doc: "Declare capability-checked RFC 6455 WebSocket stream endpoint.", insert: Some("route WS \"${1:/v1/ws}\"\n    expose: [.http]\n    allow: [${2:net, console}]\n{\n    $0\n}"), is_snippet: true },
        CompItem { label: "route SSE (Server-Sent Events)", kind: 15, detail: "mulk.web SSE text/event-stream route template", doc: "Declare capability-checked Server-Sent Events stream endpoint.", insert: Some("route SSE \"${1:/v1/events}\"\n    expose: [.http]\n    allow: [${2:net, console}]\n{\n    $0\n}"), is_snippet: true },
        CompItem { label: "sql", kind: 3, detail: "sql(conn: i64, \"... \\(var) ...\") -> i64", doc: "Compile-time verified parameterized SQL lowered to zero-injection `?1, ?2` binds.", insert: Some("sql(${1:db}, \"SELECT id FROM ${2:orders} WHERE org_id = \\(${3:org})\")"), is_snippet: true },
        CompItem { label: "pgConnect", kind: 3, detail: "pgConnect(url: str) -> i64", doc: "Connect PostgreSQL Wire v3 (`postgres://...?sslmode=require|verify-full` over TLS 1.3).", insert: Some("pgConnect(\"${1:postgresql://127.0.0.1:5432/db?sslmode=verify-full}\")"), is_snippet: true },
        CompItem { label: "always { ... }", kind: 15, detail: "Guaranteed scope cleanup", doc: "LIFO cleanup block that runs on every return or error path (`Own.free` / resource release).", insert: Some("always {\n    $0\n}"), is_snippet: true },
        CompItem { label: "onFail { ... }", kind: 15, detail: "Error-only cleanup", doc: "Rollback/logging cleanup block executed only on error (`or fail`) exits.", insert: Some("onFail {\n    $0\n}"), is_snippet: true },
        CompItem { label: "Own.new / always", kind: 15, detail: "Safe heap-owned allocation + always cleanup", doc: "Allocate `Own<T>` inside `memory: heap` and free deterministically in `always`.", insert: Some("let ${1:node}: Own<${2:Node}> = Own.new(${2:Node} { $0 })\nalways {\n    Own.free(${1:node})\n}"), is_snippet: true },
        CompItem { label: "for item in collection", kind: 15, detail: "Iterate List<T> or Set<T>", doc: "Clean collection iteration (`memory: heap`).", insert: Some("for ${1:item} in ${2:items} {\n    $0\n}"), is_snippet: true },
        CompItem { label: "Closure fn(...) => ...", kind: 15, detail: "Capturing lambda callback", doc: "Pure-by-default closure (`allow:` checked `[E0501]` + secret capture tracked `[E0510]`).", insert: Some("fn(${1:x}: ${2:i64}) -> ${3:i64} => ${4:x}"), is_snippet: true },
        CompItem { label: "Generic func where", kind: 15, detail: "Generic function with trait bound", doc: "Constrained generic algorithm (`Order`, `Compare`, `Equal`, `Hash`, `Show`).", insert: Some("func ${1:minVal}<T>(a: T, b: T) -> T\n    where T: ${2:Order}\n    allow: []\n{\n    $0\n}"), is_snippet: true },
        CompItem { label: "queueOpen", kind: 3, detail: "queueOpen(name: str, redisConn: i64) -> i64", doc: "Open BullMQ queue backed by Redis/Valkey.", insert: Some("queueOpen(\"${1:jobs}\", ${2:rConn})"), is_snippet: true },
        CompItem { label: "queueAdd", kind: 3, detail: "queueAdd(queue: i64, jobName: str, payloadJson: str, priority: i64) -> i64", doc: "Enqueue a BullMQ job with priority.", insert: Some("queueAdd(${1:q}, \"${2:job}\", ${3:payload}, ${4:1})"), is_snippet: true },
        CompItem { label: "queueTakeNext", kind: 3, detail: "queueTakeNext(queue: i64) -> i64", doc: "Pop highest-priority waiting job ID from BullMQ queue.", insert: None, is_snippet: false },
        CompItem { label: "queueComplete", kind: 3, detail: "queueComplete(queue: i64, jobId: i64) -> i64", doc: "Mark BullMQ job completed (`1` on success).", insert: None, is_snippet: false },
        CompItem { label: "queueFail", kind: 3, detail: "queueFail(queue: i64, jobId: i64, maxAttempts: i64) -> i64", doc: "Retry BullMQ job or move to failed state (`0` retry, `1` failed).", insert: None, is_snippet: false },
        CompItem { label: "emitDataPipeline", kind: 3, detail: "emitDataPipeline(topic: str, sql: str, qos: i64) -> i64", doc: "Emit zero-heap Arrow ADBC, Kafka, RESP3, MQTT5 & PG3 stream event (`std.data.drivers`).", insert: None, is_snippet: false },
        CompItem { label: "reactorOpen", kind: 3, detail: "reactorOpen() -> i64", doc: "Open OS-adaptive `kqueue`/`io_uring`/`epoll` reactor (`std.net.reactor`).", insert: None, is_snippet: false },
        CompItem { label: "reactorBackendName", kind: 3, detail: "reactorBackendName(handle: i64) -> str", doc: "Query active OS kernel event backend name.", insert: None, is_snippet: false },
        CompItem { label: "reactorPollTimerMs", kind: 3, detail: "reactorPollTimerMs(handle: i64, timeoutMs: i64) -> i64", doc: "Poll OS kernel reactor timer event.", insert: None, is_snippet: false },
        CompItem { label: "superviseIsolatedWorker", kind: 3, detail: "superviseIsolatedWorker(failFirstN: i64, maxRestarts: i64) -> i64", doc: "Run isolated POSIX child worker with automatic fault restart (`std.robot.supervisor`).", insert: None, is_snippet: false },
        CompItem { label: "ringOpen", kind: 3, detail: "ringOpen() -> i64", doc: "Open lock-free C11 atomic SPSC wait-free ring buffer (`std.sync`).", insert: None, is_snippet: false },
        CompItem { label: "ringPush", kind: 3, detail: "ringPush(ring: i64, val: i64) -> bool", doc: "Push scalar into atomic SPSC ring without blocking.", insert: None, is_snippet: false },
        CompItem { label: "ringPop", kind: 3, detail: "ringPop(ring: i64, fallback: i64) -> i64", doc: "Pop scalar from atomic SPSC ring or return fallback.", insert: None, is_snippet: false },
        CompItem { label: "ringClose", kind: 3, detail: "ringClose(ring: i64) -> i64", doc: "Release atomic SPSC ring handle.", insert: None, is_snippet: false },
        CompItem { label: "monotonicNs", kind: 3, detail: "monotonicNs() -> i64", doc: "Read monotonic nanosecond hardware clock (`allow: [clock]`).", insert: None, is_snippet: false },
        CompItem { label: "unixMs", kind: 3, detail: "unixMs() -> i64", doc: "Read Unix epoch milliseconds (`allow: [clock]`).", insert: None, is_snippet: false },
        CompItem { label: "udpBindLocal", kind: 3, detail: "udpBindLocal(port: i64) -> i64", doc: "Bind local non-blocking POSIX UDP socket (`0` for ephemeral port).", insert: Some("udpBindLocal(${1:0})"), is_snippet: true },
        CompItem { label: "udpSendLocal", kind: 3, detail: "udpSendLocal(fd: i64, port: i64, msg: str) -> i64", doc: "Send UDP loopback datagram.", insert: None, is_snippet: false },
        CompItem { label: "udpRecvLocal", kind: 3, detail: "udpRecvLocal(fd: i64, timeoutMs: i64) -> str", doc: "Receive non-blocking UDP loopback datagram with timeout.", insert: None, is_snippet: false },
        CompItem { label: "quantizeBf16Bits", kind: 3, detail: "quantizeBf16Bits(val: f64) -> u64", doc: "Convert IEEE-754 float to 16-bit BF16 representation (`std.tensor`).", insert: None, is_snippet: false },
        CompItem { label: "dotInt8Quad", kind: 3, detail: "dotInt8Quad(a0..a3, b0..b3) -> i64", doc: "4-way quantized INT8 dot product (`std.tensor`).", insert: None, is_snippet: false },
        CompItem { label: "dotInt4Packed", kind: 3, detail: "dotInt4Packed(aPacked: u64, bPacked: u64) -> i64", doc: "Packed INT4 nibble dot product (`std.tensor`).", insert: None, is_snippet: false },
        CompItem { label: "launchAcceleratorMatmul", kind: 3, detail: "launchAcceleratorMatmul(deviceId: i64, m: i64, k: i64, n: i64) -> i64", doc: "Dispatch `[M, K] x [K, N]` matmul to NPU/GPU accelerator (`std.tensor`).", insert: None, is_snippet: false },
        CompItem { label: "dispatchAgentTool", kind: 3, detail: "dispatchAgentTool(toolName: str, argCount: i64) -> i64", doc: "Invoke zero-trust AI Agent structured tool dispatch (`allow: [npu0]`).", insert: Some("dispatchAgentTool(\"${1:check_file}\", ${2:1})"), is_snippet: true },
        CompItem { label: "wrappingAdd", kind: 3, detail: "wrappingAdd(a, b)", doc: "Explicit two's-complement wraparound addition (standard `+` traps on overflow).", insert: None, is_snippet: false },
        CompItem { label: "saturatingAdd", kind: 3, detail: "saturatingAdd(a, b)", doc: "Explicit clamping addition at integer min/max bound (no trap).", insert: None, is_snippet: false },
        CompItem { label: "checkedAdd", kind: 3, detail: "checkedAdd(a, b) -> T?", doc: "Overflow-safe addition returning `none()` on overflow instead of trapping.", insert: None, is_snippet: false },
        CompItem { label: "ctSelectU64", kind: 3, detail: "ctSelectU64(cond: u64, a: u64, b: u64) -> u64", doc: "Branchless constant-time selection (`std.crypto`), safe for `secret` flags.", insert: None, is_snippet: false },
        CompItem { label: "hmacSha256Hex", kind: 3, detail: "hmacSha256Hex(key: str, data: str) -> str", doc: "RFC 2104 HMAC-SHA256 hex authenticator (`std.crypto`).", insert: None, is_snippet: false },
        CompItem { label: "chachaOpenVerifyStr", kind: 3, detail: "chachaOpenVerifyStr(key: str, nonce: str, frame: str, aad: str) -> bool", doc: "Constant-time RFC 8439 ChaCha20-Poly1305 AEAD verification (`std.crypto`).", insert: None, is_snippet: false },
        CompItem { label: "x25519PublicHex", kind: 3, detail: "x25519PublicHex(skHex: str) -> str", doc: "Derive Curve25519 public key from 32-byte scalar hex (`std.crypto`).", insert: None, is_snippet: false },
        CompItem { label: "encrypt", kind: 3, detail: "encrypt(value, using: secret key) -> Sealed<T>", doc: "Seal scalar/string via 24-byte-nonce XChaCha20-Poly1305 AEAD.", insert: Some("encrypt(${1:val}, using: ${2:deviceKey})"), is_snippet: true },
        CompItem { label: "decrypt", kind: 3, detail: "decrypt(sealed: Sealed<T>, using: secret key) -> T", doc: "Verify Poly1305 tag & decrypt `Sealed<T>` in constant time.", insert: Some("decrypt(${1:sealed}, using: ${2:deviceKey})"), is_snippet: true },
        CompItem { label: "declassify", kind: 3, detail: "declassify(secretExpr, \"audit reason\") -> T", doc: "Audited taint declassification boundary for non-secret public summaries.", insert: Some("declassify(${1:expr}, \"${2:audit justification}\")"), is_snippet: true },
        CompItem { label: "channel", kind: 3, detail: "channel(capacity: i64) -> Channel", doc: "Allocate wait-free C11 atomic SPSC `Channel`.", insert: Some("channel(${1:4})"), is_snippet: true },
        CompItem { label: "staticArena", kind: 3, detail: "staticArena(bytes: i64) -> StaticArena", doc: "Initialize deterministic stack scratchpad arena (`memory: noHeap`).", insert: Some("staticArena(${1:256})"), is_snippet: true },
        CompItem { label: "latest ... or", kind: 15, detail: "Optional / Channel / NPU fallback", doc: "Unwrap `T?`, `ch.tryRecv()`, or `aiPolicy.predict(on: npu0)` with a safe deterministic fallback.", insert: Some("latest ${1:expr} or ${2:fallback}"), is_snippet: true },
        CompItem { label: "check", kind: 3, detail: "check(Record, json|form|env|wire: src) -> bool", doc: "Zero-heap boundary validation via `mulk.schema`.", insert: Some("check(${1:Record}, ${2:json}: ${3:payload})"), is_snippet: true },
        CompItem { label: "parse", kind: 3, detail: "parse(Record, json|form|env: src) -> Record", doc: "Zero-heap boundary decode into typed Mulk `record` (traps if validation fails).", insert: Some("parse(${1:Record}, ${2:json}: ${3:payload})"), is_snippet: true },
        CompItem { label: "tryParse", kind: 3, detail: "tryParse(Record, json|form|env: src) -> Record?", doc: "Zero-heap fallible boundary decode returning `Some(Record)` or `None`.", insert: Some("tryParse(${1:Record}, ${2:json}: ${3:payload})"), is_snippet: true },
        CompItem { label: "toOpenApiSchema", kind: 3, detail: "toOpenApiSchema(Record) -> str", doc: "Compile-time OpenAPI 3.1 schema document generation.", insert: None, is_snippet: false },
        CompItem { label: "toJson", kind: 3, detail: "toJson(val) -> str", doc: "Serialize a record, enum, Option, TextBuf, or primitive value to compact JSON.", insert: Some("toJson(${1:val})"), is_snippet: true },
        CompItem { label: "toJsonSchema", kind: 3, detail: "toJsonSchema(Record) -> str", doc: "Compile-time JSON Schema Draft 2020-12 string.", insert: None, is_snippet: false },
        CompItem { label: "sealPostQuantum", kind: 3, detail: "sealPostQuantum(secret key: u64, msg: u64, nonce: u64) -> u64", doc: "Constant-time ChaCha20 AEAD + ML-KEM sealing.", insert: None, is_snippet: false },
        CompItem { label: "ctSelect", kind: 3, detail: "ctSelect(cond, a, b) -> i64", doc: "Constant-time branchless `CMOV`/`CSEL` selection allowed on `secret` flags.", insert: None, is_snippet: false },
        CompItem { label: "matmul", kind: 3, detail: "matmul(A, B) -> Tensor<[M, N], T>", doc: "Zero-heap matrix multiply with compile-time `[M, K] * [K, N]` check `[E0312]`.", insert: None, is_snippet: false },
        CompItem { label: "sha256Hex", kind: 3, detail: "sha256Hex(input: str) -> str", doc: "FIPS 180-4 SHA-256 hex digest (`std.crypto`).", insert: None, is_snippet: false },
        CompItem { label: "chachaSealStr", kind: 3, detail: "chachaSealStr(key: str, nonce: str, plaintext: str) -> str", doc: "RFC 8439 ChaCha20-Poly1305 AEAD seal (`std.crypto`).", insert: None, is_snippet: false },
        CompItem { label: "x25519SharedHex", kind: 3, detail: "x25519SharedHex(skHex: str, pkHex: str) -> str", doc: "RFC 7748 Curve25519 ECDH shared secret (`std.crypto`).", insert: None, is_snippet: false },
        CompItem { label: "signJwtHs256", kind: 3, detail: "signJwtHs256(hdr: str, payload: str, secret key: str) -> str", doc: "Sign RFC 7519 JWT with HMAC-SHA256 (`std.net.auth`).", insert: None, is_snippet: false },
        CompItem { label: "verifyBearerToken", kind: 3, detail: "verifyBearerToken(token: str, secret key: str) -> i64", doc: "Verify RFC 7519 JWT HS256 signature in constant time.", insert: None, is_snippet: false },
        CompItem { label: "verifyOidcFromJwksUrl", kind: 3, detail: "verifyOidcFromJwksUrl(jwt: str, jwksUrl: str, iss: str, aud: str) -> i64", doc: "Fetch OIDC JWKS & verify RS256/ES256 JWT + claims (`std.net.auth`).", insert: Some("verifyOidcFromJwksUrl(${1:jwt}, \"${2:https://idp.example/.well-known/jwks.json}\", \"${3:iss}\", \"${4:aud}\")"), is_snippet: true },
        CompItem { label: "httpGet", kind: 3, detail: "httpGet(url: str) -> str", doc: "Perform HTTP/HTTPS TLS 1.3 GET request (`std.net.http`).", insert: Some("httpGet(\"${1:https://example.com}\")"), is_snippet: true },
        CompItem { label: "httpPost", kind: 3, detail: "httpPost(url: str, contentType: str, body: str) -> str", doc: "Perform HTTP/HTTPS TLS 1.3 POST request (`std.net.http`).", insert: Some("httpPost(\"${1:https://example.com}\", \"application/json\", ${2:body})"), is_snippet: true },
        CompItem { label: "httpRequest", kind: 3, detail: "httpRequest(method: str, url: str, extraHeaders: str, body: str) -> str", doc: "Perform custom HTTP/HTTPS TLS 1.3 request (`std.net.http`).", insert: None, is_snippet: false },
        CompItem { label: "httpLastStatus", kind: 3, detail: "httpLastStatus() -> i64", doc: "Return HTTP status code from the most recent request (-1 on error).", insert: Some("httpLastStatus()"), is_snippet: true },
        CompItem { label: "tcpConnect", kind: 3, detail: "tcpConnect(host: str, port: i64) -> i64", doc: "Connect raw non-blocking TCP socket handle (`std.net.socket`).", insert: Some("tcpConnect(\"${1:127.0.0.1}\", ${2:8080})"), is_snippet: true },
        CompItem { label: "tlsConnect", kind: 3, detail: "tlsConnect(host: str, port: i64) -> i64", doc: "Connect TLS 1.3 socket handle with SNI (`std.net.socket`).", insert: Some("tlsConnect(\"${1:example.com}\", 443)"), is_snippet: true },
        CompItem { label: "sockSend", kind: 3, detail: "sockSend(handle: i64, data: str) -> i64", doc: "Send bytes over TCP/TLS socket handle (`std.net.socket`).", insert: None, is_snippet: false },
        CompItem { label: "sockRecv", kind: 3, detail: "sockRecv(handle: i64, maxBytes: i64) -> str", doc: "Receive chunk from TCP/TLS socket handle (`std.net.socket`).", insert: None, is_snippet: false },
        CompItem { label: "sockClose", kind: 3, detail: "sockClose(handle: i64) -> i64", doc: "Close TCP/TLS socket handle (`std.net.socket`).", insert: None, is_snippet: false },
        CompItem { label: "otelExportSpan", kind: 3, detail: "otelExportSpan(endpoint: str, service: str, spanName: str, traceId: str, durNs: i64, isErr: i64) -> i64", doc: "Export vendor-neutral OTLP/HTTP JSON trace span (`std.net.otel`).", insert: None, is_snippet: false },
        CompItem { label: "otelExportMetrics", kind: 3, detail: "otelExportMetrics(endpoint: str, service: str, overruns: i64, latencyNs: i64, reqCount: i64) -> i64", doc: "Export vendor-neutral OTLP/HTTP JSON metrics (`std.net.otel`).", insert: None, is_snippet: false },
        CompItem { label: "osArgsCount", kind: 3, detail: "osArgsCount() -> i64", doc: "Return CLI argument count passed to `main` (`std.os.os`).", insert: Some("osArgsCount()"), is_snippet: true },
        CompItem { label: "osArg", kind: 3, detail: "osArg(idx: i64) -> str", doc: "Return CLI argument at index `idx` (`std.os.os`).", insert: Some("osArg(${1:1})"), is_snippet: true },
        CompItem { label: "osCwd", kind: 3, detail: "osCwd() -> str", doc: "Return current working directory (`std.os.os`).", insert: Some("osCwd()"), is_snippet: true },
        CompItem { label: "osHostname", kind: 3, detail: "osHostname() -> str", doc: "Return system hostname (`std.os.os`).", insert: Some("osHostname()"), is_snippet: true },
        CompItem { label: "osPid", kind: 3, detail: "osPid() -> i64", doc: "Return current OS process ID (`std.os.os`).", insert: Some("osPid()"), is_snippet: true },
        CompItem { label: "osPlatform", kind: 3, detail: "osPlatform() -> str", doc: "Return runtime OS platform (`linux`, `macos`, etc.).", insert: None, is_snippet: false },
        CompItem { label: "osArch", kind: 3, detail: "osArch() -> str", doc: "Return runtime CPU arch (`x86_64`, `arm64`, etc.).", insert: None, is_snippet: false },
        CompItem { label: "fsMkdirAll", kind: 3, detail: "fsMkdirAll(path: str) -> i64", doc: "Create directory hierarchy recursively (`std.fs.file`, returns 0 on ok).", insert: None, is_snippet: false },
        CompItem { label: "fsRename", kind: 3, detail: "fsRename(srcPath: str, dstPath: str) -> i64", doc: "Atomically rename/move file or directory (`std.fs.file`).", insert: None, is_snippet: false },
        CompItem { label: "fsListDir", kind: 3, detail: "fsListDir(path: str) -> str", doc: "List newline-separated entries inside directory (`std.fs.file`).", insert: None, is_snippet: false },
        CompItem { label: "rtTicks", kind: 3, detail: "rtTicks() -> i64", doc: "Return 1-based monotonic tick counter inside active `every:` periodic task.", insert: Some("rtTicks()"), is_snippet: true },
        CompItem { label: "rtP99JitterNs", kind: 3, detail: "rtP99JitterNs() -> i64", doc: "Compute live 99th-percentile wakeup jitter in nanoseconds (zero-heap ring).", insert: Some("rtP99JitterNs()"), is_snippet: true },
        CompItem { label: "rtElapsedNs", kind: 3, detail: "rtElapsedNs() -> i64", doc: "Return elapsed monotonic nanoseconds since periodic scheduler start.", insert: Some("rtElapsedNs()"), is_snippet: true },
        CompItem { label: "rtOverruns", kind: 3, detail: "rtOverruns() -> i64", doc: "Return missed-period deadline overrun count for `every:` scheduler.", insert: None, is_snippet: false },
        CompItem { label: "rtLastJitterNs", kind: 3, detail: "rtLastJitterNs() -> i64", doc: "Return most recent tick wakeup jitter in nanoseconds.", insert: None, is_snippet: false },
        CompItem { label: "withinOk", kind: 3, detail: "withinOk() -> bool", doc: "True when the enclosing `within:` block finished inside its deadline.", insert: None, is_snippet: false },
        CompItem { label: "raceWinner", kind: 3, detail: "raceWinner() -> i64", doc: "Zero-based branch index of the winning branch in `race`.", insert: None, is_snippet: false },
        CompItem { label: "raceCancelled", kind: 3, detail: "raceCancelled() -> bool", doc: "Cooperative cancellation flag observed by losing `race` branches.", insert: None, is_snippet: false },
        CompItem { label: "superviseRestarts", kind: 3, detail: "superviseRestarts() -> i64", doc: "Number of child restarts performed by enclosing `supervise` block.", insert: None, is_snippet: false },
        CompItem { label: "lockMemory", kind: 3, detail: "lockMemory() -> i64", doc: "Pin RAM pages (`mlockall` Linux, `VirtualLock` Windows, `-ENOTSUP` macOS; `std.robot.realtime`).", insert: None, is_snippet: false },
        CompItem { label: "setFifoPriority", kind: 3, detail: "setFifoPriority(prio: i64) -> i64", doc: "Enable RT scheduling (`SCHED_FIFO` Linux, Mach time-constraint macOS, `std.robot.realtime`).", insert: Some("setFifoPriority(${1:80})"), is_snippet: true },
        CompItem { label: "pinCpu", kind: 3, detail: "pinCpu(cpu: i64) -> i64", doc: "Pin thread to physical core (`sched_setaffinity` Linux, `-ENOTSUP` Apple Silicon).", insert: Some("pinCpu(${1:0})"), is_snippet: true },
        CompItem { label: "sha3Digest256Hex", kind: 3, detail: "sha3Digest256Hex(msg: str) -> str", doc: "Constant-time zero-heap NIST FIPS 202 SHA3-256 hex digest (`std.crypto.pq`).", insert: Some("sha3Digest256Hex(${1:msg})"), is_snippet: true },
        CompItem { label: "mlkem768KeyGen", kind: 3, detail: "mlkem768KeyGen() -> MlKem768KeyPair throws(str)", doc: "Generate OS-CSPRNG NIST FIPS 203 ML-KEM-768 keypair (`std.crypto.pq`).", insert: Some("mlkem768KeyGen()"), is_snippet: true },
        CompItem { label: "mlkem768Encaps", kind: 3, detail: "mlkem768Encaps(read publicKey: Bytes) -> MlKem768Encapsulation throws(str)", doc: "Encapsulate shared secret using OS CSPRNG under FIPS 203 ML-KEM-768 (`std.crypto.pq`).", insert: Some("mlkem768Encaps(${1:pk})"), is_snippet: true },
        CompItem { label: "mlkem768Decaps", kind: 3, detail: "mlkem768Decaps(read secret secretKey: Bytes, read ciphertext: Bytes) -> Bytes throws(str)", doc: "Implicit-rejection FIPS 203 ML-KEM-768 decapsulation (`std.crypto.pq`).", insert: Some("mlkem768Decaps(${1:sk}, ${2:ct})"), is_snippet: true },
        CompItem { label: "mldsa65KeyGen", kind: 3, detail: "mldsa65KeyGen() -> MlDsa65KeyPair throws(str)", doc: "Generate OS-CSPRNG NIST FIPS 204 ML-DSA-65 signing keypair (`std.crypto.pq`).", insert: Some("mldsa65KeyGen()"), is_snippet: true },
        CompItem { label: "mldsa65Sign", kind: 3, detail: "mldsa65Sign(read secret secretKey: Bytes, read msg: Bytes) -> Bytes throws(str)", doc: "Sign arbitrary message bytes under branchless FIPS 204 ML-DSA-65 (`std.crypto.pq`).", insert: Some("mldsa65Sign(${1:sk}, ${2:msgBytes})"), is_snippet: true },
        CompItem { label: "mldsa65Verify", kind: 3, detail: "mldsa65Verify(read publicKey: Bytes, read msg: Bytes, read sig: Bytes) -> bool", doc: "Verify NIST FIPS 204 ML-DSA-65 signature (`std.crypto.pq`).", insert: Some("mldsa65Verify(${1:pk}, ${2:msgBytes}, ${3:sig})"), is_snippet: true },
        CompItem { label: "pqBytesCtEq", kind: 3, detail: "pqBytesCtEq(read secret a: Bytes, read secret b: Bytes) -> bool", doc: "Constant-time length-checked comparison (`false` on empty buffers; `std.crypto.pq`).", insert: Some("pqBytesCtEq(${1:a}, ${2:b})"), is_snippet: true },
        CompItem { label: "mlkem768SelfTest", kind: 3, detail: "mlkem768SelfTest() -> bool", doc: "Run NIST FIPS 203 ML-KEM-768 KeyGen/Encaps/Decaps + implicit-rejection KAT (`std.crypto.pq`).", insert: None, is_snippet: false },
        CompItem { label: "mldsa65SelfTest", kind: 3, detail: "mldsa65SelfTest() -> bool", doc: "Run branchless NIST FIPS 204 ML-DSA-65 signature + tamper-rejection test (`std.crypto.pq`).", insert: None, is_snippet: false },
        CompItem { label: "mldsa65SignVerify", kind: 3, detail: "mldsa65SignVerify(secret keySeed: u64, msg: str) -> bool", doc: "Test-only deterministic FIPS 204 ML-DSA-65 helper (`std.crypto.pq`).", insert: None, is_snippet: false },
        CompItem { label: "toKelvin", kind: 3, detail: "toKelvin(t: TempC | TempF) -> Kelvin", doc: "Convert affine temperature point (`degC`/`degF`) to linear `Kelvin` scale (`[E0311]`).", insert: Some("toKelvin(${1:temp})"), is_snippet: true },
        CompItem { label: "toCelsius", kind: 3, detail: "toCelsius(t: TempC | TempF) -> f64", doc: "Extract Celsius scalar value cleanly from affine temperature (`[E0311]`).", insert: Some("toCelsius(${1:temp})"), is_snippet: true },
        CompItem { label: "tensorZeros", kind: 3, detail: "tensorZeros([R, C]) -> Tensor<[R, C], f16>", doc: "Create zero-filled compile-time shape-verified tensor.", insert: Some("tensorZeros([${1:2}, ${2:2}])"), is_snippet: true },
        CompItem { label: "tensorOnes", kind: 3, detail: "tensorOnes([R, C]) -> Tensor<[R, C], f16>", doc: "Create ones-filled compile-time shape-verified tensor.", insert: Some("tensorOnes([${1:2}, ${2:2}])"), is_snippet: true },
        CompItem { label: "transform", kind: 3, detail: "transform(val, to: TargetFrame) -> Transformed", doc: "Typed 3D SE(3) spatial frame transform (`LidarFrame` -> `BodyFrame` -> `WorldFrame`, `[E0313]`).", insert: Some("transform(${1:reading}, to: ${2:BodyFrame})"), is_snippet: true },
        CompItem { label: "strCat", kind: 3, detail: "strCat(a: str, b: str) -> str", doc: "Concatenate strings cleanly (`noHeap`-safe fixed arena concatenation, `std.core.str`).", insert: Some("strCat(${1:a}, ${2:b})"), is_snippet: true },
        CompItem { label: "strEq", kind: 3, detail: "strEq(a: str, b: str) -> bool", doc: "UTF-8 string equality check (`std.core.str`).", insert: Some("strEq(${1:a}, ${2:b})"), is_snippet: true },
        CompItem { label: "strLen", kind: 3, detail: "strLen(s: str) -> i64", doc: "Return UTF-8 byte length of string (`std.core.str`).", insert: Some("strLen(${1:s})"), is_snippet: true },
        CompItem { label: "strContains", kind: 3, detail: "strContains(haystack: str, needle: str) -> bool", doc: "Substring containment test (`std.core.str`).", insert: Some("strContains(${1:s}, \"${2:sub}\")"), is_snippet: true },
        CompItem { label: "strStartsWith", kind: 3, detail: "strStartsWith(s: str, prefix: str) -> bool", doc: "Prefix test (`std.core.str`).", insert: Some("strStartsWith(${1:s}, \"${2:prefix}\")"), is_snippet: true },
        CompItem { label: "parseI64", kind: 3, detail: "parseI64(s: str) -> i64", doc: "Parse decimal i64 from string (`0` on invalid, `std.core.str`).", insert: Some("parseI64(${1:s})"), is_snippet: true },
        CompItem { label: "webSetRespStatus", kind: 3, detail: "webSetRespStatus(code: i64)", doc: "Set HTTP response status code inside a `mulk.web` `route` handler.", insert: Some("webSetRespStatus(${1:200})"), is_snippet: true },
        CompItem { label: "webIsUnsafeUrlTarget", kind: 3, detail: "webIsUnsafeUrlTarget(url: str) -> bool", doc: "SSRF defense guard blocking loopback, link-local metadata `169.254.169.254`, IPv4-mapped IPv6 `[::ffff:...]`, and private CIDRs.", insert: Some("webIsUnsafeUrlTarget(${1:url})"), is_snippet: true },
        CompItem { label: "sqliteCount", kind: 3, detail: "sqliteCount(db: i64, table: str) -> i64", doc: "Count rows in embedded `std.data.sqlite` table.", insert: Some("sqliteCount(${1:db}, \"${2:events}\")"), is_snippet: true },
        CompItem { label: "assertEq", kind: 3, detail: "assertEq(actual, expected)", doc: "Assert equality inside native `test` blocks or tasks.", insert: Some("assertEq(${1:actual}, ${2:expected})"), is_snippet: true },
        CompItem { label: "test (Unit Test)", kind: 15, detail: "test block template", doc: "Declare a native unit test executed by `mulk test`.", insert: Some("test \"${1:test name}\" allow: [] {\n    assertEq(${2:1}, ${3:1})\n}"), is_snippet: true },
        CompItem { label: "task (Zero-Heap)", kind: 15, detail: "task template", doc: "Declare an entrypoint or periodic hard real-time task.", insert: Some("task ${1:main}\n    memory: noHeap\n    allow: [${2:console}]\n{\n    $0\n}"), is_snippet: true },
        CompItem { label: "task (Real-Time 500us)", kind: 15, detail: "@realtime task template", doc: "2 kHz WCET-checked task (`every: 500.us`, `memory: noHeap`).", insert: Some("task ${1:controlLoop}\n    every: ${2:500.us}\n    memory: noHeap\n    allow: [${3:canBus, console}]\n{\n    $0\n}"), is_snippet: true },
        CompItem { label: "func", kind: 15, detail: "func template", doc: "Pure-by-default function declaration.", insert: Some("func ${1:name}(${2:x: i64}) -> ${3:i64}\n    memory: noHeap\n    allow: []\n{\n    return ${4:x}\n}"), is_snippet: true },
        CompItem { label: "@abi(stable) func", kind: 15, detail: "Stable C ABI export function", doc: "Export symbol with versioned C ABI (`__attribute__((visibility(\"default\")))`).", insert: Some("@abi(stable)\nfunc ${1:exportedFn}(${2:a: i64}) -> ${3:i64}\n    memory: noHeap\n    allow: []\n{\n    return ${4:a}\n}"), is_snippet: true },
        CompItem { label: "table record", kind: 15, detail: "mulk.db ORM table template", doc: "Define a multi-tenant SQL table backed by `mulk.db` & `Muid<T>`.", insert: Some("@tenantScoped(\"${1:orgId}\")\ntable record ${2:Orders} {\n    @key id: Muid<${2:Orders}>\n    ${1:orgId}: Uuid\n    @version rev: u64 = 1\n}"), is_snippet: true },
        CompItem { label: "@systemAdmin func", kind: 15, detail: "Cross-tenant admin query", doc: "Exempt an explicit admin query from `[E0602]` `@tenantScoped` enforcement.", insert: Some("@systemAdmin\nfunc ${1:auditAll}(conn: i64) -> i64\n    memory: noHeap\n    allow: [db, fs]\n{\n    return conn.from(${2:Orders}).count()\n}"), is_snippet: true },
        CompItem { label: "record", kind: 15, detail: "record schema template", doc: "Define a stack/schema record with limits & secrets.", insert: Some("record ${1:Request} {\n    ${2:id}: ${3:Uuid}\n    ${4:port}: Port\n}"), is_snippet: true },
    ];
    for c in std_fns {
        push_comp_json(&mut items, c.label, c.kind, c.detail, c.doc, c.insert, c.is_snippet);
    }

    for kw in [
        "module", "import", "let", "var", "read", "edit", "take", "secret", "every",
        "memory", "allow", "requires", "ensures", "throws", "latest", "or", "fail", "orFail",
        "always", "onFail", "where", "if", "else", "match", "for", "in", "while", "break",
        "continue", "test", "return", "send", "to", "table", "record", "enum", "trait",
        "impl", "fn", "func", "task", "parallel", "race", "within", "supervise", "encrypt",
        "route", "endpoint", "durable", "Muid", "Uuid", "Own", "List", "Map", "Set", "TextBuf",
        "Bytes", "Lock", "ReadWrite", "Atomic", "Option", "Result", "Some", "None", "Ok", "Err",
        "noHeap", "heap", "arena", "with", "on", "true", "false",
    ] {
        push_comp_json(&mut items, kw, 14, "keyword", "Mulk language keyword", None, false);
    }

    format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","))
}

fn detect_enclosing_record_literal(text: &str, line0: usize, char0: usize) -> Option<(String, HashSet<String>)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut buf = String::new();
    let start_l = line0.saturating_sub(24);
    for (idx, line) in lines.iter().enumerate().take(line0 + 1).skip(start_l) {
        if idx == line0 {
            let pref: String = line.chars().take(char0).collect();
            buf.push_str(&pref);
        } else {
            buf.push_str(line);
            buf.push('\n');
        }
    }
    let bytes = buf.as_bytes();
    let mut depth = 0isize;
    let mut open_pos = None;
    for i in (0..bytes.len()).rev() {
        match bytes[i] {
            b'}' => depth += 1,
            b'{' => {
                if depth == 0 {
                    open_pos = Some(i);
                    break;
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    let pos = open_pos?;
    let before = buf[..pos].trim_end();
    let rec_name: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if rec_name.is_empty() || !rec_name.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
        return None;
    }
    let inside = &buf[pos + 1..];
    let mut used = HashSet::new();
    for seg in inside.split(&[',', '\n'][..]) {
        if let Some((lhs, _)) = seg.split_once(':') {
            let fld = lhs.trim();
            if !fld.is_empty() && fld.chars().all(|c| c.is_alphanumeric() || c == '_') {
                used.insert(fld.to_string());
            }
        }
    }
    Some((rec_name, used))
}

pub fn handle_hover(doc: &DocState, line0: usize, char0: usize) -> String {
    let word = word_at_position(&doc.text, line0, char0);
    if word.is_empty() {
        return "null".to_string();
    }

    let md = lookup_ast_hover(doc, &doc.module, &doc.module_docs, &word)
        .or_else(|| {
            doc.imported
                .iter()
                .enumerate()
                .find_map(|(idx, (_, imp))| {
                    let empty = ModuleDocs::default();
                    let imp_docs = doc.imported_docs.get(idx).unwrap_or(&empty);
                    lookup_ast_hover(doc, imp, imp_docs, &word)
                })
        })
        .or_else(|| builtin_hover_doc(&word).map(str::to_string));
    match md {
        Some(content) => format!(
            "{{\"contents\":{{\"kind\":\"markdown\",\"value\":\"{}\"}}}}",
            json_escape(&content)
        ),
        None => "null".to_string(),
    }
}

fn format_func_doc(f: &FuncDecl) -> String {
    let ps: Vec<String> = f
        .params
        .iter()
        .map(|p| {
            format!(
                "{}{}{}: {}",
                p.mode.map(|m| match m {
                    mulk_ast::OwnershipMode::Read => "read ",
                    mulk_ast::OwnershipMode::Edit => "edit ",
                    mulk_ast::OwnershipMode::Take => "take ",
                }).unwrap_or(""),
                if p.is_secret { "secret " } else { "" },
                p.name,
                format_type(&p.ty)
            )
        })
        .collect();
    let ret = f.return_type.as_ref().map(format_type).unwrap_or_else(|| "void".to_string());
    let caps = f.allow.as_ref().map(|a| a.join(", ")).unwrap_or_default();
    let gen = if f.type_params.is_empty() {
        String::new()
    } else {
        format!("<{}>", f.type_params.join(", "))
    };
    let where_part = if f.trait_bounds.is_empty() {
        String::new()
    } else {
        let bs: Vec<String> = f.trait_bounds.iter().map(|(tp, tr)| format!("{}: {}", tp, tr)).collect();
        format!("\n    where {}", bs.join(", "))
    };
    format!(
        "```mulk\n{}func {}{}({}) -> {}{}\n```\n* **memory:** `{}` · **allow:** `[{}]`",
        if f.abi_stable { "@abi(stable)\n" } else { "" },
        f.name,
        gen,
        ps.join(", "),
        ret,
        where_part,
        f.memory.as_deref().unwrap_or("default"),
        caps
    )
}

fn format_task_doc(t: &TaskDecl) -> String {
    let caps = t.allow.as_ref().map(|a| a.join(", ")).unwrap_or_default();
    format!(
        "```mulk\ntask {}\n```\n* **memory:** `{}` · **allow:** `[{}]` · **realtime:** `{}`",
        t.name,
        t.memory.as_deref().unwrap_or("default"),
        caps,
        t.every.is_some()
    )
}

fn format_record_doc(r: &RecordDecl) -> String {
    let fs: Vec<String> = r
        .fields
        .iter()
        .map(|f| {
            format!(
                "  {}: {}{}",
                f.name,
                if f.is_secret { "secret " } else { "" },
                format_type(&f.ty)
            )
        })
        .collect();
    format!("```mulk\nrecord {} {{\n{}\n}}\n```", r.name, fs.join("\n"))
}

fn format_enum_doc(e: &EnumDecl) -> String {
    let vs: Vec<String> = e.variants.iter().map(|v| format!("  {}", v.name)).collect();
    format!("```mulk\nenum {} {{\n{}\n}}\n```", e.name, vs.join("\n"))
}

fn format_trait_doc(tr: &TraitDecl) -> String {
    let ms: Vec<String> = tr.methods.iter().map(|m| format!("  func {}(...)", m.name)).collect();
    format!("```mulk\ntrait {} {{\n{}\n}}\n```", tr.name, ms.join("\n"))
}

fn find_local_var_doc_in_block(doc: &DocState, block: &Block, name: &str) -> Option<String> {
    for st in &block.stmts {
        match st {
            Stmt::Let {
                name: vname,
                mutable,
                is_secret,
                ty,
                value,
                ..
            } if vname == name => {
                let kind = if *mutable { "var" } else { "let" };
                let sec = if *is_secret { "secret " } else { "" };
                let t = ty
                    .as_ref()
                    .map(format_type)
                    .or_else(|| infer_expr_inlay(doc, value))
                    .unwrap_or_else(|| "inferred".to_string());
                return Some(format!(
                    "```mulk\n{} {}{}: {}\n```\n{}",
                    kind,
                    sec,
                    vname,
                    t,
                    if *is_secret {
                        "**Zero-Trust Secret:** Taint-tracked (`[E0510]`); auto-redacted by `MulkDbg` and `mulk.schema`."
                    } else {
                        "Typed local binding."
                    }
                ));
            }
            Stmt::If { then_block, else_block, .. } | Stmt::IfLet { then_block, else_block, .. } => {
                if let Some(d) = find_local_var_doc_in_block(doc, then_block, name) {
                    return Some(d);
                }
                if let Some(eb) = else_block {
                    if let Some(d) = find_local_var_doc_in_block(doc, eb, name) {
                        return Some(d);
                    }
                }
            }
            Stmt::For { var, body, .. } | Stmt::ForEach { var, body, .. } => {
                if var == name {
                    return Some(format!("```mulk\nfor {} in ...\n```\nLoop element / index variable.", var));
                }
                if let Some(d) = find_local_var_doc_in_block(doc, body, name) {
                    return Some(d);
                }
            }
            Stmt::While { body, .. }
            | Stmt::Structured { body, .. }
            | Stmt::Cleanup { body, .. }
            | Stmt::Block(body) => {
                if let Some(d) = find_local_var_doc_in_block(doc, body, name) {
                    return Some(d);
                }
            }
            _ => {}
        }
    }
    None
}

fn with_leading_doc(sig_md: String, doc_opt: Option<&str>) -> String {
    match doc_opt {
        Some(d) if !d.trim().is_empty() => format!("{}\n\n---\n\n{}", sig_md, d),
        _ => sig_md,
    }
}

fn lookup_ast_hover(doc: &DocState, module: &Module, mod_docs: &ModuleDocs, word: &str) -> Option<String> {
    for (idx, item) in module.items.iter().enumerate() {
        let item_doc = mod_docs.doc_for_item(module, idx);
        match item {
            Item::Func(f) if f.name == word => return Some(with_leading_doc(format_func_doc(f), item_doc)),
            Item::Func(f) => {
                for p in &f.params {
                    if p.name == word {
                        return Some(format!(
                            "Parameter `{}`: `{}{}`",
                            p.name,
                            if p.is_secret { "secret " } else { "" },
                            format_type(&p.ty)
                        ));
                    }
                }
                if let Some(d) = find_local_var_doc_in_block(doc, &f.body, word) {
                    return Some(d);
                }
            }
            Item::Task(t) if t.name == word => return Some(with_leading_doc(format_task_doc(t), item_doc)),
            Item::Task(t) => {
                if let Some(d) = find_local_var_doc_in_block(doc, &t.body, word) {
                    return Some(d);
                }
            }
            Item::Record(r) if r.name == word => return Some(with_leading_doc(format_record_doc(r), item_doc)),
            Item::Enum(e) if e.name == word => return Some(with_leading_doc(format_enum_doc(e), item_doc)),
            Item::Trait(tr) if tr.name == word => return Some(with_leading_doc(format_trait_doc(tr), item_doc)),
            Item::Impl(im) => {
                let owner = im.trait_name.clone().unwrap_or_else(|| im.target.name.clone());
                for m in &im.methods {
                    if m.name == word {
                        let mdoc = mod_docs.method_docs.get(&(owner, m.name.clone())).map(String::as_str);
                        return Some(with_leading_doc(format_func_doc(m), mdoc));
                    }
                    if let Some(d) = find_local_var_doc_in_block(doc, &m.body, word) {
                        return Some(d);
                    }
                }
            }
            Item::Test(t) => {
                if t.name == word {
                    return Some(format!("Native test `{}`", t.name));
                }
                if let Some(d) = find_local_var_doc_in_block(doc, &t.body, word) {
                    return Some(d);
                }
            }
            Item::Route(rt) => {
                if let Some(d) = find_local_var_doc_in_block(doc, &rt.body, word) {
                    return Some(d);
                }
            }
            _ => {}
        }
    }
    None
}

fn builtin_hover_doc(word: &str) -> Option<&'static str> {
    match word {
        "allow" => Some("**Zero-Trust Capability Declaration (`[E0501]`)**\n\nExplicitly authorizes a `task` or `func` to access capabilities like `console`, `fs`, `env`, `net`, `canBus`, `npu0`, or `radio`."),
        "noHeap" => Some("**Zero-Heap Memory Policy (`[E0401]`)**\n\nGuarantees zero `malloc`/`calloc`/`free` calls and deterministic O(1) stack/arena allocation."),
        "every" => Some("**Hard Real-Time Periodic Deadline (`[E0401]`–`[E0407]`)**\n\nEnforces bounded loops, zero recursion, zero blocking locks, and compiler-verified worst-case execution time (WCET)."),
        "secret" => Some("**Constant-Time Secret Taint (`[E0510]`)**\n\nPrevents unencrypted output sinks (`send`/`log`) and forbids secret-dependent branches or table lookups unless using constant-time `ctSelect` / `CMOV`."),
        "ctSelect" => Some("**Hardware Constant-Time Selection**\n\nLowers to branchless ARM64 `CSEL` / x86_64 `CMOVNE`; safe for `secret` conditions."),
        "loadDotEnv" => Some("**`std.core.env.loadDotEnv(path: str) -> i64`**\n\nLoads `KEY=VALUE` pairs from `.env` into process environment (existing OS vars take precedence; requires `allow: [fs, env]`)."),
        "check" => Some("**`mulk.schema.check(Record, json|form|env|wire: src) -> bool`**\n\nZero-heap compile-time boundary validator supporting JSON, URL Form, `.env`, and `MWIR:` wire frames."),
        "parse" => Some("**`mulk.schema.parse(Record, json|form|env: src) -> Record`**\n\nZero-allocation boundary parser returning a validated `record` instance (traps on validation failure)."),
        "tryParse" => Some("**`mulk.schema.tryParse(Record, json|form|env: src) -> Record?`**\n\nZero-allocation fallible boundary parser returning `Some(record)` on success or `None` on validation failure."),
        "toOpenApiSchema" => Some("**`mulk.schema.toOpenApiSchema(Record) -> str`**\n\nGenerates a static OpenAPI 3.1 schema document at compile time."),
        "matmul" => Some("**`matmul(A: Tensor<[M,K], T>, B: Tensor<[K,N], T>)`**\n\nZero-heap tensor matrix multiplication verified statically (`[E0312]`)."),
        "StaticArena" => Some("**`StaticArena<N>`**\n\nFixed-byte stack scratchpad allocator with `.alloc(bytes)`, `.remaining()`, and `.reset()`."),
        "@abi" => Some("**`@abi(stable)`**\n\nExports a function using Mulk's versioned stable C ABI with `__attribute__((visibility(\"default\")))`."),
        "Muid" => Some("**Post-Quantum `MUID-256 PQ` (`std.id`)**\n\n256-bit stack-aligned (`_Alignas(32)`), monotonic Crockford Base32 ID (`<prefix>_<52 chars>`) with CRC-16-CCITT typo check & phantom entity isolation `Muid<Record>` (`[E0308]`)."),
        "muidNewFor" => Some("**`muidNewFor(Record) -> Muid<Record>`**\n\nGenerates a 256-bit PQ monotonic MUID prefixed by `<snake_record>_` and phantom-typed to `Record`."),
        "table" => Some("**`table record Name { ... }`**\n\nDeclares a compile-time verified SQL entity in `mulk.db` supporting `@key`, `@foreign`, `@tenantScoped`, `@encrypted(.aead)`, `@version`, `@outbox`, and `dbAutoMigrate`."),
        "@tenantScoped" => Some("**`@tenantScoped(\"col\")`**\n\nEnforces multi-tenant isolation (`[E0602]`): queries must call `.scoped(to: ...)` or filter by the tenant column unless annotated `@systemAdmin`."),
        "@systemAdmin" => Some("**`@systemAdmin`**\n\nExplicitly marks a task or function as authorized for cross-tenant administration without `@tenantScoped` filtering."),
        "test" => Some("**`test \"name\" allow: [...] { ... }`**\n\nNative compile-and-run unit test executed in parallel by `mulk test`."),
        "assert" | "assertEq" => Some("**`assert(cond)` / `assertEq(actual, expected)`**\n\nZero-heap runtime verification assertions inside native `test` suites or tasks."),
        "route" | "endpoint" | "durable" => Some("**`mulk.web` Endpoint Declaration (`[E0701]`–`[E0702]`)**\n\nZero-GC capability-scoped HTTP/3 + MCP + A2A endpoint (`expose:`, `crypto:`, `within:`, `allow:`)."),
        "expose" => Some("**`expose: [.http, .mcpTool, .a2aAgent]`**\n\nProjects a route as OpenAPI 3.1 (`mulk web openapi`), MCP tool schema (`mulk web mcp`), or A2A Agent Card (`mulk web a2a`)."),
        "db" => Some("**`mulk.db` Capability (`db` / `db.only(tables: [...])`)**\n\nAuthorizes compile-time verified SQLite3 (`libsqlite3`), PG Wire v3, and Apache Arrow queries."),
        "sql" => Some("**`sql(conn, \"... \\(var) ...\") -> i64`**\n\nCompile-time verified SQL lowered cleanly to `?1, ?2` binary prepared statement binds (`[E0601]`)."),
        "dbAutoMigrate" => Some("**`dbAutoMigrate(conn, TableRecord) -> i64`**\n\nExecutes `CREATE TABLE IF NOT EXISTS ... CHECK ... FOREIGN KEY` and index DDL cleanly on SQLite3."),
        "dbInsertRecord" => Some("**`dbInsertRecord(conn, row) -> i64`**\n\nExecutes zero-injection prepared `INSERT INTO ... VALUES (?1, ...)` enforcing real FK & CHECK constraints."),
        "scoped" => Some("**`.scoped(to: tenantId)`**\n\nAttaches `@tenantScoped` WHERE isolation (`[E0602]`) to fluent `mulk.db` queries."),
        "from" | "join" | "select" | "whereIf" | "orderBy" | "limit" | "first" | "count" | "all" => Some("**`mulk.db` Fluent Query Builder Method**\n\nZero-heap stack-buffered SQL query builder checked offline (`[E0601]`–`[E0605]`) and lowered to `sqlite3_prepare_v2`."),
        "@key" => Some("**`@key`**\n\nMarks primary key column in `table record` (`PRIMARY KEY`)."),
        "@primaryKey" => Some("**`@primaryKey(col1, col2)`**\n\nDefines a composite primary key constraint on `table record`."),
        "@foreign" => Some("**`@foreign(Parent.id, onDelete: .restrict|.cascade|.setNull)`**\n\nDeclares a compile-time & runtime enforced SQL foreign key (plus phantom `Muid<Parent>` check)."),
        "@encrypted" => Some("**`@encrypted(.aead)`**\n\nEnforces ChaCha20-Poly1305 encrypted column semantics and automatic `[E0510]` secret tainting on reads."),
        "@version" => Some("**`@version rev: u64 = 1`**\n\nOptimistic concurrency revision column (returns `-2` on conflict)."),
        "@outbox" => Some("**`@outbox`**\n\nGenerates local edge WAL `_mulk_outbox` sync table automatically alongside the `table record`."),
        "@idempotent" => Some("**`@idempotent`**\n\nAuthorizes safe mutating requests over QUIC 0-RTT (`[E0702]`) and durable step replay."),
        "vecOpen" | "vecUpsert" | "vecUpsert4" | "vecSearch" | "vecBestId" | "vecBestScore" | "vecDelete" | "vecCount" | "vecGetMeta" | "vecQuantizeI8" | "vecSaveSnapshot" | "vecLoadSnapshot" | "vecHttpSearchJson" | "vecClose" => Some("**`std.db.vector` Native VectorDB Engine**\n\nZero-heap multi-dimensional embeddings (Cosine, L2, Dot), pre-filtered metadata search, Scalar Int8 quantization, Qdrant JSON dispatch & `MVEC1` binary snapshots."),
        "mongoConnect" | "mongoInsertOne" | "mongoFindOne" | "mongoUpdateOne" | "mongoDeleteOne" | "mongoCount" | "mongoCreateIndex" | "mongoEncodeOpMsgHex" | "mongoVerifyOpMsgHex" | "mongoClose" => Some("**`std.data.mongo` Zero-Heap MongoDB Client**\n\nBSON encoder + `OP_MSG` (`2013`) wire protocol + collection CRUD (`_id` deduplication, JSON attribute filters & `_v` versioning)."),
        "dynamoOpen" | "dynamoPutItem" | "dynamoPutIfAbsent" | "dynamoUpdateConditional" | "dynamoGetItem" | "dynamoQueryPkPrefix" | "dynamoDeleteItem" | "dynamoStreamPoll" | "dynamoSignSigV4" | "dynamoClose" => Some("**`std.data.dynamo` Zero-Heap DynamoDB Client**\n\nPK/SK composite partition table, `attribute_not_exists` conditional puts, optimistic revision locking, Change Streams & AWS SigV4 HMAC-SHA256 signing."),
        "webFetch" | "webFetchWithProto" | "webFetchGatewayJson" | "webFetchStatus" | "webServeHtmlOnce" | "webBuildLocalUrl" | "webUrlEncode" | "webExtractTitle" | "webHtmlToText" | "webExtractLinks" | "webRobotsAllowed" | "webResolveUrl" | "webSearchSnippet" | "webOriginReset" | "webOriginRoute" | "webOriginServeN" | "searchIndexOpen" | "searchIndexAdd" | "searchQueryBM25" | "searchQueryJson" | "searchBestUrl" | "searchBestTitle" | "searchIndexCount" | "searchIndexClose" => Some("**`std.net.websearch` Real Web Fetch & BM25 Engine**\n\nMulti-version HTTP/1.0..1.3 / h2 / h3 (`libcurl` ALPN + POSIX TCP) web fetching, RFC 9309 `robots.txt` & URL resolver, zero-heap HTML/link/snippet extraction, and Okapi BM25 full-text relevance search."),
        "muidNew" | "muidNewTyped" | "muidNewUuidV7" | "muidFrom" | "muidMask" | "muidUnmask" | "muidIsValid" | "muidTimestampMs" => Some("**`std.id` Post-Quantum `MUID-256 PQ` / `MUID-128s`**\n\nZero-heap 256-bit ChaCha20 + atomic nanosecond monotonic Crockford Base32 IDs with CRC-16 check, SHA-256 content addressing & keyed blinding."),
        "webRegisterRoute" | "webTestRequest" | "webDurableStep" | "webActorSend" | "webScittReceipt" | "webMoqPublish" | "webAlpnSelect" | "webTlsHandshake" | "webReactorOpen" | "webReactorPoll" | "webReactorBackend" | "webReactorClose" | "webServeLive" | "webProtoRegister" | "webProtoNegotiate" | "webHttpDetectVersion" | "webH2EncodeFrameHex" | "webH2DecodeFrameHex" | "webH3EncodeHeadersHex" | "webH3DecodeFrameHex" | "webDispatchVersioned" | "webReqPath" | "webReqQueryParam" | "webReqBody" => Some("**`mulk.web` Multi-Version HTTP & 7-Layer Continuum Runtime**\n\nZero-heap HTTP/1.0, 1.1, 1.2, 1.3, RFC 9113 HTTP/2 (`PRI *`/h2c/HPACK), RFC 9114 HTTP/3 (QUIC varints/QPACK/`Alt-Svc`), dynamic `HTTP/4+` protocol registry, HTML UI + query string routing, `kqueue`/`io_uring` reactor, 7 strict security headers, durable WAL steps, virtual actors, SCITT receipts & MOQT framing."),
        "jsonValidate" | "jsonStripComments" | "jsonGetStr" | "jsonGetI64" | "jsonGetF64" | "jsonGetBool" | "jsonMinify" | "ndjsonCount" | "ndjsonAt" | "tomlGetStr" | "tomlGetI64" | "tomlGetBool" | "tomlToJson" | "yamlGetStr" | "yamlGetI64" | "yamlGetBool" | "yamlToJson" | "csvRowCount" | "csvColCount" | "csvCell" | "csvCellByCol" | "csvSumColF64" | "xmlGetText" | "xmlGetAttr" | "iniGetStr" | "iniGetI64" => Some("**`std.fmt.text` Industry Text & Config Formats**\n\nZero-heap RFC 8259 JSON, JSONC/JSON5, NDJSON, TOML v1.0, YAML 1.2, RFC 4180 CSV/TSV, XML & INI parser and converters."),
        "mdToHtml" | "mdToDocumentHtml" | "mdExtractHeadingsJson" | "mdExtractCodeBlocksJson" | "mdCountWords" => Some("**`std.fmt.markdown` Native Markdown & HTML5 Preview**\n\nZero-heap GitHub-Flavored Markdown parser, XSS-safe HTML5 renderer, heading/TOC extractor, and fenced snippet extractor."),
        "mpackEncodeMap2Hex" | "mpackGetStrHex" | "mpackGetI64Hex" | "cborEncodeMap2Hex" | "cborGetStrHex" | "cborGetI64Hex" | "pbEncodeMsg3Hex" | "pbReadStrHex" | "pbReadI64Hex" | "zcPackHex" | "zcReadI64Hex" | "zcReadF64Hex" | "zcReadStrHex" => Some("**`std.fmt.bin` High-Speed Binary Wire & Zero-Copy Formats**\n\nZero-heap MessagePack, RFC 8949 CBOR, Protocol Buffers varint/ZigZag wire encoder & FlatBuffers-style `MZCF` O(1) offset frames."),
        "stPackF32Weights4Hex" | "stReadHeaderJsonHex" | "stReadF32AtHex" | "stDotF32Hex" | "colOpen" | "colAppendCsv" | "colRowCount" | "colSumF64" | "colDotF64" | "colExportArrowIpcHex" | "colVerifyArrowIpcHex" | "colClose" => Some("**`std.fmt.columnar` ML & Columnar Analytics**\n\nZero-heap HuggingFace `safetensors` IEEE-754 F32 weight packing/dot-product & CSV-to-Arrow IPC (`ARROW1`) columnar streams."),
        "webWsAcceptKey" | "webWsHandshake" | "webWsVerifyHandshake" | "webWsEncodeFrameHex" | "webWsBuildCloseHex" | "webWsDecodeFrameHex" | "webWsChannelOpen" | "webWsSendText" | "webWsRecvText" | "webWsPing" | "webWsPongCount" | "webWsClose" | "webWsListenLocal" | "webWsBoundPort" | "webWsAcceptClient" | "webWsConnectLocal" | "webWsCloseListener" => Some("**`mulk.web` Native RFC 6455 WebSocket**\n\nZero-heap FIPS 180-4 SHA-1 `Sec-WebSocket-Accept` handshake, binary frame XOR masking/unmasking (`0x1`/`0x2`/`0x8`/`0x9`/`0xA`), and live POSIX TCP loopback channels."),
        "webSseHeaders" | "webSseFormatEvent" | "webSseStreamOpen" | "webSsePublish" | "webSseStreamCount" | "webSsePollSince" | "webSseServeOnce" | "webSseFetchLocal" | "webSseStreamClose" => Some("**`mulk.web` Native Server-Sent Events (`SSE`)**\n\nZero-heap `text/event-stream` response headers, multiline `data:` framing, monotonic ring replay buffer (`Last-Event-ID`), and live POSIX TCP streaming."),
        "wrappingAdd" | "wrappingSub" | "wrappingMul" => Some("**Explicit Wrapping Integer Math**\n\nStandard `+`, `-`, and `*` trap cleanly on signed overflow. Use `wrapping*` when modular two's-complement wraparound is intentionally required."),
        "saturatingAdd" | "saturatingSub" => Some("**Explicit Saturating Integer Math**\n\nClamps at `min`/`max` integer bounds instead of trapping or wrapping."),
        "checkedAdd" | "checkedSub" | "checkedMul" | "checkedDiv" => Some("**Checked Arithmetic (`-> T?`)**\n\nReturns `some(result)` when exact, or `none()` on overflow/divide-by-zero; combine with `latest ... or` or `if let`."),
        "encrypt" | "decrypt" | "declassify" => Some("**`Sealed<T>` XChaCha20-Poly1305 AEAD & Taint Audit**\n\nSeals data with 24-byte-nonce XChaCha20-Poly1305 (`using: secret key`) and verifies Poly1305 tags in constant time. Use `declassify(expr, \"reason\")` only for explicitly audited public booleans/summaries."),
        "ctSelectU64" | "sha256Hex" | "hmacSha256Hex" | "chachaSealStr" | "chachaOpenVerifyStr" | "x25519PublicHex" | "x25519SharedHex" => Some("**`std.crypto` Constant-Time Cryptography**\n\nRFC 8439 ChaCha20-Poly1305, RFC 7748 X25519 ECDH, RFC 2104 HMAC-SHA256, FIPS 180-4 SHA-256, and branchless `ctSelectU64`."),
        "latest" | "tryRecv" | "channel" | "staticArena" => Some("**Deterministic Edge Primitives**\n\nLock-free `Channel` (`send`, `tryRecv`), stack `StaticArena<N>`, and `latest <expr> or <fallback>` ensure zero-GC predictability under deadlines."),
        "queueOpen" | "queueAdd" | "queueTakeNext" | "queueComplete" | "queueFail" => Some("**`std.data.bullmq` Priority Job Queue**\n\nZero-heap BullMQ queue backed by Redis/Valkey (`redisConnect`) with priority ordering, active tracking, retries, and failed DLQ transitions."),
        "redisConnect" | "redisSet" | "redisGet" | "redisIncr" | "redisClose" => Some("**`std.data.redis` RESP3 Client**\n\nZero-heap Redis & Valkey RESP3 key-value and atomic counter client (`allow: [net]`)."),
        "reactorOpen" | "reactorBackendName" | "reactorPollTimerMs" | "reactorClose" => Some("**`std.net.reactor` OS Event Loop**\n\nNon-blocking OS-adaptive event loop (`kqueue` on macOS, `io_uring`/`epoll` on Linux)."),
        "superviseIsolatedWorker" | "decideSupervisorAction" => Some("**`std.robot.supervisor` Fault Isolation**\n\nRuns isolated child workers across transient failures within bounded `maxRestarts` policy."),
        "ringOpen" | "ringPush" | "ringPop" | "ringClose" => Some("**`std.sync` Atomic SPSC Ring**\n\nLock-free C11 `_Atomic` single-producer/single-consumer ring buffer for low-jitter telemetry handoff."),
        "monotonicNs" | "unixMs" => Some("**`std.time.clock` Precision Timing (`allow: [clock]`)**\n\nNanosecond monotonic clock (`monotonicNs`) and Unix epoch milliseconds (`unixMs`)."),
        "quantizeBf16Bits" | "dequantizeBf16" | "dotInt8Quad" | "dotInt4Packed" | "launchAcceleratorMatmul" => Some("**`std.tensor` Mixed-Precision Edge AI Kernels**\n\nBF16 conversion, INT8/INT4 quantized dot products, and NPU/GPU accelerator matmul dispatch."),
        "signJwtHs256" | "verifyBearerToken" | "verifyJwtRsaJwk" | "verifyJwtEcP256Jwk" | "verifyOidcWithJwksJson" | "verifyOidcFromJwksUrl" => Some("**`std.net.auth` RFC 7519 JWT & OIDC/JWKS**\n\nSign/verify HS256 JWTs and verify asymmetric RS256/ES256 OIDC tokens against any standard JWKS endpoint (`libcrypto` via `dlopen`)."),
        "httpRequest" | "httpGet" | "httpPost" | "httpLastStatus" => Some("**`std.net.http` Cloud-Agnostic HTTP/1.1 & TLS 1.3 Client**\n\nGeneral-purpose HTTP/HTTPS client with timeout, chunked decoding, custom headers, and `httpLastStatus()` (`allow: [net]`)."),
        "tcpConnect" | "tlsConnect" | "sockSend" | "sockRecv" | "sockClose" => Some("**`std.net.socket` Raw TCP & TLS 1.3 Sockets**\n\nConnect, send, receive, and close TCP or TLS 1.3 SNI sockets (`allow: [net]`)."),
        "otelExportSpan" | "otelExportMetrics" => Some("**`std.net.otel` OpenTelemetry OTLP/HTTP JSON**\n\nVendor-neutral OTLP trace span and metrics exporter compatible with any OTel Collector / Jaeger / Grafana Tempo endpoint."),
        "osArgsCount" | "osArg" | "osCwd" | "osHostname" | "osPid" | "osPlatform" | "osArch" | "osSetEnv" | "osExecStatus" | "osExit" => Some("**`std.os.os` POSIX Process, CLI Args & Host Runtime**\n\nRead CLI args (`osArgsCount`, `osArg`), working directory, hostname, PID, OS/arch, update env (`allow: [env]`), and run subprocesses."),
        "fsMkdirAll" | "fsRename" | "fsListDir" => Some("**`std.fs.file` Directory & Rename Operations (`allow: [fs]`)**\n\nRecursive directory creation (`fsMkdirAll`), atomic rename (`fsRename`), and directory listing (`fsListDir`)."),
        "Own" => Some("**`Own<T>` Unique Heap Ownership (`RFC 0004`)**\n\nExplicitly owned heap box (`Own.new(val)` / `Own.free(p)`). Compiler enforces single-owner non-alias rules, use-after-free rejection (`[E0301]`), loop-free safety, and auto-deref (`p.field`). Free inside `always { ... }`."),
        "always" => Some("**`always { ... }` Guaranteed LIFO Scope Cleanup**\n\nRuns deterministically on every exit path from the enclosing block (return, fallthrough, or error) in reverse declaration order."),
        "onFail" => Some("**`onFail { ... }` Error-Path Cleanup**\n\nExecutes rollback/audit logic only when leaving a `throws`/`or fail` scope due to an error."),
        "heap" => Some("**Explicit Dynamic Heap Mode (`memory: heap`)**\n\nEnables `Own<T>`, `List<T>`, `Map<K, V>`, `Set<T>`, `TextBuf`, `Lock<T>`, and `ReadWrite<T>` for server/cloud/CLI tasks."),
        "arena" => Some("**Request-Scoped Bump Arena (`memory: arena`)**\n\nAllocates short-lived request/tick objects inside a scoped bump arena reset automatically on exit."),
        "List" => Some("**`List<T>` Dynamic Vector (`memory: heap`, `RFC 0006`)**\n\nGrowable typed sequence (`List.new()`, `.push`, `.get`, `.set`, `.remove`, `.len`, `for item in list`) with runtime bounds traps and `[E0303]` parallel data-race protection."),
        "Map" => Some("**`Map<K, V>` Hash Map (`memory: heap`, `RFC 0006`)**\n\nTyped hash map (`Map.new()`, `.set`, `.get`, `.contains`, `.remove`, `.keys`, `.values`, `.len`) preserving `[E0510]` secret taint on values."),
        "Set" => Some("**`Set<T>` Unique Set (`memory: heap`, `RFC 0006`)**\n\nDeduplicated hash set (`Set.new()`, `.add`, `.contains`, `.remove`, `.len`, `for item in set`)."),
        "TextBuf" | "Text" => Some("**`Text.new()` / `TextBuf` Growable String (`memory: heap`)**\n\nMutable UTF-8 builder (`.push`, `.asStr()`, `.clear`, `.toBytes()`). Dangling `.asStr()` views are caught cleanly (`[E0302]`)."),
        "Lock" | "ReadWrite" | "Atomic" => Some("**Safe Shared State (`RFC 0006`)**\n\n`Lock<T>` (`withLock`/`update`), `ReadWrite<T>` (`withRead`/`withWrite`), and lock-free C11 `Atomic<T>` (`add`/`swap`/`compareExchange` allowed in `noHeap` & `realtime`)."),
        "where" | "Order" | "Compare" | "Equal" | "Hash" | "Show" => Some("**Trait Bounds (`where T: Bound`)**\n\nCompile-time verified generic constraint (`[E0318]`). Built-in traits include `Order`, `Compare`, `Equal`, `Hash`, `Show`, plus user `trait` definitions."),
        "Option" | "Result" | "Some" | "None" | "Ok" | "Err" => Some("**Boxed Generic Sum Types (`Option<T>`, `Result<T, E>`)**\n\nExhaustively pattern-matched with `match`, `if let`, or `latest ... or` (`[E0314]`)."),
        "TempC" | "TempF" | "DeltaC" | "Kelvin" | "degC" | "degF" => Some("**Affine Temperature Units (`RFC 0002`, `P2-7`)**\n\nPrevents mixing absolute temperatures (`TempC` °C, `TempF` °F, `Kelvin` K) with relative differences (`DeltaC` Δ°C, `[E0311]`), and displays formatted units on `console`."),
        "gpu0" => Some("**GPU Accelerator Capability (`allow: [gpu0]`)**\n\nAuthorizes kernel dispatch to `--emit-ptx` CUDA / `--emit-spirv` Vulkan compute targets."),
        "@wcet" => Some("**`@wcet(ns: N)` Real-Time FFI Bound (`RFC 0003`)**\n\nDeclares the worst-case execution time budget on a user `import c \"header.h\"` called from `every:` real-time tasks (`[E0407]`)."),
        "rtTicks" | "rtP99JitterNs" | "rtElapsedNs" | "rtOverruns" | "rtLastJitterNs" => Some("**Hard Real-Time Scheduler Telemetry**\n\nZero-heap instrumentation inside `every:` periodic tasks returning monotonic tick counts (`rtTicks`), live p99 wakeup jitter (`rtP99JitterNs`), elapsed ns (`rtElapsedNs`), overrun count (`rtOverruns`), and last tick jitter (`rtLastJitterNs`)."),
        "withinOk" | "raceWinner" | "raceCancelled" | "superviseRestarts" => Some("**Structured Concurrency Telemetry**\n\nInspect enclosing deadline status (`withinOk`), `race` winner index / cancellation flag (`raceWinner`, `raceCancelled`), and `supervise` restart count (`superviseRestarts`)."),
        "lockMemory" | "unlockMemory" | "setFifoPriority" | "pinCpu" => Some("**`std.robot.realtime` Deterministic OS Controls**\n\nReturns `0` on success or negative `-errno` (`-ENOTSUP = -45` on macOS for memory locking / Apple Silicon CPU pinning; `THREAD_TIME_CONSTRAINT_POLICY` active on macOS `setFifoPriority`)."),
        "sha3Digest256Hex" | "fips202SelfTest" | "mlkem768SelfTest" | "mlkem768DeriveShared" | "mldsa65SelfTest" | "mldsa65SignVerify" | "mldsa65SignDigest" | "mlkem768KeyGen" | "mlkem768Encaps" | "mlkem768Decaps" | "mldsa65KeyGen" | "mldsa65Sign" | "mldsa65Verify" | "pqBytesCtEq" | "MlKem768KeyPair" | "MlKem768Encapsulation" | "MlDsa65KeyPair" => Some("**`std.crypto.pq` Post-Quantum Cryptography (`P1-44` / `P1-45`)**\n\nConstant-time zero-heap ISO C17 (`-DMULK_NO_HEAP`) NIST FIPS 202 (SHA3/SHAKE), FIPS 203 `ML-KEM-768`, and branchless FIPS 204 `ML-DSA-65`, including OS-CSPRNG `Bytes`-based APIs with `throws(str)` and `secret` tainting."),
        "toKelvin" | "toCelsius" => Some("**Affine Temperature Conversions (`RFC 0002`, `[E0311]`)**\n\n`toKelvin(t)` converts `TempC`/`TempF` to `Kelvin`; `toCelsius(t)` extracts Celsius scalar `f64`."),
        "Bytes" => Some("**`Bytes` Mutable Zero-GC Byte Buffer**\n\nSupports `.addByte(0..255)`, `.addStr(s)`, `.get(i)`, `.set(i, b)`, `.len()`, and HKDF-SHA256 `encrypt(..., using: Bytes)` / `std.crypto.pq` keys."),
        _ => None,
    }
}

pub fn handle_definition(doc: &DocState, line0: usize, char0: usize) -> String {
    let word = word_at_position(&doc.text, line0, char0);
    if word.is_empty() {
        return "null".to_string();
    }
    if let Some(span) = find_definition_span(&doc.module, &word) {
        return format!(
            "{{\"uri\":\"{}\",\"range\":{}}}",
            json_escape(&doc.uri),
            span_to_range_json(span)
        );
    }
    for (imp_uri, imp_mod) in &doc.imported {
        if let Some(span) = find_definition_span(imp_mod, &word) {
            return format!(
                "{{\"uri\":\"{}\",\"range\":{}}}",
                json_escape(imp_uri),
                span_to_range_json(span)
            );
        }
    }
    "null".to_string()
}

fn find_var_span_in_block(block: &Block, word: &str) -> Option<Span> {
    for st in &block.stmts {
        match st {
            Stmt::Let { name, span, .. } if name == word => return Some(*span),
            Stmt::If { then_block, else_block, .. } | Stmt::IfLet { then_block, else_block, .. } => {
                if let Some(s) = find_var_span_in_block(then_block, word) {
                    return Some(s);
                }
                if let Some(eb) = else_block {
                    if let Some(s) = find_var_span_in_block(eb, word) {
                        return Some(s);
                    }
                }
            }
            Stmt::For { body, .. }
            | Stmt::ForEach { body, .. }
            | Stmt::While { body, .. }
            | Stmt::Structured { body, .. }
            | Stmt::Cleanup { body, .. }
            | Stmt::Block(body) => {
                if let Some(s) = find_var_span_in_block(body, word) {
                    return Some(s);
                }
            }
            _ => {}
        }
    }
    None
}

fn find_definition_span(module: &Module, word: &str) -> Option<Span> {
    for item in &module.items {
        match item {
            Item::Func(f) => {
                if f.name == word {
                    return Some(f.span);
                }
                for p in &f.params {
                    if p.name == word {
                        return Some(p.span);
                    }
                }
                if let Some(s) = find_var_span_in_block(&f.body, word) {
                    return Some(s);
                }
            }
            Item::Task(t) => {
                if t.name == word {
                    return Some(t.span);
                }
                if let Some(s) = find_var_span_in_block(&t.body, word) {
                    return Some(s);
                }
            }
            Item::Record(r) if r.name == word => return Some(r.span),
            Item::Enum(e) if e.name == word => return Some(e.span),
            Item::Trait(tr) if tr.name == word => return Some(tr.span),
            Item::Impl(im) => {
                for m in &im.methods {
                    if m.name == word {
                        return Some(m.span);
                    }
                    for p in &m.params {
                        if p.name == word {
                            return Some(p.span);
                        }
                    }
                    if let Some(s) = find_var_span_in_block(&m.body, word) {
                        return Some(s);
                    }
                }
            }
            Item::Test(t) => {
                if let Some(s) = find_var_span_in_block(&t.body, word) {
                    return Some(s);
                }
            }
            Item::Route(rt) => {
                if let Some(s) = find_var_span_in_block(&rt.body, word) {
                    return Some(s);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn handle_document_symbols(doc: &DocState) -> String {
    let mut syms = Vec::new();
    for item in &doc.module.items {
        match item {
            Item::Task(t) => {
                let r = span_to_range_json(t.span);
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"task ({})\",\"kind\":12,\"range\":{},\"selectionRange\":{}}}",
                    json_escape(&t.name),
                    json_escape(t.memory.as_deref().unwrap_or("default")),
                    r,
                    r
                ));
            }
            Item::Func(f) => {
                let r = span_to_range_json(f.span);
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"func\",\"kind\":12,\"range\":{},\"selectionRange\":{}}}",
                    json_escape(&f.name),
                    r,
                    r
                ));
            }
            Item::Record(rec) => {
                let r = span_to_range_json(rec.span);
                let children: Vec<String> = rec
                    .fields
                    .iter()
                    .map(|fld| {
                        let fr = span_to_range_json(fld.span);
                        format!(
                            "{{\"name\":\"{}\",\"detail\":\"{}\",\"kind\":8,\"range\":{},\"selectionRange\":{}}}",
                            json_escape(&fld.name),
                            json_escape(&format_type(&fld.ty)),
                            fr,
                            fr
                        )
                    })
                    .collect();
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"record\",\"kind\":23,\"range\":{},\"selectionRange\":{},\"children\":[{}]}}",
                    json_escape(&rec.name),
                    r,
                    r,
                    children.join(",")
                ));
            }
            Item::Enum(e) => {
                let r = span_to_range_json(e.span);
                let children: Vec<String> = e
                    .variants
                    .iter()
                    .map(|v| {
                        let vr = span_to_range_json(v.span);
                        format!(
                            "{{\"name\":\"{}\",\"kind\":22,\"range\":{},\"selectionRange\":{}}}",
                            json_escape(&v.name),
                            vr,
                            vr
                        )
                    })
                    .collect();
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"enum\",\"kind\":10,\"range\":{},\"selectionRange\":{},\"children\":[{}]}}",
                    json_escape(&e.name),
                    r,
                    r,
                    children.join(",")
                ));
            }
            Item::Trait(tr) => {
                let r = span_to_range_json(tr.span);
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"trait\",\"kind\":11,\"range\":{},\"selectionRange\":{}}}",
                    json_escape(&tr.name),
                    r,
                    r
                ));
            }
            Item::Impl(im) => {
                let r = span_to_range_json(im.span);
                let name = im
                    .trait_name
                    .as_ref()
                    .map(|tn| format!("{} for {}", tn, format_type(&im.target)))
                    .unwrap_or_else(|| format_type(&im.target));
                let children: Vec<String> = im
                    .methods
                    .iter()
                    .map(|m| {
                        let mr = span_to_range_json(m.span);
                        format!(
                            "{{\"name\":\"{}\",\"detail\":\"method\",\"kind\":6,\"range\":{},\"selectionRange\":{}}}",
                            json_escape(&m.name),
                            mr,
                            mr
                        )
                    })
                    .collect();
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"impl\",\"kind\":5,\"range\":{},\"selectionRange\":{},\"children\":[{}]}}",
                    json_escape(&name),
                    r,
                    r,
                    children.join(",")
                ));
            }
            Item::Test(t) => {
                let r = span_to_range_json(t.span);
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"test\",\"kind\":12,\"range\":{},\"selectionRange\":{}}}",
                    json_escape(&t.name),
                    r,
                    r
                ));
            }
            Item::Route(rt) => {
                let r = span_to_range_json(rt.span);
                let label = format!("{} {}", rt.method, rt.path);
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"route\",\"kind\":12,\"range\":{},\"selectionRange\":{}}}",
                    json_escape(&label),
                    r,
                    r
                ));
            }
        }
    }
    format!("[{}]", syms.join(","))
}

pub fn handle_formatting(doc: &DocState) -> String {
    let sf = SourceFile::new(0, &doc.uri, &doc.text);
    let formatted = format_module(&sf, &doc.module);
    if formatted == doc.text {
        return "[]".to_string();
    }
    let line_count = doc.text.lines().count();
    let end_line = if doc.text.ends_with('\n') { line_count } else { line_count.saturating_sub(1) };
    let last_col = doc.text.lines().last().map(|l| l.chars().count()).unwrap_or(0);
    format!(
        "[{{\"range\":{{\"start\":{{\"line\":0,\"character\":0}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":\"{}\"}}]",
        end_line.max(line_count),
        last_col,
        json_escape(&formatted)
    )
}

pub fn handle_code_actions(doc: &DocState) -> String {
    let mut actions = Vec::new();
    let lines: Vec<&str> = doc.text.lines().collect();
    for d in doc.diags.iter().filter(|d| d.span.file_id == 0) {
        if d.severity == Severity::Error && d.code == "E0501" {
            if let Some(cap_start) = d.message.rfind("undeclared capability `") {
                let rest = &d.message[cap_start + "undeclared capability `".len()..];
                if let Some(cap) = rest.split('`').next() {
                    let diag_line0 = d.span.line.saturating_sub(1).min(lines.len().saturating_sub(1));
                    // Search upward from the error line for the enclosing declaration's `allow: [...]`
                    let mut target_allow: Option<(usize, usize, String)> = None;
                    for line_idx in (0..=diag_line0).rev() {
                        let line = lines[line_idx];
                        if let Some(bracket_pos) = line.find("allow: [") {
                            let after = &line[bracket_pos + "allow: [".len()..];
                            if let Some(close_rel) = after.find(']') {
                                let insert_col = bracket_pos + "allow: [".len() + close_rel;
                                let existing = after[..close_rel].trim();
                                let new_txt = if existing.is_empty() {
                                    cap.to_string()
                                } else {
                                    format!(", {}", cap)
                                };
                                target_allow = Some((line_idx, insert_col, new_txt));
                                break;
                            }
                        }
                    }
                    if target_allow.is_none() {
                        // Case B: Enclosing `func` lacks an `allow: [...]` clause altogether -> insert `allow: [cap]` before `{`.
                        for line_idx in (0..=diag_line0).rev() {
                            let t = lines[line_idx].trim_start();
                            if t.starts_with("func ") || t.starts_with("task ") || t.starts_with("test ") {
                                let indent: String = lines[line_idx].chars().take_while(|c| c.is_whitespace()).collect();
                                for (brace_l, b_line) in lines.iter().enumerate().take(lines.len().min(line_idx + 8)).skip(line_idx) {
                                    if b_line.trim_start().starts_with('{') {
                                        actions.push(format!(
                                            "{{\"title\":\"Quick Fix: Add `allow: [{}]` to enclosing signature\",\"kind\":\"quickfix\",\"edit\":{{\"changes\":{{\"{}\":[{{\"range\":{{\"start\":{{\"line\":{},\"character\":0}},\"end\":{{\"line\":{},\"character\":0}}}},\"newText\":\"{}    allow: [{}]\\n\"}}]}}}}}}",
                                            json_escape(cap),
                                            json_escape(&doc.uri),
                                            brace_l,
                                            brace_l,
                                            json_escape(&indent),
                                            json_escape(cap)
                                        ));
                                        break;
                                    }
                                }
                                break;
                            }
                        }
                    }
                    if let Some((line_idx, insert_col, new_txt)) = target_allow {
                        actions.push(format!(
                            "{{\"title\":\"Quick Fix: Add `{}` to `allow: [...]`\",\"kind\":\"quickfix\",\"edit\":{{\"changes\":{{\"{}\":[{{\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":\"{}\"}}]}}}}}}",
                            json_escape(cap),
                            json_escape(&doc.uri),
                            line_idx,
                            insert_col,
                            line_idx,
                            insert_col,
                            json_escape(&new_txt)
                        ));
                    }
                }
            }
        } else if d.severity == Severity::Error && d.code == "E0602" {
            let diag_line0 = d.span.line.saturating_sub(1);
            for line_idx in (0..=diag_line0.min(lines.len().saturating_sub(1))).rev() {
                let t = lines[line_idx].trim_start();
                if t.starts_with("func ") || t.starts_with("task ") {
                    let indent: String = lines[line_idx].chars().take_while(|c| c.is_whitespace()).collect();
                    actions.push(format!(
                        "{{\"title\":\"Quick Fix: Mark enclosing function `@systemAdmin` (cross-tenant exempt)\",\"kind\":\"quickfix\",\"edit\":{{\"changes\":{{\"{}\":[{{\"range\":{{\"start\":{{\"line\":{},\"character\":0}},\"end\":{{\"line\":{},\"character\":0}}}},\"newText\":\"{}@systemAdmin\\n\"}}]}}}}}}",
                        json_escape(&doc.uri),
                        line_idx,
                        line_idx,
                        json_escape(&indent)
                    ));
                    break;
                }
            }
        } else if d.severity == Severity::Error && (d.code == "E0401" || d.code == "E0404") {
            let diag_line0 = d.span.line.saturating_sub(1).min(lines.len().saturating_sub(1));
            let mut is_realtime = false;
            for line_idx in (0..=diag_line0).rev() {
                let t = lines[line_idx].trim_start();
                if t.starts_with("every:") {
                    is_realtime = true;
                    break;
                }
                if t.starts_with("func ") || t.starts_with("task ") || t.starts_with("route ") {
                    break;
                }
            }
            if !is_realtime {
                for line_idx in (0..=diag_line0).rev() {
                    let line = lines[line_idx];
                    if let Some(pos) = line.find("memory: noHeap") {
                        actions.push(format!(
                            "{{\"title\":\"Quick Fix: Switch enclosing header to `memory: heap` (allows Own/containers/Lock)\",\"kind\":\"quickfix\",\"edit\":{{\"changes\":{{\"{}\":[{{\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":\"memory: heap\"}}]}}}}}}",
                            json_escape(&doc.uri),
                            line_idx,
                            pos,
                            line_idx,
                            pos + "memory: noHeap".len()
                        ));
                        break;
                    }
                    let t = line.trim_start();
                    if t.starts_with("func ") || t.starts_with("task ") {
                        break;
                    }
                }
            }
        } else if d.severity == Severity::Error
            && d.code == "E0407"
            && (d.message.contains("@wcet")
                || d.message.contains("FFI")
                || d.message.contains("import"))
        {
            for (line_idx, line) in lines.iter().enumerate() {
                let t = line.trim_start();
                if t.starts_with("import c \"") && !line.contains("@wcet(") {
                    let indent = line.len().saturating_sub(t.len());
                    actions.push(format!(
                        "{{\"title\":\"Quick Fix: Annotate `import c` with `@wcet(ns: 1000)`\",\"kind\":\"quickfix\",\"edit\":{{\"changes\":{{\"{}\":[{{\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":\"@wcet(ns: 1000) \"}}]}}}}}}",
                        json_escape(&doc.uri),
                        line_idx,
                        indent,
                        line_idx,
                        indent
                    ));
                    break;
                }
            }
        } else if d.severity == Severity::Error && d.code == "E0510" {
            let diag_line0 = d.span.line.saturating_sub(1);
            if let Some(line) = lines.get(diag_line0) {
                let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                actions.push(format!(
                    "{{\"title\":\"Quick Fix: Audit non-secret summary with `declassify(..., \\\"reason\\\")`\",\"kind\":\"quickfix\",\"edit\":{{\"changes\":{{\"{}\":[{{\"range\":{{\"start\":{{\"line\":{},\"character\":0}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":\"{}// Audited boundary\\n{}let safe_val = declassify(secret_expr, \\\"audited summary\\\")\"}}]}}}}}}",
                    json_escape(&doc.uri),
                    diag_line0,
                    diag_line0,
                    line.len(),
                    json_escape(&indent),
                    json_escape(&indent)
                ));
            }
        } else if d.severity == Severity::Error && d.code == "E0402" {
            let diag_line0 = d.span.line.saturating_sub(1);
            if let Some(line) = lines.get(diag_line0) {
                if let Some(wpos) = line.find("while ") {
                    let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                    actions.push(format!(
                        "{{\"title\":\"Quick Fix: Replace unbounded `while` with bounded `for _i in 0..<1000` (WCET safe)\",\"kind\":\"quickfix\",\"edit\":{{\"changes\":{{\"{}\":[{{\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":\"for _i in 0..<1000 {{\"}}]}}}}}}",
                        json_escape(&doc.uri),
                        diag_line0,
                        indent.len().min(wpos),
                        diag_line0,
                        line.len()
                    ));
                }
            }
        } else if d.severity == Severity::Error && d.code == "E0314" {
            let diag_line0 = d.span.line.saturating_sub(1);
            if let Some(line) = lines.get(diag_line0) {
                let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                actions.push(format!(
                    "{{\"title\":\"Quick Fix: Add exhaustive wildcard fallback arm `_ => {{}}`\",\"kind\":\"quickfix\",\"edit\":{{\"changes\":{{\"{}\":[{{\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":\"{}\\n{}    _ => {{}}\"}}]}}}}}}",
                    json_escape(&doc.uri),
                    diag_line0,
                    line.len(),
                    diag_line0,
                    line.len(),
                    json_escape(line),
                    json_escape(&indent)
                ));
            }
        } else if d.severity == Severity::Error && d.code == "E0311" {
            let diag_line0 = d.span.line.saturating_sub(1);
            if let Some(line) = lines.get(diag_line0) {
                if let Some(c0) = line.find('=') {
                    let after = &line[c0 + 1..].trim();
                    actions.push(format!(
                        "{{\"title\":\"Quick Fix: Convert temperature cleanly via `toKelvin(...)`\",\"kind\":\"quickfix\",\"edit\":{{\"changes\":{{\"{}\":[{{\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":\" toKelvin({})\"}}]}}}}}}",
                        json_escape(&doc.uri),
                        diag_line0,
                        c0 + 1,
                        diag_line0,
                        line.len(),
                        json_escape(after)
                    ));
                }
            }
        }
    }
    // Source Organize & Sort Imports action
    let import_lines: Vec<(usize, &str)> = lines
        .iter()
        .enumerate()
        .filter_map(|(idx, ln)| {
            let tr = ln.trim();
            if tr.starts_with("import ") {
                Some((idx, tr))
            } else {
                None
            }
        })
        .collect();
    if import_lines.len() >= 2 {
        let contiguous = import_lines
            .windows(2)
            .all(|w| w[1].0 == w[0].0 + 1);
        if contiguous {
            let first_l = import_lines[0].0;
            let last_l = import_lines.last().unwrap().0;
            let mut sorted: Vec<String> = import_lines.iter().map(|(_, s)| s.to_string()).collect();
            sorted.sort_by_key(|s| {
                let tier = if s.starts_with("import c ") {
                    4
                } else if s.starts_with("import hal") {
                    3
                } else if s.starts_with("import mulk.") {
                    2
                } else if s.starts_with("import std.") {
                    1
                } else {
                    0
                };
                (tier, s.clone())
            });
            sorted.dedup();
            let orig: Vec<&str> = import_lines.iter().map(|(_, s)| *s).collect();
            if sorted.iter().map(String::as_str).collect::<Vec<_>>() != orig {
                let replacement = sorted.join("\n");
                let last_len = lines[last_l].len();
                actions.push(format!(
                    "{{\"title\":\"Source: Organize & Sort Imports\",\"kind\":\"source.organizeImports\",\"edit\":{{\"changes\":{{\"{}\":[{{\"range\":{{\"start\":{{\"line\":{},\"character\":0}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":\"{}\"}}]}}}}}}",
                    json_escape(&doc.uri),
                    first_l,
                    last_l,
                    last_len,
                    json_escape(&replacement)
                ));
            }
        }
    }

    format!("[{}]", actions.join(","))
}


fn find_call_context(prefix: &str) -> Option<(String, usize)> {
    let chars: Vec<char> = prefix.chars().collect();
    let mut depth = 0isize;
    let mut commas = 0usize;
    let mut in_str = false;
    let mut escaped = false;
    let mut paren_idx = None;
    for (i, &c) in chars.iter().enumerate() {
        if in_str {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '(' => depth += 1,
            ')' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            ',' if depth == 1 => commas += 1,
            _ => {}
        }
        let _ = i;
    }
    // Walk backwards to locate the innermost unmatched `(`
    let mut back_depth = 0isize;
    let mut i = chars.len();
    let mut active_commas = 0usize;
    let _ = commas;
    while i > 0 {
        i -= 1;
        let c = chars[i];
        match c {
            ')' | ']' => back_depth += 1,
            '(' | '[' => {
                if back_depth == 0 {
                    if c == '(' {
                        paren_idx = Some(i);
                        break;
                    }
                } else {
                    back_depth -= 1;
                }
            }
            ',' if back_depth == 0 => active_commas += 1,
            _ => {}
        }
    }
    let open_pos = paren_idx?;
    let mut name_start = open_pos;
    while name_start > 0
        && (chars[name_start - 1].is_alphanumeric() || chars[name_start - 1] == '_')
    {
        name_start -= 1;
    }
    let fn_name: String = chars[name_start..open_pos].iter().collect();
    if fn_name.is_empty() {
        None
    } else {
        Some((fn_name, active_commas))
    }
}

fn format_func_signature_parts(f: &FuncDecl) -> (String, Vec<String>, String) {
    let params: Vec<String> = f
        .params
        .iter()
        .map(|p| {
            format!(
                "{}{}{}: {}",
                p.mode
                    .map(|m| match m {
                        mulk_ast::OwnershipMode::Read => "read ",
                        mulk_ast::OwnershipMode::Edit => "edit ",
                        mulk_ast::OwnershipMode::Take => "take ",
                    })
                    .unwrap_or(""),
                if p.is_secret { "secret " } else { "" },
                p.name,
                format_type(&p.ty)
            )
        })
        .collect();
    let ret = f
        .return_type
        .as_ref()
        .map(format_type)
        .unwrap_or_else(|| "void".to_string());
    let label = format!("func {}({}) -> {}", f.name, params.join(", "), ret);
    let doc = format!(
        "memory: `{}` · allow: `[{}]`",
        f.memory.as_deref().unwrap_or("default"),
        f.allow.as_ref().map(|a| a.join(", ")).unwrap_or_default()
    );
    (label, params, doc)
}

fn find_signature_in_module(module: &Module, fn_name: &str) -> Option<(String, Vec<String>, String)> {
    for item in &module.items {
        match item {
            Item::Func(f) if f.name == fn_name => return Some(format_func_signature_parts(f)),
            Item::Impl(im) => {
                for m in &im.methods {
                    if m.name == fn_name {
                        return Some(format_func_signature_parts(m));
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn builtin_signature(fn_name: &str) -> Option<(&'static str, Vec<&'static str>, &'static str)> {
    match fn_name {
        "encrypt" => Some(("encrypt(value: T, using: secret key: str) -> Sealed<T>", vec!["value: T", "using: secret key: str"], "Seal value with 24-byte-nonce XChaCha20-Poly1305 AEAD.")),
        "decrypt" => Some(("decrypt(sealed: Sealed<T>, using: secret key: str) -> T", vec!["sealed: Sealed<T>", "using: secret key: str"], "Verify Poly1305 tag & decrypt Sealed<T> in constant time.")),
        "declassify" => Some(("declassify(expr: secret T, reason: str) -> T", vec!["expr: secret T", "reason: str"], "Explicitly audit declassification of a non-secret summary.")),
        "ctSelectU64" => Some(("ctSelectU64(cond: u64, a: u64, b: u64) -> u64", vec!["cond: u64", "a: u64", "b: u64"], "Branchless constant-time selection safe on secret flags.")),
        "wrappingAdd" | "saturatingAdd" | "checkedAdd" => Some(("math(a: T, b: T) -> T", vec!["a: T", "b: T"], "Explicit overflow arithmetic helper.")),
        "dbOpenSqlite" => Some(("dbOpenSqlite(path: str) -> i64", vec!["path: str"], "Open embedded libsqlite3 connection (`\":memory:\"` supported).")),
        "dbAutoMigrate" => Some(("dbAutoMigrate(conn: i64, TableRecord) -> i64", vec!["conn: i64", "TableRecord"], "Create SQLite table, CHECKs, foreign keys & @outbox DDL.")),
        "dbInsertRecord" => Some(("dbInsertRecord(conn: i64, row: TableRecord) -> i64", vec!["conn: i64", "row: TableRecord"], "Insert record cleanly via sqlite3_prepare_v2 parameter binding.")),
        "dbSealEncryptedCol" => Some(("dbSealEncryptedCol(keyHex: str, nonceHex: str, plaintext: str) -> str", vec!["keyHex: str", "nonceHex: str", "plaintext: str"], "AEAD-encrypt @encrypted(.aead) column value.")),
        "dbVerifyEncryptedCol" => Some(("dbVerifyEncryptedCol(keyHex: str, nonceHex: str, sealedHex: str, expected: str) -> bool", vec!["keyHex: str", "nonceHex: str", "sealedHex: str", "expected: str"], "Verify authenticated @encrypted(.aead) column value.")),
        "sql" => Some(("sql(conn: i64, queryTemplate: str) -> i64", vec!["conn: i64", "queryTemplate: str"], "Compile-time verified SQL template lowered to ?1, ?2 prepared binds.")),
        "queueOpen" => Some(("queueOpen(name: str, redisConn: i64) -> i64", vec!["name: str", "redisConn: i64"], "Open BullMQ priority queue backed by Redis/Valkey.")),
        "queueAdd" => Some(("queueAdd(queue: i64, jobName: str, payloadJson: str, priority: i64) -> i64", vec!["queue: i64", "jobName: str", "payloadJson: str", "priority: i64"], "Enqueue a BullMQ job (lower priority number runs first).")),
        "queueComplete" => Some(("queueComplete(queue: i64, jobId: i64) -> i64", vec!["queue: i64", "jobId: i64"], "Mark active BullMQ job completed (returns 1).")),
        "queueFail" => Some(("queueFail(queue: i64, jobId: i64, maxAttempts: i64) -> i64", vec!["queue: i64", "jobId: i64", "maxAttempts: i64"], "Retry job or transition to failed DLQ once maxAttempts is reached.")),
        "redisConnect" => Some(("redisConnect(url: str) -> i64", vec!["url: str"], "Connect to Redis or Valkey RESP3 endpoint.")),
        "redisSet" => Some(("redisSet(conn: i64, key: str, value: str) -> i64", vec!["conn: i64", "key: str", "value: str"], "Set key in Redis/Valkey (returns 1).")),
        "vecOpen" => Some(("vecOpen(collection: str, dims: i64, metric: str) -> i64", vec!["collection: str", "dims: i64", "metric: str"], "Open VectorDB collection (cosine, l2, or dot).")),
        "vecUpsert4" => Some(("vecUpsert4(col: i64, id: str, metadataJson: str, v0: f64, v1: f64, v2: f64, v3: f64) -> i64", vec!["col: i64", "id: str", "metadataJson: str", "v0: f64", "v1: f64", "v2: f64", "v3: f64"], "Insert/update 4D vector embedding + metadata.")),
        "vecSearch" => Some(("vecSearch(col: i64, queryCsv: str, topK: i64, filterKey: str, filterVal: str) -> str", vec!["col: i64", "queryCsv: str", "topK: i64", "filterKey: str", "filterVal: str"], "Pre-filtered top-K vector search.")),
        "dynamoPutIfAbsent" => Some(("dynamoPutIfAbsent(table: i64, pk: str, sk: str, attrsJson: str) -> i64", vec!["table: i64", "pk: str", "sk: str", "attrsJson: str"], "Conditional DynamoDB insert rejecting duplicates (-2).")),
        "dynamoSignSigV4" => Some(("dynamoSignSigV4(secret secretKey: str, dateYyyymmdd: str, region: str, targetOp: str, payloadJson: str) -> str", vec!["secret secretKey: str", "dateYyyymmdd: str", "region: str", "targetOp: str", "payloadJson: str"], "Compute AWS SigV4 HMAC-SHA256 signature.")),
        "webRegisterRoute" => Some(("webRegisterRoute(method: str, pattern: str, status: i64, body: str) -> i64", vec!["method: str", "pattern: str", "status: i64", "body: str"], "Register mulk.web HTTP route.")),
        "webSsePublish" => Some(("webSsePublish(streamId: i64, eventName: str, data: str, retryMs: i64) -> i64", vec!["streamId: i64", "eventName: str", "data: str", "retryMs: i64"], "Publish SSE event into replay ring buffer.")),
        "signJwtHs256" => Some(("signJwtHs256(hdrJson: str, payloadJson: str, secret key: str) -> str", vec!["hdrJson: str", "payloadJson: str", "secret key: str"], "Sign RFC 7519 HS256 JWT token.")),
        "verifyBearerToken" => Some(("verifyBearerToken(token: str, secret key: str) -> i64", vec!["token: str", "secret key: str"], "Verify HS256 JWT bearer token (returns 1 if valid).")),
        "verifyOidcFromJwksUrl" => Some(("verifyOidcFromJwksUrl(token: str, jwksUrl: str, expectedIss: str, expectedAud: str) -> i64", vec!["token: str", "jwksUrl: str", "expectedIss: str", "expectedAud: str"], "Verify RS256/ES256 OIDC JWT against JWKS URL (returns 1 if valid).")),
        "httpGet" => Some(("httpGet(url: str) -> str", vec!["url: str"], "HTTP/HTTPS GET request.")),
        "httpPost" => Some(("httpPost(url: str, contentType: str, body: str) -> str", vec!["url: str", "contentType: str", "body: str"], "HTTP/HTTPS POST request.")),
        "httpRequest" => Some(("httpRequest(method: str, url: str, extraHeaders: str, body: str) -> str", vec!["method: str", "url: str", "extraHeaders: str", "body: str"], "HTTP/HTTPS custom method request.")),
        "tcpConnect" => Some(("tcpConnect(host: str, port: i64) -> i64", vec!["host: str", "port: i64"], "Open non-blocking TCP socket handle.")),
        "tlsConnect" => Some(("tlsConnect(host: str, port: i64) -> i64", vec!["host: str", "port: i64"], "Open TLS 1.3 socket handle with SNI.")),
        "otelExportSpan" => Some(("otelExportSpan(endpointUrl: str, serviceName: str, spanName: str, traceIdHex: str, durationNs: i64, isError: i64) -> i64", vec!["endpointUrl: str", "serviceName: str", "spanName: str", "traceIdHex: str", "durationNs: i64", "isError: i64"], "Export OTLP trace span over HTTP/HTTPS.")),
        "muidMask" => Some(("muidMask(id: Muid, secret key: str) -> Muid", vec!["id: Muid", "secret key: str"], "Blind internal MUID timestamp & node bits before external exposure.")),
        "muidUnmask" => Some(("muidUnmask(masked: Muid, secret key: str, expectedPrefix: str) -> Muid", vec!["masked: Muid", "secret key: str", "expectedPrefix: str"], "Unmask blinded public MUID back to canonical MUID.")),
        "stPackF32Weights4Hex" => Some(("stPackF32Weights4Hex(name: str, w0: f64, w1: f64, w2: f64, w3: f64, rows: i64, cols: i64) -> str", vec!["name: str", "w0: f64", "w1: f64", "w2: f64", "w3: f64", "rows: i64", "cols: i64"], "Pack F32 Safetensors weights.")),
        "colOpen" => Some(("colOpen(name: str, ncols: i64) -> i64", vec!["name: str", "ncols: i64"], "Open zero-heap Apache Arrow columnar table.")),
        "udpSendLocal" => Some(("udpSendLocal(fd: i64, port: i64, msg: str) -> i64", vec!["fd: i64", "port: i64", "msg: str"], "Send non-blocking UDP datagram to loopback port.")),
        "setFifoPriority" => Some(("setFifoPriority(prio: i64) -> i64", vec!["prio: i64"], "Enable OS RT scheduler (Linux SCHED_FIFO; macOS THREAD_TIME_CONSTRAINT_POLICY).")),
        "pinCpu" => Some(("pinCpu(cpu: i64) -> i64", vec!["cpu: i64"], "Pin thread to CPU core (Linux sched_setaffinity; -ENOTSUP on Apple Silicon).")),
        "sha3Digest256Hex" => Some(("sha3Digest256Hex(msg: str) -> str", vec!["msg: str"], "Constant-time NIST FIPS 202 SHA3-256 hex digest.")),
        "mlkem768KeyGen" => Some(("mlkem768KeyGen() -> MlKem768KeyPair throws(str)", vec![], "Generate OS-CSPRNG FIPS 203 ML-KEM-768 keypair.")),
        "mlkem768Encaps" => Some(("mlkem768Encaps(read publicKey: Bytes) -> MlKem768Encapsulation throws(str)", vec!["read publicKey: Bytes"], "Encapsulate shared secret under FIPS 203 ML-KEM-768.")),
        "mlkem768Decaps" => Some(("mlkem768Decaps(read secret secretKey: Bytes, read ciphertext: Bytes) -> Bytes throws(str)", vec!["read secret secretKey: Bytes", "read ciphertext: Bytes"], "Decapsulate FIPS 203 ML-KEM-768 ciphertext with implicit rejection.")),
        "mldsa65KeyGen" => Some(("mldsa65KeyGen() -> MlDsa65KeyPair throws(str)", vec![], "Generate OS-CSPRNG FIPS 204 ML-DSA-65 signing keypair.")),
        "mldsa65Sign" => Some(("mldsa65Sign(read secret secretKey: Bytes, read msg: Bytes) -> Bytes throws(str)", vec!["read secret secretKey: Bytes", "read msg: Bytes"], "Sign bytes under branchless FIPS 204 ML-DSA-65.")),
        "mldsa65Verify" => Some(("mldsa65Verify(read publicKey: Bytes, read msg: Bytes, read sig: Bytes) -> bool", vec!["read publicKey: Bytes", "read msg: Bytes", "read sig: Bytes"], "Verify FIPS 204 ML-DSA-65 signature.")),
        "pqBytesCtEq" => Some(("pqBytesCtEq(read secret a: Bytes, read secret b: Bytes) -> bool", vec!["read secret a: Bytes", "read secret b: Bytes"], "Constant-time comparison (`false` on empty buffers).")),
        "toKelvin" => Some(("toKelvin(t: TempC | TempF) -> Kelvin", vec!["t: TempC | TempF"], "Convert affine temperature point to linear Kelvin scale.")),
        "toCelsius" => Some(("toCelsius(t: TempC | TempF) -> f64", vec!["t: TempC | TempF"], "Extract dimensionless Celsius scalar.")),
        "mlkem768DeriveShared" => Some(("mlkem768DeriveShared(secret keySeed: u64, msgSeed: u64) -> u64", vec!["secret keySeed: u64", "msgSeed: u64"], "Derive FIPS 203 ML-KEM-768 shared secret (0 on mismatch).")),
        "mldsa65SignVerify" => Some(("mldsa65SignVerify(secret keySeed: u64, msg: str) -> bool", vec!["secret keySeed: u64", "msg: str"], "Sign and verify message under NIST FIPS 204 ML-DSA-65.")),
        "mldsa65SignDigest" => Some(("mldsa65SignDigest(secret keySeed: u64, msg: str) -> u64", vec!["secret keySeed: u64", "msg: str"], "Compute 64-bit digest of NIST FIPS 204 ML-DSA-65 signature.")),
        "chachaSealStr" => Some(("chachaSealStr(key: str, nonce: str, plaintext: str) -> str", vec!["key: str", "nonce: str", "plaintext: str"], "Encrypt string with RFC 8439 ChaCha20-Poly1305 AEAD.")),
        "chachaOpenVerifyStr" => Some(("chachaOpenVerifyStr(key: str, nonce: str, frame: str, aad: str) -> bool", vec!["key: str", "nonce: str", "frame: str", "aad: str"], "Verify RFC 8439 ChaCha20-Poly1305 AEAD frame in constant time.")),
        "sha256Hex" => Some(("sha256Hex(input: str) -> str", vec!["input: str"], "FIPS 180-4 SHA-256 hex digest.")),
        "hmacSha256Hex" => Some(("hmacSha256Hex(key: str, data: str) -> str", vec!["key: str", "data: str"], "RFC 2104 HMAC-SHA256 hex digest.")),
        "strCat" => Some(("strCat(a: str, b: str) -> str", vec!["a: str", "b: str"], "Zero-heap string concatenation.")),
        "strEq" => Some(("strEq(a: str, b: str) -> bool", vec!["a: str", "b: str"], "Exact UTF-8 string equality comparison.")),
        "strLen" => Some(("strLen(s: str) -> i64", vec!["s: str"], "UTF-8 byte length of string.")),
        "strContains" => Some(("strContains(haystack: str, needle: str) -> bool", vec!["haystack: str", "needle: str"], "Substring containment check.")),
        "strStartsWith" => Some(("strStartsWith(s: str, prefix: str) -> bool", vec!["s: str", "prefix: str"], "Prefix check on string.")),
        "parseI64" => Some(("parseI64(s: str) -> i64", vec!["s: str"], "Parse signed 64-bit decimal integer (`0` on invalid).")),
        "transform" => Some(("transform(val: FrameA, to: FrameB) -> FrameB", vec!["val: FrameA", "to: FrameB"], "SE(3) spatial coordinate frame transform (`[E0313]`).")),
        "webIsUnsafeUrlTarget" => Some(("webIsUnsafeUrlTarget(url: str) -> bool", vec!["url: str"], "SSRF target check against loopback, metadata `169.254.169.254`, and IPv6-mapped IPv4 ranges.")),
        "webSetRespStatus" => Some(("webSetRespStatus(status: i64)", vec!["status: i64"], "Set HTTP status code for the active `mulk.web` route response.")),
        "sqliteCount" => Some(("sqliteCount(db: i64, table: str) -> i64", vec!["db: i64", "table: str"], "Count rows in embedded `std.data.sqlite` table.")),
        "vecBestId" => Some(("vecBestId(col: i64, queryCsv: str, filterKey: str, filterVal: str) -> str", vec!["col: i64", "queryCsv: str", "filterKey: str", "filterVal: str"], "Nearest-neighbor top-1 ID lookup from VectorDB.")),
        "tensorZeros" => Some(("tensorZeros(shape: [R, C]) -> Tensor<[R, C], f16>", vec!["shape: [R, C]"], "Zero-initialized compile-time shape-verified Tensor.")),
        "tensorOnes" => Some(("tensorOnes(shape: [R, C]) -> Tensor<[R, C], f16>", vec!["shape: [R, C]"], "Ones-initialized compile-time shape-verified Tensor.")),
        _ => None,
    }
}

pub fn handle_signature_help(doc: &DocState, line0: usize, char0: usize) -> String {
    let prefix = line_prefix(&doc.text, line0, char0);
    let Some((fn_name, active_param)) = find_call_context(&prefix) else {
        return "null".to_string();
    };
    let resolved = find_signature_in_module(&doc.module, &fn_name)
        .or_else(|| {
            doc.imported
                .iter()
                .find_map(|(_, m)| find_signature_in_module(m, &fn_name))
        })
        .or_else(|| {
            builtin_signature(&fn_name).map(|(lbl, ps, d)| {
                (lbl.to_string(), ps.into_iter().map(str::to_string).collect(), d.to_string())
            })
        });
    let Some((label, params, doc_str)) = resolved else {
        return "null".to_string();
    };
    let param_json: Vec<String> = params
        .iter()
        .map(|p| format!("{{\"label\":\"{}\"}}", json_escape(p)))
        .collect();
    let clamped_param = if params.is_empty() {
        0
    } else {
        active_param.min(params.len() - 1)
    };
    format!(
        "{{\"signatures\":[{{\"label\":\"{}\",\"documentation\":{{\"kind\":\"markdown\",\"value\":\"{}\"}},\"parameters\":[{}]}}],\"activeSignature\":0,\"activeParameter\":{}}}",
        json_escape(&label),
        json_escape(&doc_str),
        param_json.join(","),
        clamped_param
    )
}

fn is_mulk_keyword_for_rename(w: &str) -> bool {
    matches!(
        w,
        "module"
            | "import"
            | "task"
            | "func"
            | "record"
            | "table"
            | "enum"
            | "trait"
            | "impl"
            | "test"
            | "route"
            | "endpoint"
            | "durable"
            | "let"
            | "var"
            | "read"
            | "edit"
            | "take"
            | "secret"
            | "every"
            | "within"
            | "memory"
            | "allow"
            | "requires"
            | "ensures"
            | "throws"
            | "or"
            | "fail"
            | "if"
            | "else"
            | "match"
            | "for"
            | "in"
            | "while"
            | "break"
            | "continue"
            | "return"
            | "send"
            | "to"
            | "true"
            | "false"
            | "nil"
            | "parallel"
            | "race"
            | "supervise"
            | "encrypt"
            | "with"
            | "on"
            | "latest"
    )
}

fn ident_spans_in_text(uri: &str, text: &str, word: &str, range_opt: Option<(usize, usize)>) -> Vec<Span> {
    let sf = SourceFile::new(0, uri, text);
    let lex = tokenize(&sf);
    lex.tokens
        .into_iter()
        .filter_map(|t| match t.kind {
            TokenKind::Ident(name) if name == word => {
                if let Some((s, e)) = range_opt {
                    if t.span.line < s || t.span.line > e {
                        return None;
                    }
                }
                Some(t.span)
            }
            _ => None,
        })
        .collect()
}

fn is_top_level_or_field_symbol(doc: &DocState, word: &str) -> bool {
    let check_mod = |m: &Module| -> bool {
        for item in &m.items {
            match item {
                Item::Func(f) if f.name == word => return true,
                Item::Task(t) if t.name == word => return true,
                Item::Enum(e) => {
                    if e.name == word || e.variants.iter().any(|v| v.name == word) {
                        return true;
                    }
                }
                Item::Trait(tr) => {
                    if tr.name == word || tr.methods.iter().any(|mt| mt.name == word) {
                        return true;
                    }
                }
                Item::Record(r) => {
                    if r.name == word || r.fields.iter().any(|f| f.name == word) {
                        return true;
                    }
                }
                Item::Impl(im) if im.methods.iter().any(|mt| mt.name == word) => return true,
                _ => {}
            }
        }
        false
    };
    if check_mod(&doc.module) || doc.imported.iter().any(|(_, m)| check_mod(m)) {
        return true;
    }
    for (_, fpath) in discover_workspace_modules(&doc.workspace_root) {
        if let Ok(src) = fs::read_to_string(&fpath) {
            let sf = SourceFile::new(0, fpath.to_string_lossy().as_ref(), &src);
            if check_mod(&parse_tokens(&tokenize(&sf).tokens).module) {
                return true;
            }
        }
    }
    false
}

fn collect_workspace_file_texts(docs: &HashMap<String, DocState>, ws_root: &str) -> Vec<(String, String)> {
    let mut map: HashMap<String, String> = HashMap::new();
    for (_, fpath) in discover_workspace_modules(ws_root) {
        let canon = fs::canonicalize(&fpath).unwrap_or(fpath);
        let uri = format!("file://{}", canon.display());
        if let Ok(src) = fs::read_to_string(&canon) {
            map.insert(uri, src);
        }
    }
    for (u, d) in docs {
        map.insert(u.clone(), d.text.clone());
    }
    let mut entries: Vec<(String, String)> = map.into_iter().collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}

#[allow(dead_code)]
pub fn handle_references(doc: &DocState, line0: usize, char0: usize) -> String {
    let mut single = HashMap::new();
    single.insert(doc.uri.clone(), doc.clone());
    handle_references_workspace(doc, &single, line0, char0)
}

pub fn handle_references_workspace(
    doc: &DocState,
    docs: &HashMap<String, DocState>,
    line0: usize,
    char0: usize,
) -> String {
    let word = word_at_position(&doc.text, line0, char0);
    if word.is_empty() || word.starts_with('@') || is_mulk_keyword_for_rename(&word) {
        return "[]".to_string();
    }
    let mut locs = Vec::new();
    if !is_top_level_or_field_symbol(doc, &word) {
        let scope_range = find_enclosing_item_range(&doc.module, line0 + 1);
        for sp in ident_spans_in_text(&doc.uri, &doc.text, &word, scope_range) {
            locs.push(format!(
                "{{\"uri\":\"{}\",\"range\":{}}}",
                json_escape(&doc.uri),
                span_to_range_json(sp)
            ));
        }
    } else {
        for (furi, ftext) in collect_workspace_file_texts(docs, &doc.workspace_root) {
            for sp in ident_spans_in_text(&furi, &ftext, &word, None) {
                locs.push(format!(
                    "{{\"uri\":\"{}\",\"range\":{}}}",
                    json_escape(&furi),
                    span_to_range_json(sp)
                ));
            }
        }
    }
    format!("[{}]", locs.join(","))
}

pub fn handle_prepare_rename(doc: &DocState, line0: usize, char0: usize) -> String {
    let Some((word, start_c, end_c)) = word_span_at_position(&doc.text, line0, char0) else {
        return "null".to_string();
    };
    if word.is_empty() || word.starts_with('@') || is_mulk_keyword_for_rename(&word) {
        return "null".to_string();
    }
    format!(
        "{{\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}},\"placeholder\":\"{}\"}}",
        line0,
        start_c,
        line0,
        end_c,
        json_escape(&word)
    )
}

#[allow(dead_code)]
pub fn handle_rename(doc: &DocState, line0: usize, char0: usize, new_name: &str) -> String {
    let mut single = HashMap::new();
    single.insert(doc.uri.clone(), doc.clone());
    handle_rename_workspace(doc, &single, line0, char0, new_name)
}

pub fn handle_rename_workspace(
    doc: &DocState,
    docs: &HashMap<String, DocState>,
    line0: usize,
    char0: usize,
    new_name: &str,
) -> String {
    let word = word_at_position(&doc.text, line0, char0);
    if word.is_empty()
        || new_name.is_empty()
        || word.starts_with('@')
        || is_mulk_keyword_for_rename(&word)
        || is_mulk_keyword_for_rename(new_name)
    {
        return "null".to_string();
    }
    let mut per_file_changes = Vec::new();
    if !is_top_level_or_field_symbol(doc, &word) {
        let scope_range = find_enclosing_item_range(&doc.module, line0 + 1);
        let spans = ident_spans_in_text(&doc.uri, &doc.text, &word, scope_range);
        if spans.is_empty() {
            return "null".to_string();
        }
        let edits: Vec<String> = spans
            .into_iter()
            .map(|sp| {
                format!(
                    "{{\"range\":{},\"newText\":\"{}\"}}",
                    span_to_range_json(sp),
                    json_escape(new_name)
                )
            })
            .collect();
        per_file_changes.push(format!("\"{}\":[{}]", json_escape(&doc.uri), edits.join(",")));
    } else {
        for (furi, ftext) in collect_workspace_file_texts(docs, &doc.workspace_root) {
            let spans = ident_spans_in_text(&furi, &ftext, &word, None);
            if !spans.is_empty() {
                let edits: Vec<String> = spans
                    .into_iter()
                    .map(|sp| {
                        format!(
                            "{{\"range\":{},\"newText\":\"{}\"}}",
                            span_to_range_json(sp),
                            json_escape(new_name)
                        )
                    })
                    .collect();
                per_file_changes.push(format!("\"{}\":[{}]", json_escape(&furi), edits.join(",")));
            }
        }
    }
    if per_file_changes.is_empty() {
        return "null".to_string();
    }
    format!("{{\"changes\":{{{}}}}}", per_file_changes.join(","))
}

pub fn handle_document_highlight(doc: &DocState, line0: usize, char0: usize) -> String {
    let word = word_at_position(&doc.text, line0, char0);
    if word.is_empty() || word.starts_with('@') || is_mulk_keyword_for_rename(&word) {
        return "[]".to_string();
    }
    let scope_range = if is_top_level_or_field_symbol(doc, &word) {
        None
    } else {
        find_enclosing_item_range(&doc.module, line0 + 1)
    };
    let sf = SourceFile::new(0, &doc.uri, &doc.text);
    let toks = tokenize(&sf).tokens;
    let mut highlights = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        if let TokenKind::Ident(nm) = &t.kind {
            if nm == &word {
                if let Some((s, e)) = scope_range {
                    if t.span.line < s || t.span.line > e {
                        continue;
                    }
                }
                let is_write = (i > 0
                    && matches!(
                        toks[i - 1].kind,
                        TokenKind::Keyword(Keyword::Let | Keyword::Var | Keyword::Secret)
                    ))
                    || toks.get(i + 1).is_some_and(|nt| matches!(nt.kind, TokenKind::Eq));
                let kind = if is_write { 3 } else { 2 };
                highlights.push(format!(
                    "{{\"range\":{},\"kind\":{}}}",
                    span_to_range_json(t.span),
                    kind
                ));
            }
        }
    }
    format!("[{}]", highlights.join(","))
}

pub fn handle_type_definition(doc: &DocState, line0: usize, char0: usize) -> String {
    let word = word_at_position(&doc.text, line0, char0);
    if word.is_empty() {
        return "null".to_string();
    }
    let raw_ty = resolve_receiver_type_at(doc, &word, line0).unwrap_or_else(|| word.clone());
    let mut clean = strip_generic_base(raw_ty.trim_end_matches('?'));
    if let Some(res_inner) = strip_prefix_generic(&raw_ty, "Result") {
        clean = strip_generic_base(res_inner.split(',').next().unwrap_or(res_inner).trim());
    } else if let Some(inner) = strip_prefix_generic(&raw_ty, "Own")
        .or_else(|| strip_prefix_generic(&raw_ty, "Option"))
        .or_else(|| strip_prefix_generic(&raw_ty, "List"))
        .or_else(|| strip_prefix_generic(&raw_ty, "Muid"))
    {
        clean = strip_generic_base(inner.trim_end_matches('?'));
    }
    let find_in_mod = |uri: &str, m: &Module| -> Option<String> {
        for item in &m.items {
            match item {
                Item::Record(r) if r.name == clean => {
                    return Some(format!(
                        "{{\"uri\":\"{}\",\"range\":{}}}",
                        json_escape(uri),
                        span_to_range_json(r.span)
                    ));
                }
                Item::Enum(e) if e.name == clean => {
                    return Some(format!(
                        "{{\"uri\":\"{}\",\"range\":{}}}",
                        json_escape(uri),
                        span_to_range_json(e.span)
                    ));
                }
                Item::Trait(tr) if tr.name == clean => {
                    return Some(format!(
                        "{{\"uri\":\"{}\",\"range\":{}}}",
                        json_escape(uri),
                        span_to_range_json(tr.span)
                    ));
                }
                _ => {}
            }
        }
        None
    };
    for (uri, m) in std::iter::once((doc.uri.as_str(), &doc.module))
        .chain(doc.imported.iter().map(|(u, m)| (u.as_str(), m)))
    {
        if let Some(hit) = find_in_mod(uri, m) {
            return hit;
        }
    }
    for (_, fpath) in discover_workspace_modules(&doc.workspace_root) {
        let canon = fs::canonicalize(&fpath).unwrap_or(fpath);
        let furi = format!("file://{}", canon.display());
        if let Ok(src) = fs::read_to_string(&canon) {
            let sf = SourceFile::new(0, canon.to_string_lossy().as_ref(), &src);
            let m = parse_tokens(&tokenize(&sf).tokens).module;
            if let Some(hit) = find_in_mod(&furi, &m) {
                return hit;
            }
        }
    }
    "null".to_string()
}

pub fn handle_code_lens(doc: &DocState) -> String {
    let mut lenses = Vec::new();
    for item in &doc.module.items {
        match item {
            Item::Task(t) => {
                let r = span_to_range_json(t.span);
                lenses.push(format!(
                    "{{\"range\":{},\"command\":{{\"title\":\"Run Task\",\"command\":\"mulk.runFile\"}}}}",
                    r
                ));
                lenses.push(format!(
                    "{{\"range\":{},\"command\":{{\"title\":\"Check\",\"command\":\"mulk.checkFile\"}}}}",
                    r
                ));
                if t.name == "main" {
                    lenses.push(format!(
                        "{{\"range\":{},\"command\":{{\"title\":\"Audit\",\"command\":\"mulk.auditFile\"}}}}",
                        r
                    ));
                    lenses.push(format!(
                        "{{\"range\":{},\"command\":{{\"title\":\"Profile\",\"command\":\"mulk.profileFile\"}}}}",
                        r
                    ));
                    lenses.push(format!(
                        "{{\"range\":{},\"command\":{{\"title\":\"Play WASI\",\"command\":\"mulk.playWasi\"}}}}",
                        r
                    ));
                    lenses.push(format!(
                        "{{\"range\":{},\"command\":{{\"title\":\"Bench\",\"command\":\"mulk.benchFile\"}}}}",
                        r
                    ));
                }
                if t.every.is_some() {
                    lenses.push(format!(
                        "{{\"range\":{},\"command\":{{\"title\":\"Simulate\",\"command\":\"mulk.simFile\"}}}}",
                        r
                    ));
                }
            }
            Item::Func(f) => {
                let uses_tensor = f.params.iter().any(|p| p.ty.name == "Tensor")
                    || f.return_type.as_ref().is_some_and(|t| t.name == "Tensor");
                if uses_tensor {
                    let r = span_to_range_json(f.span);
                    lenses.push(format!(
                        "{{\"range\":{},\"command\":{{\"title\":\"GPU Kernels\",\"command\":\"mulk.kernelInspect\"}}}}",
                        r
                    ));
                }
            }
            Item::Test(t) => {
                let r = span_to_range_json(t.span);
                lenses.push(format!(
                    "{{\"range\":{},\"command\":{{\"title\":\"Run Test\",\"command\":\"mulk.testFile\"}}}}",
                    r
                ));
            }
            Item::Route(rt) => {
                let r = span_to_range_json(rt.span);
                lenses.push(format!(
                    "{{\"range\":{},\"command\":{{\"title\":\"OpenAPI 3.1\",\"command\":\"mulk.webOpenApi\"}}}}",
                    r
                ));
                lenses.push(format!(
                    "{{\"range\":{},\"command\":{{\"title\":\"Serve\",\"command\":\"mulk.webServe\"}}}}",
                    r
                ));
                lenses.push(format!(
                    "{{\"range\":{},\"command\":{{\"title\":\"Serve TLS 1.3\",\"command\":\"mulk.webServeTls\"}}}}",
                    r
                ));
            }
            Item::Record(rec) if rec.is_table => {
                let r = span_to_range_json(rec.span);
                lenses.push(format!(
                    "{{\"range\":{},\"command\":{{\"title\":\"Verify Schema\",\"command\":\"mulk.dbVerify\"}}}}",
                    r
                ));
            }
            _ => {}
        }
    }
    format!("[{}]", lenses.join(","))
}

fn infer_unit_type(unit: &str) -> &'static str {
    match unit {
        "rad" => "Radians",
        "Nm" => "NewtonMeters",
        "NmPerRad" => "NmPerRad",
        "m" | "km" => "Meters",
        "ns" | "us" | "ms" | "s" => "Duration",
        "mps" => "MetersPerSec",
        "kg" => "Kilograms",
        "Hz" | "kHz" | "MHz" => "Hertz",
        "degC" => "TempC",
        "degF" => "TempF",
        "DeltaC" => "DeltaC",
        "K" => "Kelvin",
        _ => "Unit",
    }
}

fn lookup_func_return_type(module: &Module, fn_name: &str) -> Option<String> {
    let format_ret = |f: &FuncDecl| -> Option<String> {
        let base = f.return_type.as_ref().map(format_type);
        if let Some(err) = &f.throws {
            let val_s = base.unwrap_or_else(|| "i64".to_string());
            return Some(format!("Result<{}, {}>", val_s, format_type(err)));
        }
        base
    };
    for item in &module.items {
        match item {
            Item::Func(f) if f.name == fn_name => {
                return format_ret(f);
            }
            Item::Impl(im) => {
                for m in &im.methods {
                    if m.name == fn_name {
                        return format_ret(m);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn infer_expr_inlay(doc: &DocState, expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Int { unit: Some(u), .. } | ExprKind::Float { unit: Some(u), .. } => {
            Some(infer_unit_type(u).to_string())
        }
        ExprKind::Int { unit: None, .. } => Some("i64".to_string()),
        ExprKind::Float { unit: None, .. } => Some("f64".to_string()),
        ExprKind::Bool(_) => Some("bool".to_string()),
        ExprKind::String(_) => Some("Text".to_string()),
        ExprKind::RecordLit { name, .. } => Some(name.clone()),
        ExprKind::List(items) => {
            let elem = items
                .first()
                .and_then(|e| infer_expr_inlay(doc, e))
                .unwrap_or_else(|| "T".to_string());
            Some(format!("[{}; {}]", elem, items.len()))
        }
        ExprKind::Closure { param_types, return_type, .. } => {
            let ps: Vec<String> = param_types
                .iter()
                .map(|t| t.as_ref().map(format_type).unwrap_or_else(|| "T".to_string()))
                .collect();
            let ret = return_type.as_ref().map(format_type).unwrap_or_else(|| "void".to_string());
            Some(format!("fn({}) -> {}", ps.join(", "), ret))
        }
        ExprKind::Paren(inner) | ExprKind::Unary { expr: inner, .. } => {
            infer_expr_inlay(doc, inner)
        }
        ExprKind::OrFail { expr: inner, .. } => {
            infer_expr_inlay(doc, inner).map(|t| {
                strip_prefix_generic(&t, "Option")
                    .or_else(|| strip_prefix_generic(&t, "Result"))
                    .map(|inner_s| inner_s.split(',').next().unwrap_or(inner_s).trim().to_string())
                    .unwrap_or_else(|| t.trim_end_matches('?').to_string())
            })
        }
        ExprKind::Latest { fallback, .. } => infer_expr_inlay(doc, fallback),
        ExprKind::IfExpr { then_expr, else_expr, .. } => {
            infer_expr_inlay(doc, then_expr).or_else(|| infer_expr_inlay(doc, else_expr))
        }
        ExprKind::Member { target, member } | ExprKind::OptionalChain { target, member } => {
            let base_opt = match &target.kind {
                ExprKind::Ident(var_name) => resolve_receiver_type(doc, var_name),
                _ => infer_expr_inlay(doc, target),
            };
            if let Some(recv_ty) = base_opt {
                if let Some(res_inner) = strip_prefix_generic(&recv_ty, "Result") {
                    let mut parts = res_inner.split(',');
                    let val_ty = parts.next().unwrap_or("i64").trim();
                    let err_ty = parts.next().unwrap_or("str").trim();
                    if member == "ok" {
                        return Some("bool".to_string());
                    }
                    if member == "value" {
                        return Some(val_ty.to_string());
                    }
                    if member == "err" {
                        return Some(err_ty.to_string());
                    }
                }
                let rec_name = strip_prefix_generic(&recv_ty, "Own")
                    .map(strip_generic_base)
                    .unwrap_or_else(|| strip_generic_base(&recv_ty));
                for item in doc.module.items.iter().chain(doc.imported.iter().flat_map(|(_, m)| m.items.iter())) {
                    if let Item::Record(r) = item {
                        if r.name == rec_name {
                            for f in &r.fields {
                                if f.name == *member {
                                    return Some(format_type(&f.ty));
                                }
                            }
                        }
                    }
                }
            }
            None
        }
        ExprKind::Call { callee, args } => {
            match &callee.kind {
                ExprKind::Member { target, member } => {
                    if let ExprKind::Ident(ns) = &target.kind {
                        match (ns.as_str(), member.as_str()) {
                            ("Own", "new") => {
                                let inner = args
                                    .first()
                                    .and_then(|a| infer_expr_inlay(doc, &a.value))
                                    .unwrap_or_else(|| "T".to_string());
                                return Some(format!("Own<{}>", inner));
                            }
                            ("List", "new") => return Some("List<T>".to_string()),
                            ("Map", "new") => return Some("Map<K, V>".to_string()),
                            ("Set", "new") => return Some("Set<T>".to_string()),
                            ("Text", "new") => return Some("TextBuf".to_string()),
                            ("Bytes", "new") => return Some("Bytes".to_string()),
                            ("Lock", "new") => {
                                let inner = args
                                    .first()
                                    .and_then(|a| infer_expr_inlay(doc, &a.value))
                                    .unwrap_or_else(|| "T".to_string());
                                return Some(format!("Lock<{}>", inner));
                            }
                            ("ReadWrite", "new") => {
                                let inner = args
                                    .first()
                                    .and_then(|a| infer_expr_inlay(doc, &a.value))
                                    .unwrap_or_else(|| "T".to_string());
                                return Some(format!("ReadWrite<{}>", inner));
                            }
                            ("Atomic", "new") => {
                                let inner = args
                                    .first()
                                    .and_then(|a| infer_expr_inlay(doc, &a.value))
                                    .unwrap_or_else(|| "i64".to_string());
                                return Some(format!("Atomic<{}>", inner));
                            }
                            _ => {}
                        }
                    }
                    None
                }
                ExprKind::Ident(fn_name) => match fn_name.as_str() {
                    "staticArena" => Some("StaticArena".to_string()),
                    "channel" => Some("Channel".to_string()),
                    "Some" => {
                        let inner = args
                            .first()
                            .and_then(|a| infer_expr_inlay(doc, &a.value))
                            .unwrap_or_else(|| "T".to_string());
                        Some(format!("Option<{}>", inner))
                    }
                    "None" => Some("Option<T>".to_string()),
                    "Ok" => {
                        let inner = args
                            .first()
                            .and_then(|a| infer_expr_inlay(doc, &a.value))
                            .unwrap_or_else(|| "T".to_string());
                        Some(format!("Result<{}, E>", inner))
                    }
                    "Err" => Some("Result<T, E>".to_string()),
                    "tryParse" => {
                        if let Some(arg0) = args.first() {
                            if let ExprKind::Ident(rec) = &arg0.value.kind {
                                return Some(format!("{}?", rec));
                            }
                        }
                        None
                    }
                    "parse" => {
                        if let Some(arg0) = args.first() {
                            if let ExprKind::Ident(rec) = &arg0.value.kind {
                                return Some(rec.clone());
                            }
                        }
                        None
                    }
                    "muidNew" | "muidFrom" | "muidMask" | "muidUnmask" | "muidNewUuidV7" => {
                        Some("Muid".to_string())
                    }
                    "muidNewFor" => {
                        if let Some(arg0) = args.first() {
                            if let ExprKind::Ident(rec) = &arg0.value.kind {
                                return Some(format!("Muid<{}>", rec));
                            }
                        }
                        Some("Muid".to_string())
                    }
                    "encrypt" => Some("Sealed".to_string()),
                    "tensorOnes" | "tensorZeros" => Some("Tensor".to_string()),
                    "dbOpenSqlite" | "dbAutoMigrate" | "dbInsertRecord" | "redisConnect" | "queueOpen"
                    | "vecOpen" | "mongoConnect" | "dynamoOpen" | "pgConnect" | "reactorOpen"
                    | "ringOpen" | "strLen" | "parseI64" | "sqliteOpen" | "sqliteInsert"
                    | "sqliteCount" | "rtTicks" | "rtP99JitterNs" | "rtElapsedNs" | "rtOverruns"
                    | "rtLastJitterNs" | "raceWinner" | "superviseRestarts" | "lockMemory"
                    | "unlockMemory" | "setFifoPriority" | "pinCpu" | "monotonicNs" | "unixMs"
                    | "mdCountWords" => {
                        Some("i64".to_string())
                    }
                    "withinOk" | "raceCancelled" | "fips202SelfTest" | "mlkem768SelfTest"
                    | "mldsa65SelfTest" | "mldsa65SignVerify" | "mldsa65Verify" | "pqBytesCtEq"
                    | "strEq" | "strContains" | "strStartsWith" | "webIsUnsafeUrlTarget"
                    | "chachaOpenVerifyStr" | "muidIsValid" => {
                        Some("bool".to_string())
                    }
                    "mlkem768KeyGen" => Some("MlKem768KeyPair".to_string()),
                    "mlkem768Encaps" => Some("MlKem768Encapsulation".to_string()),
                    "mldsa65KeyGen" => Some("MlDsa65KeyPair".to_string()),
                    "mlkem768Decaps" | "mldsa65Sign" => Some("Bytes".to_string()),
                    "toKelvin" => Some("Kelvin".to_string()),
                    "toCelsius" => Some("f64".to_string()),
                    "sha3Digest256Hex" | "sha256Hex" | "hmacSha256Hex" | "chachaSealStr"
                    | "strCat" | "vecBestId" | "mpackEncodeMap2Hex" | "cborEncodeMap2Hex"
                    | "zcPackHex" | "colExportArrowIpcHex" | "webReqBody" | "webReqPath"
                    | "mdToHtml" | "mdToDocumentHtml" | "mdExtractHeadingsJson"
                    | "mdExtractCodeBlocksJson" => {
                        Some("str".to_string())
                    }
                    "transform" => args.get(1).and_then(|a| {
                        if let ExprKind::Ident(frame) = &a.value.kind {
                            Some(frame.clone())
                        } else {
                            None
                        }
                    }),
                    "mlkem768DeriveShared" | "mldsa65SignDigest" => Some("u64".to_string()),
                    other => lookup_func_return_type(&doc.module, other).or_else(|| {
                        doc.imported
                            .iter()
                            .find_map(|(_, m)| lookup_func_return_type(m, other))
                    }),
                },
                _ => None,
            }
        }
        _ => None,
    }
}

fn collect_block_inlay_hints(doc: &DocState, block: &Block, out: &mut Vec<String>) {
    let lines: Vec<&str> = doc.text.lines().collect();
    for st in &block.stmts {
        match st {
            Stmt::Let {
                name,
                ty: None,
                value,
                span,
                ..
            } => {
                if let Some(inferred) = infer_expr_inlay(doc, value) {
                    let line0 = span.line.saturating_sub(1);
                    if let Some(line_str) = lines.get(line0) {
                        let start_col0 = span.col.saturating_sub(1);
                        let rest: String = line_str.chars().skip(start_col0).collect();
                        if let Some(rel_idx) = rest.find(name) {
                            let hint_col = start_col0 + rel_idx + name.chars().count();
                            out.push(format!(
                                "{{\"position\":{{\"line\":{},\"character\":{}}},\"label\":\": {}\",\"kind\":1,\"paddingRight\":true,\"tooltip\":{{\"kind\":\"markdown\",\"value\":\"Inferred static type `{}` by `mulk-lsp`\"}}}}",
                                line0,
                                hint_col,
                                json_escape(&inferred),
                                json_escape(&inferred)
                            ));
                        }
                    }
                }
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            }
            | Stmt::IfLet {
                then_block,
                else_block,
                ..
            } => {
                collect_block_inlay_hints(doc, then_block, out);
                if let Some(eb) = else_block {
                    collect_block_inlay_hints(doc, eb, out);
                }
            }
            Stmt::For { body, .. }
            | Stmt::ForEach { body, .. }
            | Stmt::While { body, .. }
            | Stmt::Structured { body, .. }
            | Stmt::Cleanup { body, .. }
            | Stmt::Block(body) => collect_block_inlay_hints(doc, body, out),
            _ => {}
        }
    }
}

pub fn handle_inlay_hints(doc: &DocState) -> String {
    let mut hints = Vec::new();
    for item in &doc.module.items {
        match item {
            Item::Func(f) => collect_block_inlay_hints(doc, &f.body, &mut hints),
            Item::Task(t) => collect_block_inlay_hints(doc, &t.body, &mut hints),
            Item::Test(t) => collect_block_inlay_hints(doc, &t.body, &mut hints),
            Item::Route(rt) => collect_block_inlay_hints(doc, &rt.body, &mut hints),
            Item::Impl(im) => {
                for m in &im.methods {
                    collect_block_inlay_hints(doc, &m.body, &mut hints);
                }
            }
            _ => {}
        }
    }
    format!("[{}]", hints.join(","))
}

pub fn handle_folding_ranges(doc: &DocState) -> String {
    let mut ranges = Vec::new();
    let mut stack: Vec<(usize, &'static str)> = Vec::new();
    let mut comment_depth = 0usize;
    let mut comment_start: Option<usize> = None;

    for (line_idx, line) in doc.text.lines().enumerate() {
        let bytes = line.as_bytes();
        let mut i = 0usize;
        let mut in_str = false;
        while i < bytes.len() {
            if !in_str && comment_depth == 0 && i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
                break;
            }
            if !in_str && i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                if comment_depth == 0 {
                    comment_start = Some(line_idx);
                }
                comment_depth += 1;
                i += 2;
                continue;
            }
            if !in_str && comment_depth > 0 && i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                comment_depth -= 1;
                if comment_depth == 0 {
                    if let Some(st) = comment_start.take() {
                        if line_idx > st {
                            ranges.push(format!("{{\"startLine\":{},\"endLine\":{},\"kind\":\"comment\"}}", st, line_idx));
                        }
                    }
                }
                i += 2;
                continue;
            }
            if comment_depth == 0 {
                if bytes[i] == b'"' && (i == 0 || bytes[i - 1] != b'\\') {
                    in_str = !in_str;
                } else if !in_str {
                    if bytes[i] == b'{' {
                        stack.push((line_idx, "region"));
                    } else if bytes[i] == b'}' {
                        if let Some((st, kind)) = stack.pop() {
                            if line_idx > st {
                                ranges.push(format!("{{\"startLine\":{},\"endLine\":{},\"kind\":\"{}\"}}", st, line_idx, kind));
                            }
                        }
                    }
                }
            }
            i += 1;
        }
    }
    format!("[{}]", ranges.join(","))
}

fn collect_secret_and_decl_names(module: &Module) -> (HashSet<String>, HashSet<String>, HashSet<String>) {
    let mut secrets = HashSet::new();
    let mut funcs = HashSet::new();
    let mut types = HashSet::new();
    fn walk_block_secrets(b: &Block, secrets: &mut HashSet<String>) {
        for st in &b.stmts {
            match st {
                Stmt::Let { name, is_secret, .. } => {
                    if *is_secret {
                        secrets.insert(name.clone());
                    }
                }
                Stmt::If { then_block, else_block, .. } | Stmt::IfLet { then_block, else_block, .. } => {
                    walk_block_secrets(then_block, secrets);
                    if let Some(eb) = else_block {
                        walk_block_secrets(eb, secrets);
                    }
                }
                Stmt::For { body, .. }
                | Stmt::ForEach { body, .. }
                | Stmt::While { body, .. }
                | Stmt::Structured { body, .. }
                | Stmt::Cleanup { body, .. }
                | Stmt::Block(body) => walk_block_secrets(body, secrets),
                _ => {}
            }
        }
    }
    for item in &module.items {
        match item {
            Item::Func(f) => {
                funcs.insert(f.name.clone());
                for p in &f.params {
                    if p.is_secret {
                        secrets.insert(p.name.clone());
                    }
                }
                walk_block_secrets(&f.body, &mut secrets);
            }
            Item::Task(t) => {
                funcs.insert(t.name.clone());
                for p in &t.params {
                    if p.is_secret {
                        secrets.insert(p.name.clone());
                    }
                }
                walk_block_secrets(&t.body, &mut secrets);
            }
            Item::Test(t) => walk_block_secrets(&t.body, &mut secrets),
            Item::Route(rt) => walk_block_secrets(&rt.body, &mut secrets),
            Item::Record(r) => {
                types.insert(r.name.clone());
                for fld in &r.fields {
                    if fld.is_secret {
                        secrets.insert(fld.name.clone());
                    }
                }
            }
            Item::Enum(e) => {
                types.insert(e.name.clone());
            }
            Item::Trait(tr) => {
                types.insert(tr.name.clone());
            }
            Item::Impl(im) => {
                for m in &im.methods {
                    funcs.insert(m.name.clone());
                    for p in &m.params {
                        if p.is_secret {
                            secrets.insert(p.name.clone());
                        }
                    }
                    walk_block_secrets(&m.body, &mut secrets);
                }
            }
        }
    }
    (secrets, funcs, types)
}

pub fn handle_semantic_tokens(doc: &DocState) -> String {
    // Legend tokenTypes: 0=namespace,1=type,2=struct,3=enum,4=interface,5=function,6=method,7=property,8=variable,9=parameter,10=keyword,11=modifier,12=number
    // Legend tokenModifiers: bit0=declaration(1), bit1=readonly(2), bit2=secret(4), bit3=unit(8)
    let (secrets, funcs, types) = collect_secret_and_decl_names(&doc.module);
    let sf = SourceFile::new(0, &doc.uri, &doc.text);
    let toks = tokenize(&sf).tokens;
    let mut raw: Vec<(usize, usize, usize, u32, u32)> = Vec::new();

    for (idx, t) in toks.iter().enumerate() {
        let l0 = t.span.line.saturating_sub(1);
        let c0 = t.span.col.saturating_sub(1);
        let len = t.span.len.max(1);
        match &t.kind {
            TokenKind::At => {
                if let Some(next) = toks.get(idx + 1) {
                    if let TokenKind::Ident(_) = next.kind {
                        raw.push((l0, c0, 1 + next.span.len.max(1), 11, 2));
                    }
                }
            }
            TokenKind::Int { unit: Some(_), .. } | TokenKind::Float { unit: Some(_), .. } => {
                raw.push((l0, c0, len, 12, 8));
            }
            TokenKind::Ident(name) => {
                let prev_is_at = idx > 0 && matches!(toks[idx - 1].kind, TokenKind::At);
                if prev_is_at {
                    continue;
                }
                if secrets.contains(name) {
                    raw.push((l0, c0, len, 8, 4));
                } else if types.contains(name)
                    || matches!(
                        name.as_str(),
                        "Own" | "List" | "Map" | "Set" | "TextBuf" | "Bytes" | "Lock" | "ReadWrite"
                            | "Atomic" | "Option" | "Result" | "TempC" | "TempF" | "DeltaC" | "Kelvin"
                            | "Meters" | "Radians" | "NewtonMeters" | "Muid" | "Uuid" | "StaticArena" | "Channel"
                            | "MlKem768KeyPair" | "MlKem768Encapsulation" | "MlDsa65KeyPair" | "Tensor"
                    )
                {
                    raw.push((l0, c0, len, 1, 0));
                } else if funcs.contains(name) {
                    raw.push((l0, c0, len, 5, 0));
                }
            }
            _ => {}
        }
    }

    raw.sort_by_key(|x| (x.0, x.1));
    let mut data: Vec<usize> = Vec::with_capacity(raw.len() * 5);
    let mut prev_line = 0usize;
    let mut prev_col = 0usize;
    for (line, col, len, tty, mods) in raw {
        if line < prev_line || (line == prev_line && col < prev_col) {
            continue;
        }
        let d_line = line - prev_line;
        let d_col = if d_line == 0 { col - prev_col } else { col };
        data.push(d_line);
        data.push(d_col);
        data.push(len);
        data.push(tty as usize);
        data.push(mods as usize);
        prev_line = line;
        prev_col = col;
    }
    let strs: Vec<String> = data.into_iter().map(|n| n.to_string()).collect();
    format!("{{\"data\":[{}]}}", strs.join(","))
}

pub fn handle_workspace_symbols(docs: &HashMap<String, DocState>, query: &str) -> String {
    let q = query.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut roots: BTreeSet<String> = BTreeSet::new();
    let mut open_mods: Vec<(String, Module)> = Vec::new();

    for (uri, doc) in docs {
        if !doc.workspace_root.is_empty() {
            roots.insert(doc.workspace_root.clone());
        }
        open_mods.push((uri.clone(), doc.module.clone()));
    }
    for root in roots {
        for (_, fpath) in discover_workspace_modules(&root) {
            let canon = fs::canonicalize(&fpath).unwrap_or(fpath);
            let furi = format!("file://{}", canon.display());
            if docs.contains_key(&furi) {
                continue;
            }
            if let Ok(src) = fs::read_to_string(&canon) {
                let sf = SourceFile::new(0, canon.to_string_lossy().as_ref(), &src);
                let parsed = parse_tokens(&tokenize(&sf).tokens);
                open_mods.push((furi, parsed.module));
            }
        }
    }

    for (uri, module) in &open_mods {
        for item in &module.items {
            let (name, kind, span) = match item {
                Item::Func(f) => (f.name.clone(), 12u8, f.span),
                Item::Task(t) => (t.name.clone(), 12u8, t.span),
                Item::Record(r) => (r.name.clone(), 23u8, r.span),
                Item::Enum(e) => (e.name.clone(), 10u8, e.span),
                Item::Trait(tr) => (tr.name.clone(), 11u8, tr.span),
                Item::Test(t) => (t.name.clone(), 12u8, t.span),
                Item::Route(rt) => (format!("{} {}", rt.method, rt.path), 12u8, rt.span),
                Item::Impl(im) => (format_type(&im.target), 5u8, im.span),
            };
            if !q.is_empty() && !name.to_ascii_lowercase().contains(&q) {
                continue;
            }
            let key = format!("{}:{}:{}", uri, name, span.line);
            if seen.insert(key) {
                out.push(format!(
                    "{{\"name\":\"{}\",\"kind\":{},\"location\":{{\"uri\":\"{}\",\"range\":{}}}}}",
                    json_escape(&name),
                    kind,
                    json_escape(uri),
                    span_to_range_json(span)
                ));
            }
        }
    }
    format!("[{}]", out.join(","))
}

fn collect_calls_in_expr(expr: &Expr, out: &mut Vec<(String, Span)>) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            if let ExprKind::Ident(fn_nm) = &callee.kind {
                out.push((fn_nm.clone(), callee.span));
            } else if let ExprKind::Member { target, member } = &callee.kind {
                out.push((member.clone(), expr.span));
                collect_calls_in_expr(target, out);
            } else {
                collect_calls_in_expr(callee, out);
            }
            for a in args {
                collect_calls_in_expr(&a.value, out);
            }
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Ownership { expr: inner, .. }
        | ExprKind::Secret(inner)
        | ExprKind::Paren(inner)
        | ExprKind::Member { target: inner, .. }
        | ExprKind::OptionalChain { target: inner, .. } => collect_calls_in_expr(inner, out),
        ExprKind::Binary { left, right, .. }
        | ExprKind::Index { target: left, index: right }
        | ExprKind::OrFail { expr: left, err: right }
        | ExprKind::Latest { expr: left, fallback: right }
        | ExprKind::Coalesce { opt: left, fallback: right } => {
            collect_calls_in_expr(left, out);
            collect_calls_in_expr(right, out);
        }
        ExprKind::IfExpr {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_calls_in_expr(cond, out);
            collect_calls_in_expr(then_expr, out);
            collect_calls_in_expr(else_expr, out);
        }
        ExprKind::List(items) => {
            for it in items {
                collect_calls_in_expr(it, out);
            }
        }
        ExprKind::RecordLit { fields, .. } => {
            for (_, v) in fields {
                collect_calls_in_expr(v, out);
            }
        }
        ExprKind::Match { subject, arms } => {
            collect_calls_in_expr(subject, out);
            for a in arms {
                collect_calls_in_expr(&a.body, out);
            }
        }
        ExprKind::Closure { body, .. } | ExprKind::Block(body) => collect_calls_in_block(body, out),
        _ => {}
    }
}

fn collect_calls_in_block(block: &Block, out: &mut Vec<(String, Span)>) {
    for st in &block.stmts {
        match st {
            Stmt::Let { value, .. } => collect_calls_in_expr(value, out),
            Stmt::Assign { target, value, .. } | Stmt::Send { value, target, .. } => {
                collect_calls_in_expr(target, out);
                collect_calls_in_expr(value, out);
            }
            Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => {
                collect_calls_in_expr(v, out);
            }
            Stmt::For { start, end, body, .. } => {
                collect_calls_in_expr(start, out);
                collect_calls_in_expr(end, out);
                collect_calls_in_block(body, out);
            }
            Stmt::ForEach { iter, body, .. } => {
                collect_calls_in_expr(iter, out);
                collect_calls_in_block(body, out);
            }
            Stmt::While { cond, body, .. } => {
                collect_calls_in_expr(cond, out);
                collect_calls_in_block(body, out);
            }
            Stmt::If { cond, then_block, else_block, .. } => {
                collect_calls_in_expr(cond, out);
                collect_calls_in_block(then_block, out);
                if let Some(eb) = else_block {
                    collect_calls_in_block(eb, out);
                }
            }
            Stmt::IfLet { expr, then_block, else_block, .. } => {
                collect_calls_in_expr(expr, out);
                collect_calls_in_block(then_block, out);
                if let Some(eb) = else_block {
                    collect_calls_in_block(eb, out);
                }
            }
            Stmt::Structured { body, .. }
            | Stmt::Cleanup { body, .. }
            | Stmt::Block(body) => collect_calls_in_block(body, out),
            _ => {}
        }
    }
}

fn call_hierarchy_item_json(name: &str, detail: &str, uri: &str, span: Span, kind: u8) -> String {
    let r = span_to_range_json(span);
    format!(
        "{{\"name\":\"{}\",\"kind\":{},\"detail\":\"{}\",\"uri\":\"{}\",\"range\":{},\"selectionRange\":{}}}",
        json_escape(name),
        kind,
        json_escape(detail),
        json_escape(uri),
        r,
        r
    )
}

pub fn handle_prepare_call_hierarchy(doc: &DocState, line0: usize, char0: usize) -> String {
    let word = word_at_position(&doc.text, line0, char0);
    if word.is_empty() {
        return "[]".to_string();
    }
    let find_call_in = |uri: &str, m: &Module| -> Option<String> {
        for item in &m.items {
            match item {
                Item::Func(f) if f.name == word => {
                    return Some(format!(
                        "[{}]",
                        call_hierarchy_item_json(&f.name, "func", uri, f.span, 12)
                    ));
                }
                Item::Task(t) if t.name == word => {
                    return Some(format!(
                        "[{}]",
                        call_hierarchy_item_json(&t.name, "task", uri, t.span, 12)
                    ));
                }
                Item::Impl(im) => {
                    for mt in &im.methods {
                        if mt.name == word {
                            return Some(format!(
                                "[{}]",
                                call_hierarchy_item_json(&mt.name, "method", uri, mt.span, 6)
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        None
    };
    for (uri, m) in std::iter::once((doc.uri.as_str(), &doc.module))
        .chain(doc.imported.iter().map(|(u, m)| (u.as_str(), m)))
    {
        if let Some(hit) = find_call_in(uri, m) {
            return hit;
        }
    }
    for (_, fpath) in discover_workspace_modules(&doc.workspace_root) {
        let canon = fs::canonicalize(&fpath).unwrap_or(fpath);
        let furi = format!("file://{}", canon.display());
        if let Ok(src) = fs::read_to_string(&canon) {
            let sf = SourceFile::new(0, canon.to_string_lossy().as_ref(), &src);
            if let Some(hit) = find_call_in(&furi, &parse_tokens(&tokenize(&sf).tokens).module) {
                return hit;
            }
        }
    }
    "[]".to_string()
}

pub fn handle_incoming_calls(docs: &HashMap<String, DocState>, target_name: &str) -> String {
    if target_name.is_empty() {
        return "[]".to_string();
    }
    let mut roots: BTreeSet<String> = BTreeSet::new();
    let mut all_mods: Vec<(String, Module)> = Vec::new();
    for (uri, d) in docs {
        if !d.workspace_root.is_empty() {
            roots.insert(d.workspace_root.clone());
        }
        all_mods.push((uri.clone(), d.module.clone()));
    }
    for r in roots {
        for (_, fpath) in discover_workspace_modules(&r) {
            let canon = fs::canonicalize(&fpath).unwrap_or(fpath);
            let furi = format!("file://{}", canon.display());
            if docs.contains_key(&furi) {
                continue;
            }
            if let Ok(src) = fs::read_to_string(&canon) {
                let sf = SourceFile::new(0, canon.to_string_lossy().as_ref(), &src);
                all_mods.push((furi, parse_tokens(&tokenize(&sf).tokens).module));
            }
        }
    }
    let mut out = Vec::new();
    for (uri, m) in &all_mods {
        for item in &m.items {
            let (caller_name, detail, span, body) = match item {
                Item::Func(f) => (f.name.clone(), "func", f.span, &f.body),
                Item::Task(t) => (t.name.clone(), "task", t.span, &t.body),
                Item::Test(t) => (t.name.clone(), "test", t.span, &t.body),
                Item::Route(rt) => (format!("{} {}", rt.method, rt.path), "route", rt.span, &rt.body),
                _ => continue,
            };
            let mut calls = Vec::new();
            collect_calls_in_block(body, &mut calls);
            let matching: Vec<String> = calls
                .into_iter()
                .filter(|(nm, _)| nm == target_name)
                .map(|(_, sp)| span_to_range_json(sp))
                .collect();
            if !matching.is_empty() {
                let from_json = call_hierarchy_item_json(&caller_name, detail, uri, span, 12);
                out.push(format!(
                    "{{\"from\":{},\"fromRanges\":[{}]}}",
                    from_json,
                    matching.join(",")
                ));
            }
        }
    }
    format!("[{}]", out.join(","))
}

pub fn handle_outgoing_calls(doc: &DocState, target_name: &str) -> String {
    if target_name.is_empty() {
        return "[]".to_string();
    }
    let mut body_opt: Option<&Block> = None;
    for (_, m) in std::iter::once((doc.uri.as_str(), &doc.module))
        .chain(doc.imported.iter().map(|(u, m)| (u.as_str(), m)))
    {
        for item in &m.items {
            match item {
                Item::Func(f) if f.name == target_name => {
                    body_opt = Some(&f.body);
                    break;
                }
                Item::Task(t) if t.name == target_name => {
                    body_opt = Some(&t.body);
                    break;
                }
                _ => {}
            }
        }
        if body_opt.is_some() {
            break;
        }
    }
    let Some(body) = body_opt else {
        return "[]".to_string();
    };
    let mut raw_calls = Vec::new();
    collect_calls_in_block(body, &mut raw_calls);
    let mut grouped: HashMap<String, Vec<Span>> = HashMap::new();
    for (nm, sp) in raw_calls {
        grouped.entry(nm).or_default().push(sp);
    }
    let mut names: Vec<String> = grouped.keys().cloned().collect();
    names.sort();
    let mut out = Vec::new();
    for cname in names {
        let spans = grouped.remove(&cname).unwrap_or_default();
        let (target_uri, target_span, detail) = std::iter::once((doc.uri.as_str(), &doc.module))
            .chain(doc.imported.iter().map(|(u, m)| (u.as_str(), m)))
            .find_map(|(u, m)| {
                m.items.iter().find_map(|it| match it {
                    Item::Func(f) if f.name == cname => Some((u, f.span, "func")),
                    Item::Task(t) if t.name == cname => Some((u, t.span, "task")),
                    _ => None,
                })
            })
            .unwrap_or((doc.uri.as_str(), spans[0], "callee"));
        let to_json = call_hierarchy_item_json(&cname, detail, target_uri, target_span, 12);
        let ranges: Vec<String> = spans.into_iter().map(span_to_range_json).collect();
        out.push(format!(
            "{{\"to\":{},\"fromRanges\":[{}]}}",
            to_json,
            ranges.join(",")
        ));
    }
    format!("[{}]", out.join(","))
}

fn collect_declassify_and_secret_sites(
    block: &Block,
    scope: &str,
    secrets: &mut Vec<(String, String, usize)>,
    declassifies: &mut Vec<(String, usize)>,
) {
    fn walk_expr(expr: &Expr, declassifies: &mut Vec<(String, usize)>) {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(fn_nm) = &callee.kind {
                    if fn_nm == "declassify" {
                        let reason = args
                            .get(1)
                            .and_then(|a| match &a.value.kind {
                                ExprKind::String(s) => Some(s.clone()),
                                _ => None,
                            })
                            .unwrap_or_else(|| "audited boundary".to_string());
                        declassifies.push((reason, expr.span.line));
                    }
                }
                walk_expr(callee, declassifies);
                for a in args {
                    walk_expr(&a.value, declassifies);
                }
            }
            ExprKind::Unary { expr: i, .. }
            | ExprKind::Ownership { expr: i, .. }
            | ExprKind::Secret(i)
            | ExprKind::Paren(i)
            | ExprKind::Member { target: i, .. }
            | ExprKind::OptionalChain { target: i, .. } => walk_expr(i, declassifies),
            ExprKind::Binary { left: l, right: r, .. }
            | ExprKind::OrFail { expr: l, err: r }
            | ExprKind::Latest { expr: l, fallback: r }
            | ExprKind::Coalesce { opt: l, fallback: r } => {
                walk_expr(l, declassifies);
                walk_expr(r, declassifies);
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                walk_expr(cond, declassifies);
                walk_expr(then_expr, declassifies);
                walk_expr(else_expr, declassifies);
            }
            ExprKind::Closure { body, .. } | ExprKind::Block(body) => {
                let mut dummy_sec = Vec::new();
                collect_declassify_and_secret_sites(body, "closure", &mut dummy_sec, declassifies);
            }
            _ => {}
        }
    }
    for st in &block.stmts {
        match st {
            Stmt::Let { name, is_secret, value, span, .. } => {
                if *is_secret {
                    secrets.push((name.clone(), scope.to_string(), span.line));
                }
                walk_expr(value, declassifies);
            }
            Stmt::Assign { value, .. } | Stmt::Send { value, .. } | Stmt::Expr { expr: value, .. } => {
                walk_expr(value, declassifies);
            }
            Stmt::Return { value: Some(v), .. } => walk_expr(v, declassifies),
            Stmt::If { cond, then_block, else_block, .. } => {
                walk_expr(cond, declassifies);
                collect_declassify_and_secret_sites(then_block, scope, secrets, declassifies);
                if let Some(eb) = else_block {
                    collect_declassify_and_secret_sites(eb, scope, secrets, declassifies);
                }
            }
            Stmt::IfLet { expr, then_block, else_block, .. } => {
                walk_expr(expr, declassifies);
                collect_declassify_and_secret_sites(then_block, scope, secrets, declassifies);
                if let Some(eb) = else_block {
                    collect_declassify_and_secret_sites(eb, scope, secrets, declassifies);
                }
            }
            Stmt::For { body, .. }
            | Stmt::ForEach { body, .. }
            | Stmt::While { body, .. }
            | Stmt::Structured { body, .. }
            | Stmt::Cleanup { body, .. }
            | Stmt::Block(body) => collect_declassify_and_secret_sites(body, scope, secrets, declassifies),
            _ => {}
        }
    }
}

/// Emits structured architecture, capability, secret taint, ORM, and real-time posture JSON for IDE inspectors.
pub fn handle_inspect_file(doc: &DocState) -> String {
    let mod_name = doc
        .module
        .path
        .as_ref()
        .map(|p| p.path.join("."))
        .unwrap_or_else(|| "main".to_string());
    let imports_json: Vec<String> = doc
        .module
        .imports
        .iter()
        .map(|imp| {
            let label = imp
                .c_header
                .as_ref()
                .map(|h| format!("c \"{}\"", h))
                .unwrap_or_else(|| imp.path.join("."));
            format!(
                "{{\"path\":\"{}\",\"isC\":{},\"wcetNs\":{},\"line\":{}}}",
                json_escape(&label),
                imp.c_header.is_some(),
                imp.wcet_ns.map(|v| v.to_string()).unwrap_or_else(|| "null".to_string()),
                imp.span.line
            )
        })
        .collect();

    let mut cap_set: BTreeSet<String> = BTreeSet::new();
    let mut secrets: Vec<(String, String, usize)> = Vec::new();
    let mut declassifies: Vec<(String, usize)> = Vec::new();
    let mut items_json = Vec::new();
    let mut tables_json = Vec::new();
    let mut rt_json = Vec::new();

    for item in &doc.module.items {
        match item {
            Item::Func(f) => {
                for c in f.allow.iter().flatten() {
                    cap_set.insert(c.clone());
                }
                for p in &f.params {
                    if p.is_secret {
                        secrets.push((p.name.clone(), f.name.clone(), p.span.line));
                    }
                }
                collect_declassify_and_secret_sites(&f.body, &f.name, &mut secrets, &mut declassifies);
                let caps: Vec<String> = f.allow.iter().flatten().map(|c| format!("\"{}\"", json_escape(c))).collect();
                items_json.push(format!(
                    "{{\"name\":\"{}\",\"kind\":\"func\",\"line\":{},\"memory\":\"{}\",\"allow\":[{}],\"systemAdmin\":{}}}",
                    json_escape(&f.name),
                    f.span.line,
                    json_escape(f.memory.as_deref().unwrap_or("default")),
                    caps.join(","),
                    f.system_admin
                ));
                if f.memory.as_deref() == Some("noHeap") {
                    rt_json.push(format!(
                        "{{\"name\":\"{}\",\"kind\":\"func\",\"memory\":\"noHeap\",\"every\":null,\"line\":{}}}",
                        json_escape(&f.name),
                        f.span.line
                    ));
                }
            }
            Item::Task(t) => {
                for c in t.allow.iter().flatten() {
                    cap_set.insert(c.clone());
                }
                collect_declassify_and_secret_sites(&t.body, &t.name, &mut secrets, &mut declassifies);
                let caps: Vec<String> = t.allow.iter().flatten().map(|c| format!("\"{}\"", json_escape(c))).collect();
                let every_s = t.every.as_ref().map(|e| format!("{:?}", e.kind)).unwrap_or_default();
                items_json.push(format!(
                    "{{\"name\":\"{}\",\"kind\":\"task\",\"line\":{},\"memory\":\"{}\",\"allow\":[{}],\"realtime\":{}}}",
                    json_escape(&t.name),
                    t.span.line,
                    json_escape(t.memory.as_deref().unwrap_or("default")),
                    caps.join(","),
                    t.every.is_some()
                ));
                if t.every.is_some() || t.memory.as_deref() == Some("noHeap") {
                    rt_json.push(format!(
                        "{{\"name\":\"{}\",\"kind\":\"task\",\"memory\":\"{}\",\"every\":{},\"line\":{}}}",
                        json_escape(&t.name),
                        json_escape(t.memory.as_deref().unwrap_or("default")),
                        if t.every.is_some() { format!("\"{}\"", json_escape(&every_s)) } else { "null".to_string() },
                        t.span.line
                    ));
                }
            }
            Item::Route(rt) => {
                for c in rt.allow.iter().flatten() {
                    cap_set.insert(c.clone());
                }
                collect_declassify_and_secret_sites(&rt.body, &rt.path, &mut secrets, &mut declassifies);
                let caps: Vec<String> = rt.allow.iter().flatten().map(|c| format!("\"{}\"", json_escape(c))).collect();
                items_json.push(format!(
                    "{{\"name\":\"{} {}\",\"kind\":\"route\",\"line\":{},\"memory\":\"default\",\"allow\":[{}],\"idempotent\":{}}}",
                    json_escape(&rt.method),
                    json_escape(&rt.path),
                    rt.span.line,
                    caps.join(","),
                    rt.idempotent
                ));
            }
            Item::Test(t) => {
                for c in t.allow.iter().flatten() {
                    cap_set.insert(c.clone());
                }
                collect_declassify_and_secret_sites(&t.body, &t.name, &mut secrets, &mut declassifies);
                items_json.push(format!(
                    "{{\"name\":\"{}\",\"kind\":\"test\",\"line\":{},\"memory\":\"default\",\"allow\":[]}}",
                    json_escape(&t.name),
                    t.span.line
                ));
            }
            Item::Record(r) => {
                let mut enc_cols = Vec::new();
                for fl in &r.fields {
                    if fl.is_secret {
                        secrets.push((format!("{}.{}", r.name, fl.name), r.name.clone(), fl.span.line));
                    }
                    if fl.annotations.iter().any(|a| a.contains("encrypted")) {
                        enc_cols.push(format!("\"{}\"", json_escape(&fl.name)));
                    }
                }
                items_json.push(format!(
                    "{{\"name\":\"{}\",\"kind\":\"{}\",\"line\":{},\"memory\":\"stack\",\"allow\":[]}}",
                    json_escape(&r.name),
                    if r.is_table { "table" } else { "record" },
                    r.span.line
                ));
                if r.is_table {
                    tables_json.push(format!(
                        "{{\"name\":\"{}\",\"tenantScoped\":{},\"encryptedCols\":[{}],\"line\":{}}}",
                        json_escape(&r.name),
                        r.tenant_scope.as_ref().map(|s| format!("\"{}\"", json_escape(s))).unwrap_or_else(|| "null".to_string()),
                        enc_cols.join(","),
                        r.span.line
                    ));
                }
            }
            Item::Enum(e) => {
                items_json.push(format!(
                    "{{\"name\":\"{}\",\"kind\":\"enum\",\"line\":{},\"memory\":\"stack\",\"allow\":[]}}",
                    json_escape(&e.name),
                    e.span.line
                ));
            }
            Item::Trait(tr) => {
                items_json.push(format!(
                    "{{\"name\":\"{}\",\"kind\":\"trait\",\"line\":{},\"memory\":\"none\",\"allow\":[]}}",
                    json_escape(&tr.name),
                    tr.span.line
                ));
            }
            Item::Impl(_) => {}
        }
    }

    let caps_all: Vec<String> = cap_set.into_iter().map(|c| format!("\"{}\"", json_escape(&c))).collect();
    let secrets_json: Vec<String> = secrets
        .into_iter()
        .map(|(nm, sc, ln)| {
            format!(
                "{{\"name\":\"{}\",\"scope\":\"{}\",\"line\":{}}}",
                json_escape(&nm),
                json_escape(&sc),
                ln
            )
        })
        .collect();
    let decl_json: Vec<String> = declassifies
        .into_iter()
        .map(|(rsn, ln)| format!("{{\"reason\":\"{}\",\"line\":{}}}", json_escape(&rsn), ln))
        .collect();
    let err_cnt = doc.diags.iter().filter(|d| d.severity == Severity::Error).count();
    let warn_cnt = doc.diags.iter().filter(|d| d.severity == Severity::Warning).count();

    format!(
        "{{\"moduleName\":\"{}\",\"uri\":\"{}\",\"workspaceRoot\":\"{}\",\"capabilities\":[{}],\"imports\":[{}],\"items\":[{}],\"secrets\":[{}],\"declassifies\":[{}],\"tables\":[{}],\"rtItems\":[{}],\"errorCount\":{},\"warningCount\":{}}}",
        json_escape(&mod_name),
        json_escape(&doc.uri),
        json_escape(&doc.workspace_root),
        caps_all.join(","),
        imports_json.join(","),
        items_json.join(","),
        secrets_json.join(","),
        decl_json.join(","),
        tables_json.join(","),
        rt_json.join(","),
        err_cnt,
        warn_cnt
    )
}

fn find_secret_spans_in_module(module: &Module) -> HashMap<String, Span> {
    fn walk(b: &Block, out: &mut HashMap<String, Span>) {
        for st in &b.stmts {
            match st {
                Stmt::Let { name, is_secret: true, span, .. } => {
                    out.entry(name.clone()).or_insert(*span);
                }
                Stmt::If { then_block, else_block, .. }
                | Stmt::IfLet { then_block, else_block, .. } => {
                    walk(then_block, out);
                    if let Some(eb) = else_block {
                        walk(eb, out);
                    }
                }
                Stmt::For { body, .. }
                | Stmt::ForEach { body, .. }
                | Stmt::While { body, .. }
                | Stmt::Structured { body, .. }
                | Stmt::Cleanup { body, .. }
                | Stmt::Block(body) => walk(body, out),
                _ => {}
            }
        }
    }
    let mut out = HashMap::new();
    for item in &module.items {
        match item {
            Item::Func(f) => {
                for p in &f.params {
                    if p.is_secret {
                        out.entry(p.name.clone()).or_insert(p.span);
                    }
                }
                walk(&f.body, &mut out);
            }
            Item::Task(t) => walk(&t.body, &mut out),
            Item::Test(t) => walk(&t.body, &mut out),
            Item::Route(rt) => walk(&rt.body, &mut out),
            _ => {}
        }
    }
    out
}

/// Formats LSP `publishDiagnostics` including `relatedInformation` pointing to secret declarations.
pub fn format_publish_diagnostics_enriched(doc: &DocState) -> String {
    let secret_spans = find_secret_spans_in_module(&doc.module);
    let lines: Vec<&str> = doc.text.lines().collect();
    let mut items = Vec::with_capacity(doc.diags.len());
    for d in doc.diags.iter().filter(|d| d.span.file_id == 0) {
        let line0 = d.span.line.saturating_sub(1);
        let col0 = d.span.col.saturating_sub(1);
        let end_col0 = col0 + d.span.len.max(1);
        let sev = match d.severity {
            Severity::Error => 1,
            Severity::Warning => 2,
        };
        let mut related = Vec::new();
        if d.code == "E0510" {
            let line_txt = lines.get(line0).copied().unwrap_or("");
            for (sec_name, sec_span) in &secret_spans {
                if line_txt.contains(sec_name.as_str()) {
                    related.push(format!(
                        "{{\"location\":{{\"uri\":\"{}\",\"range\":{}}},\"message\":\"secret binding `{}` originally declared here\"}}",
                        json_escape(&doc.uri),
                        span_to_range_json(*sec_span),
                        json_escape(sec_name)
                    ));
                }
            }
        }
        items.push(format!(
            "{{\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}},\"severity\":{},\"code\":\"{}\",\"source\":\"mulk\",\"message\":\"{}\",\"relatedInformation\":[{}]}}",
            line0,
            col0,
            line0,
            end_col0,
            sev,
            json_escape(&d.code),
            json_escape(&d.message),
            related.join(",")
        ));
    }
    format!(
        "{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/publishDiagnostics\",\"params\":{{\"uri\":\"{}\",\"diagnostics\":[{}]}}}}",
        json_escape(&doc.uri),
        items.join(",")
    )
}

fn type_hierarchy_item_json(name: &str, kind: u8, detail: &str, uri: &str, span: Span) -> String {
    let r = span_to_range_json(span);
    format!(
        "{{\"name\":\"{}\",\"kind\":{},\"detail\":\"{}\",\"uri\":\"{}\",\"range\":{},\"selectionRange\":{}}}",
        json_escape(name),
        kind,
        json_escape(detail),
        json_escape(uri),
        r,
        r
    )
}

/// Resolves a `Trait`, `Record`, or `Enum` under the cursor for Type Hierarchy inspection.
pub fn handle_prepare_type_hierarchy(doc: &DocState, line0: usize, char0: usize) -> String {
    let word = word_at_position(&doc.text, line0, char0);
    if word.is_empty() {
        return "[]".to_string();
    }
    let resolved_name = resolve_receiver_type_at(doc, &word, line0)
        .map(|raw| {
            let mut clean = strip_generic_base(raw.trim_end_matches('?'));
            if let Some(res_inner) = strip_prefix_generic(&raw, "Result") {
                clean = strip_generic_base(res_inner.split(',').next().unwrap_or(res_inner).trim());
            } else if let Some(inner) = strip_prefix_generic(&raw, "Own")
                .or_else(|| strip_prefix_generic(&raw, "Option"))
                .or_else(|| strip_prefix_generic(&raw, "List"))
            {
                clean = strip_generic_base(inner.trim_end_matches('?'));
            }
            clean.to_string()
        })
        .unwrap_or_else(|| word.clone());
    let find_type_in = |uri: &str, m: &Module| -> Option<String> {
        for item in &m.items {
            match item {
                Item::Trait(tr) if tr.name == resolved_name || tr.name == word => {
                    return Some(format!(
                        "[{}]",
                        type_hierarchy_item_json(&tr.name, 11, "trait", uri, tr.span)
                    ));
                }
                Item::Record(r) if r.name == resolved_name || r.name == word => {
                    let det = if r.is_table { "table record" } else { "record" };
                    return Some(format!(
                        "[{}]",
                        type_hierarchy_item_json(&r.name, 23, det, uri, r.span)
                    ));
                }
                Item::Enum(e) if e.name == resolved_name || e.name == word => {
                    return Some(format!(
                        "[{}]",
                        type_hierarchy_item_json(&e.name, 10, "enum", uri, e.span)
                    ));
                }
                _ => {}
            }
        }
        None
    };
    for (uri, m) in std::iter::once((doc.uri.as_str(), &doc.module))
        .chain(doc.imported.iter().map(|(u, m)| (u.as_str(), m)))
    {
        if let Some(hit) = find_type_in(uri, m) {
            return hit;
        }
    }
    for (_, fpath) in discover_workspace_modules(&doc.workspace_root) {
        let canon = fs::canonicalize(&fpath).unwrap_or(fpath);
        let furi = format!("file://{}", canon.display());
        if let Ok(src) = fs::read_to_string(&canon) {
            let sf = SourceFile::new(0, canon.to_string_lossy().as_ref(), &src);
            if let Some(hit) = find_type_in(&furi, &parse_tokens(&tokenize(&sf).tokens).module) {
                return hit;
            }
        }
    }
    "[]".to_string()
}

fn collect_all_type_hierarchy_modules(docs: &HashMap<String, DocState>) -> Vec<(String, Module)> {
    let mut roots: BTreeSet<String> = BTreeSet::new();
    let mut mods: Vec<(String, Module)> = Vec::new();
    for (uri, d) in docs {
        if !d.workspace_root.is_empty() {
            roots.insert(d.workspace_root.clone());
        }
        mods.push((uri.clone(), d.module.clone()));
    }
    for r in roots {
        for (_, fpath) in discover_workspace_modules(&r) {
            let canon = fs::canonicalize(&fpath).unwrap_or(fpath);
            let furi = format!("file://{}", canon.display());
            if docs.contains_key(&furi) {
                continue;
            }
            if let Ok(src) = fs::read_to_string(&canon) {
                let sf = SourceFile::new(0, canon.to_string_lossy().as_ref(), &src);
                mods.push((furi, parse_tokens(&tokenize(&sf).tokens).module));
            }
        }
    }
    mods
}

/// Returns traits (`supertypes`) implemented by `type_name`.
pub fn handle_type_hierarchy_supertypes(docs: &HashMap<String, DocState>, type_name: &str) -> String {
    if type_name.is_empty() {
        return "[]".to_string();
    }
    let mods = collect_all_type_hierarchy_modules(docs);
    let mut trait_names = BTreeSet::new();
    for (_, m) in &mods {
        for item in &m.items {
            if let Item::Impl(im) = item {
                if im.target.name == type_name {
                    if let Some(tr) = &im.trait_name {
                        trait_names.insert(tr.clone());
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    for tname in trait_names {
        for (uri, m) in &mods {
            if let Some(tr) = m.items.iter().find_map(|it| match it {
                Item::Trait(t) if t.name == tname => Some(t),
                _ => None,
            }) {
                out.push(type_hierarchy_item_json(&tr.name, 11, "trait", uri, tr.span));
                break;
            }
        }
    }
    format!("[{}]", out.join(","))
}

/// Returns types (`subtypes`) implementing trait `type_name`.
pub fn handle_type_hierarchy_subtypes(docs: &HashMap<String, DocState>, type_name: &str) -> String {
    if type_name.is_empty() {
        return "[]".to_string();
    }
    let mods = collect_all_type_hierarchy_modules(docs);
    let mut impl_targets = BTreeSet::new();
    for (_, m) in &mods {
        for item in &m.items {
            if let Item::Impl(im) = item {
                if im.trait_name.as_deref() == Some(type_name) {
                    impl_targets.insert(im.target.name.clone());
                }
            }
        }
    }
    let mut out = Vec::new();
    for target in impl_targets {
        for (uri, m) in &mods {
            let found = m.items.iter().find_map(|it| match it {
                Item::Record(r) if r.name == target => Some((23u8, "record", r.span)),
                Item::Enum(e) if e.name == target => Some((10u8, "enum", e.span)),
                _ => None,
            });
            if let Some((kind, det, sp)) = found {
                out.push(type_hierarchy_item_json(&target, kind, det, uri, sp));
                break;
            }
        }
    }
    format!("[{}]", out.join(","))
}

/// Computes nested structural `SelectionRange` chains (token -> line -> enclosing `{ ... }` blocks -> document).
pub fn handle_selection_ranges(doc: &DocState, positions: &[(usize, usize)]) -> String {
    let lines: Vec<&str> = doc.text.lines().collect();
    let total_lines = lines.len();
    let last_line_len = lines.last().map(|l| l.chars().count()).unwrap_or(0);
    let mut brace_pairs: Vec<((usize, usize), (usize, usize))> = Vec::new();
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for (li, line) in lines.iter().enumerate() {
        for (ci, ch) in line.chars().enumerate() {
            if ch == '{' {
                stack.push((li, ci));
            } else if ch == '}' {
                if let Some(open) = stack.pop() {
                    brace_pairs.push((open, (li, ci + 1)));
                }
            }
        }
    }

    let make_sr = |sl: usize, sc: usize, el: usize, ec: usize, parent: Option<String>| -> String {
        let range = format!(
            "{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}}",
            sl, sc, el, ec
        );
        match parent {
            Some(p) => format!("{{\"range\":{},\"parent\":{}}}", range, p),
            None => format!("{{\"range\":{}}}", range),
        }
    };

    let sf = SourceFile::new(0, &doc.uri, &doc.text);
    let toks = tokenize(&sf).tokens;
    let mut out = Vec::new();

    for &(l0, c0) in positions {
        let doc_sr = make_sr(0, 0, total_lines.saturating_sub(1), last_line_len, None);
        let mut chain = doc_sr;

        // Enclosing brace blocks from outermost to innermost
        let mut enclosing: Vec<((usize, usize), (usize, usize))> = brace_pairs
            .iter()
            .copied()
            .filter(|&((sl, sc), (el, ec))| {
                (l0 > sl || (l0 == sl && c0 >= sc)) && (l0 < el || (l0 == el && c0 <= ec))
            })
            .collect();
        enclosing.sort_by_key(|a| std::cmp::Reverse(a.1 .0 - a.0 .0));
        for ((sl, sc), (el, ec)) in enclosing {
            chain = make_sr(sl, sc, el, ec, Some(chain));
        }

        // Line / statement range
        if let Some(line_s) = lines.get(l0) {
            let trimmed_start = line_s.chars().take_while(|c| c.is_whitespace()).count();
            let line_end = line_s.chars().count();
            if line_end > trimmed_start {
                chain = make_sr(l0, trimmed_start, l0, line_end, Some(chain));
            }
        }

        // Token range under cursor
        let t_line = l0 + 1;
        let t_col = c0 + 1;
        if let Some(tok) = toks.iter().find(|t| {
            t.span.line == t_line
                && t_col >= t.span.col
                && t_col <= t.span.col + t.span.len
        }) {
            let tl0 = tok.span.line.saturating_sub(1);
            let tc0 = tok.span.col.saturating_sub(1);
            chain = make_sr(tl0, tc0, tl0, tc0 + tok.span.len.max(1), Some(chain));
        }

        out.push(chain);
    }
    format!("[{}]", out.join(","))
}

/// Synchronized multi-cursor rename for local bindings (or within-file symbol occurrences).
pub fn handle_linked_editing_range(doc: &DocState, line0: usize, char0: usize) -> String {
    let word = word_at_position(&doc.text, line0, char0);
    if word.is_empty() || word.starts_with('@') || is_mulk_keyword_for_rename(&word) {
        return "null".to_string();
    }
    let scope_range = if is_top_level_or_field_symbol(doc, &word) {
        None
    } else {
        find_enclosing_item_range(&doc.module, line0 + 1)
    };
    let spans = ident_spans_in_text(&doc.uri, &doc.text, &word, scope_range);
    if spans.is_empty() {
        return "null".to_string();
    }
    let ranges: Vec<String> = spans.into_iter().map(span_to_range_json).collect();
    format!(
        "{{\"ranges\":[{}],\"wordPattern\":\"[A-Za-z_][A-Za-z0-9_]*\"}}",
        ranges.join(",")
    )
}

fn collect_secret_vars(doc: &DocState) -> Vec<String> {
    let mut secrets = Vec::new();
    for tok_line in doc.text.lines() {
        let mut rest = tok_line;
        while let Some(idx) = rest.find("secret ") {
            let prev_ok = idx == 0
                || rest[..idx]
                    .chars()
                    .next_back()
                    .is_some_and(|c| !c.is_alphanumeric() && c != '_');
            let after = &rest[idx + "secret ".len()..];
            if prev_ok {
                let trimmed = after.trim_start();
                let nm: String = trimmed
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                let after_nm = trimmed[nm.len()..].trim_start();
                if !nm.is_empty()
                    && (after_nm.starts_with(':') || after_nm.starts_with('='))
                    && !secrets.contains(&nm)
                {
                    secrets.push(nm);
                }
            }
            rest = after;
        }
    }
    secrets
}

fn collect_enum_variants(doc: &DocState, enum_name: &str) -> Option<Vec<(String, usize)>> {
    match enum_name {
        "Option" => return Some(vec![("Some".to_string(), 1), ("None".to_string(), 0)]),
        "Result" => return Some(vec![("Ok".to_string(), 1), ("Err".to_string(), 1)]),
        _ => {}
    }
    let clean = strip_generic_base(enum_name);
    for item in doc.module.items.iter().chain(doc.imported.iter().flat_map(|(_, m)| m.items.iter())) {
        if let Item::Enum(e) = item {
            if e.name == clean {
                return Some(
                    e.variants
                        .iter()
                        .map(|v| (v.name.clone(), v.fields.len()))
                        .collect(),
                );
            }
        }
    }
    None
}

fn wrap_inline_prediction_json(insert_text: &str, line0: usize, char0: usize) -> String {
    format!(
        "{{\"items\":[{{\"insertText\":\"{}\",\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}}}}]}}",
        json_escape(insert_text),
        line0,
        char0,
        line0,
        char0
    )
}

/// Predicts deterministic next-line or inline ghost-text completions from AST, types, and diagnostics.
pub fn handle_inline_prediction(doc: &DocState, line0: usize, char0: usize) -> String {
    let lines: Vec<&str> = doc.text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let cur_line = lines.get(line0).copied().unwrap_or("");
    let prefix: String = cur_line.chars().take(char0).collect();
    let trimmed = prefix.trim_start();
    let indent: String = prefix.chars().take_while(|c| c.is_whitespace()).collect();
    let secrets = collect_secret_vars(doc);

    // 1. Inside `encrypt(` -> predict operand + `using: <secretVar>`
    if trimmed.ends_with("encrypt(") {
        let key_nm = secrets.first().map(String::as_str).unwrap_or("deviceKey");
        return wrap_inline_prediction_json(&format!("value, using: {})", key_nm), line0, char0);
    }

    // 2. Inside `check(` / `parse(` / `tryParse(` -> predict declared record + `from: payload)`
    if trimmed.ends_with("parse(") || trimmed.ends_with("tryParse(") || trimmed.ends_with("check(") {
        if let Some(rec) = doc.module.items.iter().find_map(|i| match i {
            Item::Record(r) => Some(r.name.as_str()),
            _ => None,
        }) {
            return wrap_inline_prediction_json(&format!("{}, from: payload)", rec), line0, char0);
        }
    }

    // 3. After `conn.` in a `@tenantScoped` module -> predict `.scoped(to: orgId).from(Table)`
    if trimmed.ends_with("conn.") {
        if let Some((table_nm, tenant_col)) = doc.module.items.iter().find_map(|i| match i {
            Item::Record(r) if r.is_table => {
                Some((r.name.as_str(), r.tenant_scope.as_deref().unwrap_or("")))
            }
            _ => None,
        }) {
            let pred = if !tenant_col.is_empty() {
                format!("scoped(to: {}).from({})", tenant_col, table_nm)
            } else {
                format!("from({})", table_nm)
            };
            return wrap_inline_prediction_json(&pred, line0, char0);
        }
    }

    // 4. Inside/after `match <expr> {` -> predict exhaustive enum arms from AST
    let prev_nonempty = (0..line0)
        .rev()
        .find_map(|li| {
            let t = lines.get(li)?.trim();
            if t.is_empty() { None } else { Some((li, t)) }
        });
    if trimmed.is_empty() {
        if let Some((_, prev_t)) = prev_nonempty {
            if let Some(rest) = prev_t.strip_prefix("match ") {
                if let Some(subj) = rest.strip_suffix('{') {
                    let subj_nm = subj.trim();
                    let ty_name = resolve_receiver_type(doc, subj_nm)
                        .unwrap_or_else(|| "Option".to_string());
                    if let Some(variants) = collect_enum_variants(doc, &ty_name) {
                        let base_nm = strip_generic_base(&ty_name);
                        let mut arm_lines = Vec::new();
                        for (vname, arity) in variants {
                            if arity == 0 {
                                arm_lines.push(format!("{}.{} => {{ }}", base_nm, vname));
                            } else {
                                let binds: Vec<String> = (0..arity)
                                    .map(|k| if arity == 1 { "v".to_string() } else { format!("v{}", k) })
                                    .collect();
                                arm_lines.push(format!(
                                    "{}.{}({}) => {{ }}",
                                    base_nm,
                                    vname,
                                    binds.join(", ")
                                ));
                            }
                        }
                        let joined = arm_lines.join(&format!("\n{}", indent));
                        return wrap_inline_prediction_json(&joined, line0, char0);
                    }
                }
            }

            // 5. Right after `let x = Own.new(...)` / `Text.new()` / `List.new()` / `Bytes.new()` -> predict `always { x.free() }`
            if (prev_t.starts_with("let ") || prev_t.starts_with("var "))
                && (prev_t.contains("Own.new(")
                    || prev_t.contains("Text.new(")
                    || prev_t.contains("List.new(")
                    || prev_t.contains("Map.new(")
                    || prev_t.contains("Set.new(")
                    || prev_t.contains("Bytes.new("))
            {
                let after_kw = prev_t
                    .strip_prefix("let ")
                    .or_else(|| prev_t.strip_prefix("var "))
                    .unwrap_or("");
                let var_nm: String = after_kw
                    .trim_start()
                    .strip_prefix("secret ")
                    .unwrap_or(after_kw.trim_start())
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !var_nm.is_empty() {
                    let pred = format!("always {{\n{}    {}.free()\n{}}}", indent, var_nm, indent);
                    return wrap_inline_prediction_json(&pred, line0, char0);
                }
            }
        }
    }

    // 6. Task header scaffold prediction (`task <name>` with no body yet)
    if trimmed.starts_with("task ") && !trimmed.contains('{') && !trimmed.contains("allow:") {
        let is_rt = trimmed.contains("loop") || trimmed.contains("rt") || trimmed.contains("ctrl");
        let pred = if is_rt {
            format!(
                "\n{}    every: 500.us\n{}    memory: noHeap\n{}    allow: [canBus, console]\n{}{{\n{}    \n{}}}",
                indent, indent, indent, indent, indent, indent
            )
        } else {
            format!(
                "\n{}    memory: noHeap\n{}    allow: [console]\n{}{{\n{}    \n{}}}",
                indent, indent, indent, indent, indent
            )
        };
        return wrap_inline_prediction_json(&pred, line0, char0);
    }

    // 6b. Record literal next-field inline prediction (`RecordName {\n    field: `)
    if trimmed.is_empty() || trimmed.ends_with(',') {
        if let Some((rec_name, used_fields)) = detect_enclosing_record_literal(&doc.text, line0, char0) {
            for item in doc.module.items.iter().chain(doc.imported.iter().flat_map(|(_, m)| m.items.iter())) {
                if let Item::Record(r) = item {
                    if r.name == rec_name {
                        if let Some(f) = r.fields.iter().find(|fl| !used_fields.contains(&fl.name)) {
                            let sep = if trimmed.ends_with(',') { " " } else { "" };
                            return wrap_inline_prediction_json(&format!("{}{}: ", sep, f.name), line0, char0);
                        }
                    }
                }
            }
        }
    }

    // 7. Diagnostic-driven inline repair prediction near cursor
    for d in doc.diags.iter().filter(|d| d.span.file_id == 0) {
        let dl0 = d.span.line.saturating_sub(1);
        if dl0.abs_diff(line0) <= 1 && d.severity == Severity::Error {
            if d.code == "E0407" && trimmed.starts_with("import c \"") && !trimmed.contains("@wcet") {
                return wrap_inline_prediction_json("@wcet(ns: 1000) ", line0, prefix.len() - trimmed.len());
            }
            if d.code == "E0510" && trimmed.ends_with("to ") {
                let key_nm = secrets.first().map(String::as_str).unwrap_or("deviceKey");
                return wrap_inline_prediction_json(
                    &format!("console // wrap secret with encrypt(val, using: {})", key_nm),
                    line0,
                    char0,
                );
            }
        }
    }

    // 8. Type annotation prediction (`let att:` / `var x:` / `param:` / `-> `)
    if (trimmed.starts_with("let ") || trimmed.starts_with("var ") || trimmed.starts_with("func "))
        && (trimmed.ends_with(':') || trimmed.ends_with(": ") || trimmed.ends_with("->") || trimmed.ends_with("-> "))
    {
        let pad = if trimmed.ends_with(':') || trimmed.ends_with("->") { " " } else { "" };
        if let Some(rec) = doc.module.items.iter().chain(doc.imported.iter().flat_map(|(_, m)| m.items.iter())).find_map(|it| match it {
            Item::Record(r) => Some(r.name.as_str()),
            _ => None,
        }) {
            if trimmed.contains("att") || trimmed.contains("Att") {
                return wrap_inline_prediction_json(&format!("{}{}", pad, rec), line0, char0);
            }
        }
        let guess = if trimmed.contains("name") || trimmed.contains("msg") || trimmed.contains("key") || trimmed.contains("url") {
            "str"
        } else if trimmed.contains("ok") || trimmed.contains("is") || trimmed.contains("has") {
            "bool"
        } else {
            "i64"
        };
        return wrap_inline_prediction_json(&format!("{}{}", pad, guess), line0, char0);
    }

    // 9. Partial token ghost-text predictions (`ret`, `alw`, `mem`, `all`, `req`, `ens`, `thr`, or local/fn prefix)
    let partial_tok: String = trimmed
        .chars()
        .rev()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if !partial_tok.is_empty() && partial_tok == trimmed {
        for (kw_full, insert_full) in [
            ("return", "return "),
            ("always", "always {\n"),
            ("memory", "memory: noHeap"),
            ("allow", "allow: []"),
            ("requires", "requires: "),
            ("ensures", "ensures: "),
            ("throws", "throws(str)"),
            ("func", "func "),
        ] {
            if kw_full.starts_with(&partial_tok) && kw_full.len() > partial_tok.len() {
                let suffix = &insert_full[partial_tok.len()..];
                return wrap_inline_prediction_json(suffix, line0, char0);
            }
        }
        for (lname, _, _) in collect_local_vars_in_scope(doc, line0) {
            if lname.starts_with(&partial_tok) && lname.len() > partial_tok.len() {
                return wrap_inline_prediction_json(&lname[partial_tok.len()..], line0, char0);
            }
        }
        for item in &doc.module.items {
            if let Item::Func(f) = item {
                if f.name.starts_with(&partial_tok) && f.name.len() > partial_tok.len() {
                    return wrap_inline_prediction_json(&format!("{}(", &f.name[partial_tok.len()..]), line0, char0);
                }
            }
        }
    }

    // 10. Empty line inside an active block -> contextual `return` or `send ... to console`
    if trimmed.is_empty() {
        let line1 = line0 + 1;
        for item in &doc.module.items {
            match item {
                Item::Func(f) if find_enclosing_item_range(&doc.module, line1).is_some_and(|(s, _)| s == f.span.line) => {
                    if let Some(rt) = &f.return_type {
                        let rname = format_type(rt);
                        let locals = collect_local_vars_in_scope(doc, line0);
                        if let Some((v, _, _)) = locals.iter().rev().find(|(_, ty, _)| ty.as_deref() == Some(rname.as_str())) {
                            return wrap_inline_prediction_json(&format!("return {}", v), line0, char0);
                        }
                        let def_val = match rname.as_str() {
                            "bool" => "true",
                            "str" => "\"\"",
                            "f64" | "f32" => "0.0",
                            _ => "0",
                        };
                        return wrap_inline_prediction_json(&format!("return {}", def_val), line0, char0);
                    }
                }
                Item::Task(t)
                    if find_enclosing_item_range(&doc.module, line1)
                        .is_some_and(|(s, _)| s == t.span.line)
                        && t.allow.iter().flatten().any(|c| c == "console") =>
                {
                    return wrap_inline_prediction_json("send \"ok\" to console", line0, char0);
                }
                Item::Route(rt)
                    if find_enclosing_item_range(&doc.module, line1)
                        .is_some_and(|(s, _)| s == rt.span.line)
                        && rt.allow.iter().flatten().any(|c| c == "console") =>
                {
                    return wrap_inline_prediction_json("send \"{\\\"ok\\\":true}\" to console", line0, char0);
                }
                _ => {}
            }
        }
    }

    "{\"items\":[]}".to_string()
}
