use std::collections::{HashMap, HashSet};

use mulk_ast::*;

/// Converts `CamelCase` / `PascalCase` names to lowercase `snake_case` for SQL table/column matching.
pub fn to_snake_case(name: &str) -> String {
    let mut out = String::new();
    for (i, ch) in name.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct DbColumnMeta {
    pub mulk_name: String,
    pub sql_name: String,
    pub sql_type: &'static str,
    pub nullable: bool,
    pub is_key: bool,
    pub is_unique: bool,
    pub is_index: bool,
    pub is_encrypted: bool,
    pub is_version: bool,
    pub is_secret: bool,
    pub default_sql: Option<String>,
    pub check_sql: Option<String>,
    pub foreign_ref: Option<(String, String, Option<String>)>,
}

#[derive(Debug, Clone)]
pub struct DbIndexMeta {
    pub name: String,
    pub columns: Vec<String>,
    pub using_kind: Option<String>,
    pub where_clause: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DbTableMeta {
    pub record_name: String,
    pub sql_name: String,
    pub tenant_scope: Option<String>,
    pub has_outbox: bool,
    pub composite_pk: Vec<String>,
    pub indexes: Vec<DbIndexMeta>,
    pub table_checks: Vec<String>,
    pub columns: Vec<DbColumnMeta>,
}

pub fn map_mulk_type_to_sql(ty: &TypeExpr) -> &'static str {
    match ty.name.as_str() {
        "Uuid" | "Muid" => "TEXT",
        "Email" | "Text" | "str" | "Slug" | "Url" | "Ipv4" | "Hostname" | "IsoDate" | "SemVer" => "TEXT",
        "Int" | "i64" | "i32" | "i16" | "i8" | "u64" | "u32" | "u16" | "u8" | "Port" | "Money" => "BIGINT",
        "f64" | "f32" | "f16" | "bf16" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters" => "DOUBLE PRECISION",
        "Bool" | "bool" => "BOOLEAN",
        "Timestamp" => "TIMESTAMPTZ",
        "Tensor" => "VECTOR",
        _ => "TEXT",
    }
}

fn render_sql_literal(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Int { raw, .. } => Some(raw.replace('_', "")),
        ExprKind::Float { raw, .. } => Some(raw.replace('_', "")),
        ExprKind::Unary { op: UnaryOp::Neg, expr: inner } => {
            render_sql_literal(inner).map(|v| format!("-{}", v))
        }
        ExprKind::Bool(b) => Some(if *b { "TRUE".to_string() } else { "FALSE".to_string() }),
        ExprKind::LeadingDot(v) => Some(format!("'{}'", v)),
        ExprKind::String(s) => Some(format!("'{}'", s.replace('\'', "''"))),
        ExprKind::Call { callee, .. } => {
            if matches!(&callee.kind, ExprKind::Ident(n) if n == "defaultNow") {
                Some("CURRENT_TIMESTAMP".to_string())
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn collect_table_metadata<'a>(modules: impl Iterator<Item = &'a Module>) -> HashMap<String, DbTableMeta> {
    let mut out = HashMap::new();
    for m in modules {
        for item in &m.items {
            if let Item::Record(r) = item {
                if !r.is_table {
                    continue;
                }
                let sql_table = to_snake_case(&r.name);
                let has_outbox = r.attributes.iter().any(|a| a.starts_with("@outbox"));
                let mut composite_pk = Vec::new();
                let mut extra_indexes = Vec::new();
                for attr in &r.attributes {
                    if attr.starts_with("@primaryKey(") {
                        let inner = attr.trim_start_matches("@primaryKey(").trim_end_matches(')');
                        for p in inner.split(',') {
                            let pk = to_snake_case(p.trim());
                            if !pk.is_empty() {
                                composite_pk.push(pk);
                            }
                        }
                    } else if attr.starts_with("@index(") {
                        let inner = attr.trim_start_matches("@index(").trim_end_matches(')');
                        let mut cols = Vec::new();
                        let mut using_kind = None;
                        let mut where_clause = None;
                        for part in inner.split(',') {
                            let pt = part.trim();
                            if let Some(w) = pt.strip_prefix("where:") {
                                where_clause = Some(w.trim().trim_matches('"').to_string());
                            } else if let Some(u) = pt.strip_prefix("using:") {
                                using_kind = Some(u.trim().trim_start_matches('.').to_string());
                            } else if !pt.contains(':') {
                                let col_tok = to_snake_case(pt.trim());
                                if !col_tok.is_empty() {
                                    cols.push(col_tok);
                                }
                            } else if let Some((col_raw, _dir)) = pt.split_once(':') {
                                let col_tok = to_snake_case(col_raw.trim());
                                if !col_tok.is_empty() && col_tok != "metric" {
                                    cols.push(col_tok);
                                }
                            }
                        }
                        if !cols.is_empty() {
                            extra_indexes.push(DbIndexMeta {
                                name: format!("idx_{}_{}", sql_table, cols.join("_")),
                                columns: cols,
                                using_kind,
                                where_clause,
                            });
                        }
                    }
                }
                let mut table_checks = Vec::new();
                for ens in &r.ensures {
                    if let Some(msg) = &ens.error_msg {
                        table_checks.push(format!("-- ensure: {}", msg));
                    }
                }
                let mut cols = Vec::new();
                for f in &r.fields {
                    let sql_col = to_snake_case(&f.name);
                    let sql_type = map_mulk_type_to_sql(&f.ty);
                    let mut is_key = false;
                    let mut is_unique = false;
                    let mut is_index = false;
                    let mut is_encrypted = false;
                    let mut is_version = false;
                    let mut foreign_ref = None;
                    for ann in &f.annotations {
                        if ann == "@key" {
                            is_key = true;
                        } else if ann == "@unique" {
                            is_unique = true;
                        } else if ann.starts_with("@index") {
                            is_index = true;
                            if ann.contains("using:") || ann.contains("where:") {
                                let inner = ann.trim_start_matches("@index(").trim_end_matches(')');
                                let using_kind = inner
                                    .split(',')
                                    .find_map(|p| p.trim().strip_prefix("using:").map(|s| s.trim().trim_start_matches('.').to_string()));
                                let where_clause = inner
                                    .split(',')
                                    .find_map(|p| p.trim().strip_prefix("where:").map(|s| s.trim().trim_matches('"').to_string()));
                                extra_indexes.push(DbIndexMeta {
                                    name: format!("idx_{}_{}", sql_table, sql_col),
                                    columns: vec![sql_col.clone()],
                                    using_kind,
                                    where_clause,
                                });
                            }
                        } else if ann.starts_with("@encrypted") {
                            is_encrypted = true;
                        } else if ann == "@version" {
                            is_version = true;
                        } else if ann.starts_with("@foreign(") {
                            let inner = ann.trim_start_matches("@foreign(").trim_end_matches(')');
                            let mut parts = inner.split(',');
                            let target_pair = parts.next().unwrap_or("").trim();
                            let on_del = parts.find_map(|p| {
                                p.trim()
                                    .strip_prefix("onDelete:")
                                    .map(|s| s.trim().trim_start_matches('.').to_string())
                            });
                            if let Some((tbl, col)) = target_pair.split_once('.') {
                                foreign_ref = Some((to_snake_case(tbl.trim()), to_snake_case(col.trim()), on_del));
                            }
                        }
                    }
                    let check_sql = if let Some((lo, hi)) = &f.limit {
                        if let (Some(l_s), Some(h_s)) = (render_sql_literal(lo), render_sql_literal(hi)) {
                            if sql_type == "TEXT" {
                                Some(format!("CHECK (length({}) BETWEEN {} AND {})", sql_col, l_s, h_s))
                            } else {
                                Some(format!("CHECK ({} BETWEEN {} AND {})", sql_col, l_s, h_s))
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let default_sql = f.default_val.as_ref().and_then(render_sql_literal);
                    cols.push(DbColumnMeta {
                        mulk_name: f.name.clone(),
                        sql_name: sql_col,
                        sql_type,
                        nullable: f.ty.optional,
                        is_key,
                        is_unique,
                        is_index,
                        is_encrypted,
                        is_version,
                        is_secret: f.is_secret || is_encrypted,
                        default_sql,
                        check_sql,
                        foreign_ref,
                    });
                }
                let meta = DbTableMeta {
                    record_name: r.name.clone(),
                    sql_name: sql_table.clone(),
                    tenant_scope: r.tenant_scope.clone(),
                    has_outbox,
                    composite_pk,
                    indexes: extra_indexes,
                    table_checks,
                    columns: cols,
                };
                out.insert(sql_table, meta.clone());
                out.insert(r.name.to_lowercase(), meta);
            }
        }
    }
    out
}

pub fn check_db_and_web_program(module: &Module, imported: &[Module], diags: &mut Vec<Diagnostic>) {
    let tables = collect_table_metadata(imported.iter().chain(std::iter::once(module)));
    let mut records: HashMap<String, &RecordDecl> = HashMap::new();
    for m in imported.iter().chain(std::iter::once(module)) {
        for item in &m.items {
            if let Item::Record(r) = item {
                records.insert(r.name.clone(), r);
            }
        }
    }

    // 1. Verify `@foreign`, `@tenantScoped`, and `@primaryKey` schema annotations
    for item in &module.items {
        if let Item::Record(r) = item {
            if !r.is_table {
                continue;
            }
            if let Some(scope_col) = &r.tenant_scope {
                if !r
                    .fields
                    .iter()
                    .any(|f| &f.name == scope_col || to_snake_case(&f.name) == to_snake_case(scope_col))
                {
                    diags.push(Diagnostic::error(
                        "E0602",
                        format!(
                            "`@tenantScoped({})` on table `{}` references missing column `{}`",
                            scope_col, r.name, scope_col
                        ),
                        r.span,
                    ));
                }
            }
            for f in &r.fields {
                for ann in &f.annotations {
                    if ann.starts_with("@foreign(") {
                        let inner = ann.trim_start_matches("@foreign(").trim_end_matches(')');
                        let target_pair = inner.split(',').next().unwrap_or("").trim();
                        if let Some((tname, cname)) = target_pair.split_once('.') {
                            let sql_t = to_snake_case(tname.trim());
                            let sql_c = to_snake_case(cname.trim());
                            match tables.get(&sql_t) {
                                None => {
                                    diags.push(Diagnostic::error(
                                        "E0601",
                                        format!("`@foreign({})` references unknown table `{}`", target_pair, tname.trim()),
                                        f.span,
                                    ));
                                }
                                Some(tbl) => {
                                    if f.ty.name == "Muid" {
                                        if let Some(TypeArg::Type(phantom)) = f.ty.generics.first() {
                                            if to_snake_case(&phantom.name) != sql_t {
                                                diags.push(Diagnostic::error(
                                                    "E0601",
                                                    format!(
                                                        "`Muid<{}>` on `{}.{}` does not match `@foreign({})`",
                                                        phantom.name, r.name, f.name, target_pair
                                                    ),
                                                    f.span,
                                                ));
                                            }
                                        }
                                    }
                                    if !tbl.columns.iter().any(|c| c.sql_name == sql_c || c.mulk_name == cname.trim()) {
                                        diags.push(Diagnostic::error(
                                            "E0601",
                                            format!(
                                                "`@foreign({})` references unknown column `{}` on `{}`",
                                                target_pair,
                                                cname.trim(),
                                                tbl.record_name
                                            ),
                                            f.span,
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Verify routes for duplicates / conflicts [E0701] and 0-RTT safety [E0702]
    let mut seen_routes: HashSet<(String, String)> = HashSet::new();
    for item in &module.items {
        if let Item::Route(rt) = item {
            let key = (rt.method.to_uppercase(), rt.path.clone());
            if !seen_routes.insert(key.clone()) {
                diags.push(Diagnostic::error(
                    "E0701",
                    format!("duplicate route definition `{} {}`", key.0, key.1),
                    rt.span,
                ));
            }
            if (rt.expose.iter().any(|e| e.contains("zeroRtt") || e.contains("0rtt")))
                && matches!(rt.method.to_uppercase().as_str(), "POST" | "PUT" | "PATCH" | "DELETE")
                && !rt.idempotent
            {
                diags.push(Diagnostic::error(
                    "E0702",
                    format!("mutating route `{} {}` exposed to QUIC 0-RTT must declare `@idempotent`", rt.method, rt.path),
                    rt.span,
                ));
            }
        }
    }

    // 3. Offline SQL, builder chains, @tenantScoped anti-BOLA [E0602], table permissions [E0603],
    //    projection mismatch [E0604], and implicit lazy relation access [E0605]
    for item in &module.items {
        match item {
            Item::Task(t) => {
                let db_ctx = DbAllowCtx::from_allow(t.allow.as_deref(), t.system_admin);
                check_block_db(&t.body, &tables, &records, &db_ctx, &HashMap::new(), diags);
            }
            Item::Func(f) => {
                let db_ctx = DbAllowCtx::from_allow(f.allow.as_deref(), f.system_admin);
                check_block_db(&f.body, &tables, &records, &db_ctx, &HashMap::new(), diags);
            }
            Item::Impl(im) => {
                for f in &im.methods {
                    let db_ctx = DbAllowCtx::from_allow(f.allow.as_deref(), f.system_admin);
                    check_block_db(&f.body, &tables, &records, &db_ctx, &HashMap::new(), diags);
                }
            }
            Item::Route(rt) => {
                let db_ctx = DbAllowCtx::from_allow(rt.allow.as_deref(), false);
                check_block_db(&rt.body, &tables, &records, &db_ctx, &HashMap::new(), diags);
            }
            Item::Test(t) => {
                let db_ctx = DbAllowCtx::from_allow(t.allow.as_deref(), false);
                check_block_db(&t.body, &tables, &records, &db_ctx, &HashMap::new(), diags);
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct DbAllowCtx {
    read_only: bool,
    system_admin: bool,
    allowed_tables: Option<Vec<String>>,
}

impl DbAllowCtx {
    fn from_allow(allow: Option<&[String]>, system_admin: bool) -> Self {
        let mut ctx = Self {
            system_admin,
            ..Default::default()
        };
        if let Some(caps) = allow {
            for c in caps {
                if c.contains("dbReadOnly") || c.contains("db.readOnly") {
                    ctx.read_only = true;
                }
                if (c.contains("db.only(") || c.contains("db.readOnly(")) && c.contains("tables:") {
                    let mut tbls = ctx.allowed_tables.take().unwrap_or_default();
                    let after = c.split("tables:").nth(1).unwrap_or("");
                    let mut in_quote = false;
                    let mut cur = String::new();
                    for ch in after.chars() {
                        if ch == '"' {
                            if in_quote && !cur.is_empty() {
                                tbls.push(to_snake_case(&cur));
                                cur.clear();
                            }
                            in_quote = !in_quote;
                        } else if in_quote {
                            cur.push(ch);
                        }
                    }
                    ctx.allowed_tables = Some(tbls);
                }
            }
        }
        ctx
    }
}

fn check_block_db(
    block: &Block,
    tables: &HashMap<String, DbTableMeta>,
    records: &HashMap<String, &RecordDecl>,
    ctx: &DbAllowCtx,
    row_envs: &HashMap<String, (String, Vec<String>)>,
    diags: &mut Vec<Diagnostic>,
) {
    let mut local_rows = row_envs.clone();
    for stmt in &block.stmts {
        match stmt {
            Stmt::Let { name, value, .. } => {
                check_expr_db(value, tables, records, ctx, &local_rows, diags);
                if let Some(info) = infer_builder_row_table(&value.kind) {
                    local_rows.insert(name.clone(), info);
                }
            }
            Stmt::Assign { target, value, .. } => {
                check_expr_db(target, tables, records, ctx, &local_rows, diags);
                check_expr_db(value, tables, records, ctx, &local_rows, diags);
            }
            Stmt::Send { value, target, .. } => {
                check_expr_db(value, tables, records, ctx, &local_rows, diags);
                check_expr_db(target, tables, records, ctx, &local_rows, diags);
            }
            Stmt::Expr { expr: value, .. } => {
                check_expr_db(value, tables, records, ctx, &local_rows, diags);
            }
            Stmt::Return { value: Some(v), .. } => {
                check_expr_db(v, tables, records, ctx, &local_rows, diags);
            }
            Stmt::For { start, end, body, .. } => {
                check_expr_db(start, tables, records, ctx, &local_rows, diags);
                check_expr_db(end, tables, records, ctx, &local_rows, diags);
                check_block_db(body, tables, records, ctx, &local_rows, diags);
            }
            Stmt::ForEach { iter, body, .. } => {
                check_expr_db(iter, tables, records, ctx, &local_rows, diags);
                check_block_db(body, tables, records, ctx, &local_rows, diags);
            }
            Stmt::While { cond, body, .. } => {
                check_expr_db(cond, tables, records, ctx, &local_rows, diags);
                check_block_db(body, tables, records, ctx, &local_rows, diags);
            }
            Stmt::If { cond, then_block, else_block, .. } => {
                check_expr_db(cond, tables, records, ctx, &local_rows, diags);
                check_block_db(then_block, tables, records, ctx, &local_rows, diags);
                if let Some(eb) = else_block {
                    check_block_db(eb, tables, records, ctx, &local_rows, diags);
                }
            }
            Stmt::IfLet { name, expr, then_block, else_block, .. } => {
                check_expr_db(expr, tables, records, ctx, &local_rows, diags);
                let mut child = local_rows.clone();
                if let Some(info) = infer_builder_row_table(&expr.kind) {
                    child.insert(name.clone(), info);
                }
                check_block_db(then_block, tables, records, ctx, &child, diags);
                if let Some(eb) = else_block {
                    check_block_db(eb, tables, records, ctx, &local_rows, diags);
                }
            }
            Stmt::Structured { body, .. } | Stmt::Cleanup { body, .. } | Stmt::Block(body) => {
                check_block_db(body, tables, records, ctx, &local_rows, diags);
            }
            _ => {}
        }
    }
}

fn infer_builder_row_table(kind: &ExprKind) -> Option<(String, Vec<String>)> {
    if let ExprKind::Call { callee, .. } = kind {
        let mut chain = Vec::new();
        collect_chain_calls(callee, &mut chain);
        let mut tbl = None;
        let mut joins = Vec::new();
        for (method, args) in &chain {
            if method == "from" {
                if let Some(a0) = args.first() {
                    if let ExprKind::Ident(n) = &a0.value.kind {
                        tbl = Some(to_snake_case(n));
                    }
                }
            } else if matches!(method.as_str(), "join" | "include") {
                if let Some(a0) = args.first() {
                    if let ExprKind::Ident(n) = &a0.value.kind {
                        joins.push(n.to_lowercase());
                    }
                }
            }
        }
        return tbl.map(|t| (t, joins));
    }
    None
}

fn collect_chain_calls<'a>(expr: &'a Expr, out: &mut Vec<(String, &'a [CallArg])>) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            if let ExprKind::Member { target, member } = &callee.kind {
                collect_chain_calls(target, out);
                out.push((member.clone(), args.as_slice()));
            } else if let ExprKind::Ident(id) = &callee.kind {
                out.push((id.clone(), args.as_slice()));
            }
        }
        ExprKind::Member { target, .. } => collect_chain_calls(target, out),
        ExprKind::OrFail { expr: inner, .. } | ExprKind::Paren(inner) => collect_chain_calls(inner, out),
        _ => {}
    }
}

fn check_expr_db(
    expr: &Expr,
    tables: &HashMap<String, DbTableMeta>,
    records: &HashMap<String, &RecordDecl>,
    ctx: &DbAllowCtx,
    row_envs: &HashMap<String, (String, Vec<String>)>,
    diags: &mut Vec<Diagnostic>,
) {
    check_expr_db_inner(expr, tables, records, ctx, row_envs, true, diags);
}

fn check_expr_db_inner(
    expr: &Expr,
    tables: &HashMap<String, DbTableMeta>,
    records: &HashMap<String, &RecordDecl>,
    ctx: &DbAllowCtx,
    row_envs: &HashMap<String, (String, Vec<String>)>,
    check_builder: bool,
    diags: &mut Vec<Diagnostic>,
) {
    match &expr.kind {
        ExprKind::Member { target, member } | ExprKind::OptionalChain { target, member } => {
            check_expr_db_inner(target, tables, records, ctx, row_envs, check_builder, diags);
            if let ExprKind::Ident(var_name) = &target.kind {
                if let Some((_tbl, joined)) = row_envs.get(var_name) {
                    let mem_low = member.to_lowercase();
                    let sing = mem_low.trim_end_matches('s').to_string();
                    let matches_other_table = tables.keys().any(|tk| tk == &mem_low || tk == &format!("{}s", mem_low) || tk == &sing);
                    if matches_other_table && !joined.iter().any(|j| j == &mem_low || j == &format!("{}s", mem_low) || j.trim_end_matches('s') == sing) {
                        diags.push(
                            Diagnostic::error(
                                "E0605",
                                format!("implicit lazy relation `{}.{}` forbidden (N+1 prevention)", var_name, member),
                                expr.span,
                            )
                            .with_hint("load related rows explicitly using `.join(...)` or `.include(...)`"),
                        );
                    }
                }
            }
        }
        ExprKind::Call { callee, args } => {
            // Recurse into callee with `check_builder = false` so chained calls
            // (`db.from(...).select(...).first()`) are verified once at the outermost node.
            check_expr_db_inner(callee, tables, records, ctx, row_envs, false, diags);
            for a in args {
                check_expr_db_inner(&a.value, tables, records, ctx, row_envs, true, diags);
            }

            if check_builder {
                let mut chain: Vec<(String, &[CallArg])> = Vec::new();
                collect_chain_calls(expr, &mut chain);
                if chain.iter().any(|(m, _)| m == "from") {
                    verify_builder_chain(&chain, expr.span, tables, records, ctx, diags);
                }
            }

            let leaf = match &callee.kind {
                ExprKind::Ident(s) => s.as_str(),
                ExprKind::Member { member, .. } => member.as_str(),
                _ => "",
            };
            if matches!(leaf, "dbSql" | "sql" | "dbQueryParam") && !args.is_empty() {
                let sql_arg = if args.len() >= 2 && matches!(leaf, "dbSql" | "sql" | "dbQueryParam") {
                    &args[1].value
                } else {
                    &args[0].value
                };
                let mut scoped = false;
                let mut chain_check = Vec::new();
                collect_chain_calls(callee, &mut chain_check);
                if chain_check.iter().any(|(m, _)| m == "scoped") {
                    scoped = true;
                }
                match &sql_arg.kind {
                    ExprKind::String(sql_text) => {
                        verify_static_sql(sql_text, sql_arg.span, tables, ctx, scoped, diags);
                    }
                    _ if matches!(sql_arg.kind, ExprKind::Ident(_)) => {
                        diags.push(
                            Diagnostic::error(
                                "E0601",
                                format!("dynamic runtime string passed to `{}`; use compile-time literal SQL with `\\(...)` parameters", leaf),
                                sql_arg.span,
                            )
                            .with_hint("replace variable SQL string with compile-time literal SQL `\"SELECT ...\"`"),
                        );
                    }
                    _ => {}
                }
            }
            if ctx.read_only
                && matches!(
                    leaf,
                    "dbInsertRow" | "dbUpdateVersioned" | "update" | "insert" | "delete" | "decrement"
                )
            {
                diags.push(Diagnostic::error(
                    "E0603",
                    format!("mutating DB operation `{}` forbidden under `dbReadOnly` capability", leaf),
                    expr.span,
                ));
            }
        }
        ExprKind::Closure { body, .. } | ExprKind::Block(body) => {
            check_block_db(body, tables, records, ctx, row_envs, diags);
        }
        ExprKind::Binary { left, right, .. }
        | ExprKind::Latest { expr: left, fallback: right }
        | ExprKind::Coalesce { opt: left, fallback: right }
        | ExprKind::Index { target: left, index: right } => {
            check_expr_db(left, tables, records, ctx, row_envs, diags);
            check_expr_db(right, tables, records, ctx, row_envs, diags);
        }
        ExprKind::OrFail { expr: inner, err } => {
            check_expr_db_inner(inner, tables, records, ctx, row_envs, check_builder, diags);
            check_expr_db(err, tables, records, ctx, row_envs, diags);
        }
        ExprKind::IfExpr {
            cond,
            then_expr,
            else_expr,
        } => {
            check_expr_db(cond, tables, records, ctx, row_envs, diags);
            check_expr_db(then_expr, tables, records, ctx, row_envs, diags);
            check_expr_db(else_expr, tables, records, ctx, row_envs, diags);
        }
        ExprKind::Paren(inner) => {
            check_expr_db_inner(inner, tables, records, ctx, row_envs, check_builder, diags);
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Secret(inner)
        | ExprKind::Ownership { expr: inner, .. } => check_expr_db(inner, tables, records, ctx, row_envs, diags),
        _ => {}
    }
}

fn verify_builder_chain(
    chain: &[(String, &[CallArg])],
    span: Span,
    tables: &HashMap<String, DbTableMeta>,
    records: &HashMap<String, &RecordDecl>,
    ctx: &DbAllowCtx,
    diags: &mut Vec<Diagnostic>,
) {
    let scoped = chain.iter().any(|(m, _)| m == "scoped");
    let mut primary_table: Option<&DbTableMeta> = None;
    for (method, args) in chain {
        if matches!(method.as_str(), "from" | "join" | "include" | "update" | "insert" | "delete") {
            if let Some(arg0) = args.first() {
                if let ExprKind::Ident(tname) = &arg0.value.kind {
                    let key = to_snake_case(tname);
                    if let Some(meta) = tables.get(&key) {
                        if method == "from" {
                            primary_table = Some(meta);
                        }
                        if let Some(ref allow_t) = ctx.allowed_tables {
                            if !allow_t.iter().any(|a| to_snake_case(a) == meta.sql_name) {
                                diags.push(Diagnostic::error(
                                    "E0603",
                                    format!("table `{}` is outside `db.only(tables: [...])` capability", meta.sql_name),
                                    arg0.value.span,
                                ));
                            }
                        }
                    } else if !tables.is_empty() {
                        diags.push(Diagnostic::error(
                            "E0601",
                            format!("unknown `table record` `{}` in query builder", tname),
                            arg0.value.span,
                        ));
                    }
                }
            }
        }
        if method == "select" {
            if let (Some(meta), Some(arg0)) = (primary_table, args.first()) {
                if let ExprKind::Ident(rec_name) = &arg0.value.kind {
                    if let Some(summary_rec) = records.get(rec_name) {
                        for sf in &summary_rec.fields {
                            let sf_snake = to_snake_case(&sf.name);
                            if !meta
                                .columns
                                .iter()
                                .any(|c| c.mulk_name == sf.name || c.sql_name == sf_snake)
                            {
                                diags.push(
                                    Diagnostic::error(
                                        "E0604",
                                        format!(
                                            "projection `{}.{}` does not match any column on table `{}`",
                                            rec_name, sf.name, meta.record_name
                                        ),
                                        arg0.value.span,
                                    )
                                    .with_hint("add a matching column or remove the unknown summary field"),
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    let is_terminal = chain
        .last()
        .is_some_and(|(m, _)| matches!(m.as_str(), "all" | "first" | "exec" | "count"));
    if is_terminal {
        if let Some(meta) = primary_table {
            if let Some(scope_col) = &meta.tenant_scope {
                if !scoped && !ctx.system_admin {
                    diags.push(
                        Diagnostic::error(
                            "E0602",
                            format!(
                                "query against `@tenantScoped({})` table `{}` requires `db.scoped(to: org)` (or `@systemAdmin`)",
                                scope_col, meta.record_name
                            ),
                            span,
                        )
                        .with_hint("start the chain with `db.scoped(to: org).from(...)`"),
                    );
                }
            }
        }
    }
}

fn verify_static_sql(
    sql: &str,
    span: Span,
    tables: &HashMap<String, DbTableMeta>,
    ctx: &DbAllowCtx,
    scoped: bool,
    diags: &mut Vec<Diagnostic>,
) {
    let upper = sql.to_uppercase();
    let trimmed = upper.trim_start();
    if ctx.read_only
        && (trimmed.starts_with("INSERT")
            || trimmed.starts_with("UPDATE")
            || trimmed.starts_with("DELETE")
            || trimmed.starts_with("DROP")
            || trimmed.starts_with("ALTER"))
    {
        diags.push(Diagnostic::error(
            "E0603",
            "mutating SQL statement forbidden under `dbReadOnly` capability",
            span,
        ));
    }

    if tables.is_empty() {
        return;
    }

    // Collect CTE names declared in WITH cte_name AS (...) so they are recognized alongside tables
    let mut cte_names: HashSet<String> = HashSet::new();
    let tokens: Vec<&str> = sql
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | ';'))
        .filter(|s| !s.is_empty())
        .collect();
    for i in 0..tokens.len() {
        if (tokens[i].eq_ignore_ascii_case("WITH") || tokens[i].eq_ignore_ascii_case("RECURSIVE"))
            && i + 2 < tokens.len()
        {
            let candidate = tokens[i + 1].to_ascii_lowercase();
            if tokens[i + 2].eq_ignore_ascii_case("AS") {
                cte_names.insert(candidate);
            }
        }
    }

    let mut referenced_tables: Vec<&DbTableMeta> = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        let up = tok.to_ascii_uppercase();
        if matches!(up.as_str(), "FROM" | "INTO" | "UPDATE" | "JOIN") {
            if let Some(tname) = tokens.get(idx + 1) {
                let raw_t = tname.trim_matches(|c| c == '"' || c == '`');
                if cte_names.contains(&raw_t.to_ascii_lowercase()) {
                    continue;
                }
                let key = to_snake_case(raw_t);
                if let Some(meta) = tables.get(&key) {
                    referenced_tables.push(meta);
                    if let Some(ref allow_t) = ctx.allowed_tables {
                        if !allow_t.iter().any(|a| to_snake_case(a) == meta.sql_name) {
                            diags.push(Diagnostic::error(
                                "E0603",
                                format!("table `{}` is outside `db.only(tables: [...])` capability", meta.sql_name),
                                span,
                            ));
                        }
                    }
                } else {
                    diags.push(Diagnostic::error(
                        "E0601",
                        format!("SQL references unknown table `{}` (no matching `table record`)", tname),
                        span,
                    ));
                    return;
                }
            }
        }
    }

    if let Some(meta) = referenced_tables.first().copied() {
        if let (Some(sel_pos), Some(from_pos)) = (upper.find("SELECT"), upper.find("FROM")) {
            if sel_pos < from_pos {
                let proj = &sql[sel_pos + 6..from_pos];
                for part in proj.split(',') {
                    let clean = part.split_whitespace().next().unwrap_or("").trim();
                    if clean.is_empty()
                        || clean == "*"
                        || clean.contains('(')
                        || clean.contains("<=>")
                        || clean.starts_with("\\(")
                    {
                        continue;
                    }
                    let bare = clean.split('.').next_back().unwrap_or(clean).trim();
                    let found_in_any = referenced_tables.iter().any(|t| {
                        t.columns
                            .iter()
                            .any(|c| c.sql_name == bare || to_snake_case(&c.mulk_name) == bare)
                    });
                    if !found_in_any {
                        diags.push(Diagnostic::error(
                            "E0601",
                            format!("column `{}` does not exist on table `{}`", bare, meta.record_name),
                            span,
                        ));
                    }
                }
            }
        }

        for rmeta in &referenced_tables {
            if let Some(scope_col) = &rmeta.tenant_scope {
                let scope_snake = to_snake_case(scope_col);
                let sql_lower = sql.to_ascii_lowercase();
                let has_where_scope = upper.contains("WHERE")
                    && (sql_lower.contains(&scope_snake) || sql_lower.contains(&scope_col.to_ascii_lowercase()));
                if !scoped && !ctx.system_admin && !has_where_scope {
                    diags.push(
                        Diagnostic::error(
                            "E0602",
                            format!(
                                "query against `@tenantScoped({})` table `{}` must scope by `{}` (`db.scoped(to: org)` or WHERE clause)",
                                scope_col, rmeta.record_name, scope_snake
                            ),
                            span,
                        )
                        .with_hint("pass an OwnerScope via `db.scoped(to: org)` or filter on the tenant column in WHERE"),
                    );
                }
            }
        }
    }
}
