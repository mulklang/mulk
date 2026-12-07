pub mod checks;
pub mod db;
pub mod ed25519;
pub mod imports;
pub mod manifest;
pub mod ownership;
pub mod realtime;
pub mod tensor;
pub mod units;

use std::collections::{HashMap, HashSet};

use mulk_ast::*;

pub struct SemaResult {
    pub diagnostics: Vec<Diagnostic>,
}

pub fn analyze_module(module: &Module) -> SemaResult {
    let (res, _, _) = analyze_program_for_target(module, &[], None, &[]);
    res
}

pub fn analyze_module_for_target(
    module: &Module,
    target: Option<&str>,
) -> (SemaResult, Option<u64>, &'static str) {
    analyze_program_for_target(module, &[], target, &[])
}

pub fn analyze_program_for_target(
    module: &Module,
    imported: &[Module],
    target: Option<&str>,
    c_symbols: &[String],
) -> (SemaResult, Option<u64>, &'static str) {
    let mut diagnostics = Vec::new();
    check_capabilities_program(module, imported, &mut diagnostics);
    check_secret_taint_program(module, imported, &mut diagnostics);
    ownership::check_ownership(module, &mut diagnostics);
    units::check_units(module, &mut diagnostics);
    tensor::check_tensors(module, &mut diagnostics);
    let wcet_ns = realtime::check_realtime_for_target(module, target, &mut diagnostics);
    checks::check_program_contracts_and_safety(module, imported, c_symbols, &mut diagnostics);
    db::check_db_and_web_program(module, imported, &mut diagnostics);
    let target_name = realtime::WcetTarget::from_triple(target).profile().name;
    (SemaResult { diagnostics }, wcet_ns, target_name)
}

// ============================================================================
// Pass 1: Capability Checker (`allow`) — [E0501]
// ============================================================================

const BUILTIN_CAPABILITIES: &[&str] = &[
    "canBus", "npu0", "npu1", "gpu0", "radio", "net", "fs", "files", "env", "clock", "console",
    "stdout", "stderr", "log", "print", "println", "gpio", "uart", "spi", "i2c", "socket", "db",
    "dbReadOnly",
];

const CAPABILITY_IMPORT_ROOTS: &[&str] = &["hal", "io", "net", "fs", "env", "clock"];

fn collect_declared_capabilities(module: &Module) -> HashSet<String> {
    let mut caps: HashSet<String> = BUILTIN_CAPABILITIES.iter().map(|s| (*s).to_string()).collect();

    for imp in &module.imports {
        let is_cap_module = imp
            .path
            .first()
            .is_some_and(|root| CAPABILITY_IMPORT_ROOTS.contains(&root.as_str()));
        if is_cap_module {
            if imp.symbols.is_empty() {
                if let Some(last) = imp.path.last() {
                    caps.insert(last.clone());
                }
            } else {
                for sym in &imp.symbols {
                    caps.insert(sym.clone());
                }
            }
        }
    }

    caps
}

fn collect_func_allows(module: &Module, imported: &[Module]) -> HashMap<String, Vec<String>> {
    let mut map = HashMap::new();
    for m in imported.iter().chain(std::iter::once(module)) {
        for item in &m.items {
            match item {
                Item::Func(f) => {
                    map.insert(f.name.clone(), f.allow.clone().unwrap_or_default());
                }
                Item::Impl(im) => {
                    for method in &im.methods {
                        map.insert(method.name.clone(), method.allow.clone().unwrap_or_default());
                        map.insert(
                            format!("{}.{}", im.target.name, method.name),
                            method.allow.clone().unwrap_or_default(),
                        );
                    }
                }
                _ => {}
            }
        }
    }
    map
}

fn check_capabilities_program(module: &Module, imported: &[Module], diags: &mut Vec<Diagnostic>) {
    let known_caps = collect_declared_capabilities(module);
    let func_allows = collect_func_allows(module, imported);

    for item in &module.items {
        match item {
            Item::Task(t) => {
                let mut allowed: HashSet<String> = HashSet::new();
                for raw in t.allow.as_deref().unwrap_or(&[]) {
                    allowed.insert(raw.clone());
                    allowed.insert(raw.split('.').next().unwrap_or(raw).to_string());
                }
                let mut locals: HashSet<String> = t.params.iter().map(|p| p.name.clone()).collect();
                let mut checker = CapChecker {
                    owner_kind: "task",
                    owner_name: &t.name,
                    allowed: &allowed,
                    known_caps: &known_caps,
                    func_allows: &func_allows,
                    diags,
                };
                checker.visit_block(&t.body, &mut locals);
            }
            Item::Func(f) => {
                let mut allowed: HashSet<String> = HashSet::new();
                for raw in f.allow.as_deref().unwrap_or(&[]) {
                    allowed.insert(raw.clone());
                    allowed.insert(raw.split('.').next().unwrap_or(raw).to_string());
                }
                let mut locals: HashSet<String> = f.params.iter().map(|p| p.name.clone()).collect();
                let mut checker = CapChecker {
                    owner_kind: "func",
                    owner_name: &f.name,
                    allowed: &allowed,
                    known_caps: &known_caps,
                    func_allows: &func_allows,
                    diags,
                };
                checker.visit_block(&f.body, &mut locals);
            }
            Item::Impl(im) => {
                for f in &im.methods {
                    let allowed: HashSet<String> = f.allow.clone().unwrap_or_default().into_iter().collect();
                    let mut locals: HashSet<String> = f.params.iter().map(|p| p.name.clone()).collect();
                    let mut checker = CapChecker {
                        owner_kind: "func",
                        owner_name: &f.name,
                        allowed: &allowed,
                        known_caps: &known_caps,
                        func_allows: &func_allows,
                        diags,
                    };
                    checker.visit_block(&f.body, &mut locals);
                }
            }
            Item::Test(t) => {
                if let Some(allow_list) = &t.allow {
                    let allowed: HashSet<String> = allow_list.iter().cloned().collect();
                    let mut locals = HashSet::new();
                    let mut checker = CapChecker {
                        owner_kind: "test",
                        owner_name: &t.name,
                        allowed: &allowed,
                        known_caps: &known_caps,
                        func_allows: &func_allows,
                        diags,
                    };
                    checker.visit_block(&t.body, &mut locals);
                }
            }
            Item::Record(_) | Item::Enum(_) | Item::Trait(_) => {}
            Item::Route(rt) => {
                let allowed: HashSet<String> = rt
                    .allow
                    .as_ref()
                    .map(|a| {
                        a.iter()
                            .map(|cap| cap.split('.').next().unwrap_or(cap).to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                let mut locals: HashSet<String> = ["db", "req", "path", "query", "headers", "body", "auth", "redis", "queue", "sse", "fleet", "net", "tx", "sp", "out", "row", "o", "orgRow"]
                    .into_iter()
                    .map(str::to_string)
                    .collect();
                let mut checker = CapChecker {
                    owner_kind: "route",
                    owner_name: &rt.path,
                    allowed: &allowed,
                    known_caps: &known_caps,
                    func_allows: &func_allows,
                    diags,
                };
                checker.visit_block(&rt.body, &mut locals);
            }
        }
    }
}

struct CapChecker<'a> {
    owner_kind: &'a str,
    owner_name: &'a str,
    allowed: &'a HashSet<String>,
    known_caps: &'a HashSet<String>,
    func_allows: &'a HashMap<String, Vec<String>>,
    diags: &'a mut Vec<Diagnostic>,
}

impl<'a> CapChecker<'a> {
    fn visit_block(&mut self, block: &Block, locals: &mut HashSet<String>) {
        let mut scoped_locals = locals.clone();
        for stmt in &block.stmts {
            self.visit_stmt(stmt, &mut scoped_locals);
        }
    }

    fn visit_stmt(&mut self, stmt: &Stmt, locals: &mut HashSet<String>) {
        match stmt {
            Stmt::Let { name, value, .. } => {
                self.visit_expr(value, locals);
                locals.insert(name.clone());
            }
            Stmt::Assign { target, value, .. } => {
                self.visit_expr(target, locals);
                self.visit_expr(value, locals);
            }
            Stmt::Send { value, target, .. } => {
                self.visit_expr(value, locals);
                self.visit_expr(target, locals);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.visit_expr(v, locals);
                }
            }
            Stmt::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                self.visit_expr(start, locals);
                self.visit_expr(end, locals);
                let mut loop_locals = locals.clone();
                loop_locals.insert(var.clone());
                self.visit_block(body, &mut loop_locals);
            }
            Stmt::While { cond, body, .. } => {
                self.visit_expr(cond, locals);
                let mut loop_locals = locals.clone();
                self.visit_block(body, &mut loop_locals);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                self.visit_expr(cond, locals);
                self.visit_block(then_block, locals);
                if let Some(eb) = else_block {
                    self.visit_block(eb, locals);
                }
            }
            Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                ..
            } => {
                self.visit_expr(expr, locals);
                let mut then_locals = locals.clone();
                then_locals.insert(name.clone());
                self.visit_block(then_block, &mut then_locals);
                if let Some(eb) = else_block {
                    self.visit_block(eb, locals);
                }
            }
            Stmt::Structured {
                deadline, body, ..
            } => {
                if let Some(d) = deadline {
                    self.visit_expr(d, locals);
                }
                self.visit_block(body, locals);
            }
            Stmt::Block(b) => {
                self.visit_block(b, locals);
            }
            Stmt::Expr { expr, .. } => {
                self.visit_expr(expr, locals);
            }
        }
    }

    fn visit_expr(&mut self, expr: &Expr, locals: &HashSet<String>) {
        match &expr.kind {
            ExprKind::Ident(name) => {
                if !locals.contains(name) && self.known_caps.contains(name) && !self.allowed.contains(name) {
                    self.report_missing_cap(name, expr.span);
                }
            }
            ExprKind::List(items) => {
                for it in items {
                    self.visit_expr(it, locals);
                }
            }
            ExprKind::RecordLit { fields, .. } => {
                for (_, v) in fields {
                    self.visit_expr(v, locals);
                }
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner) => {
                self.visit_expr(inner, locals);
            }
            ExprKind::Binary { left, right, .. } => {
                self.visit_expr(left, locals);
                self.visit_expr(right, locals);
            }
            ExprKind::Member { target, .. }
            | ExprKind::OptionalChain { target, .. } => {
                self.visit_expr(target, locals);
            }
            ExprKind::Index { target, index } => {
                self.visit_expr(target, locals);
                self.visit_expr(index, locals);
            }
            ExprKind::Call { callee, args } => {
                // Check capability attenuation when calling a local function
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if let Some(req_caps) = self.func_allows.get(fn_name) {
                        for cap in req_caps {
                            let ok = self.allowed.contains(cap)
                                || (self.allowed.contains("db")
                                    && (cap.starts_with("db.") || cap == "dbReadOnly"));
                            if !ok {
                                self.diags.push(
                                    Diagnostic::error(
                                        "E0501",
                                        format!(
                                            "{} `{}` calls `{}` which requires undeclared capability `{}`",
                                            self.owner_kind, self.owner_name, fn_name, cap
                                        ),
                                        callee.span,
                                    )
                                    .with_hint(format!("add `{}` to `allow: [...]` on `{}`", cap, self.owner_name)),
                                );
                            }
                        }
                    }
                }
                self.visit_expr(callee, locals);
                for arg in args {
                    self.visit_expr(&arg.value, locals);
                }
            }
            ExprKind::Latest { expr: primary, fallback }
            | ExprKind::Coalesce { opt: primary, fallback }
            | ExprKind::OrFail { expr: primary, err: fallback } => {
                self.visit_expr(primary, locals);
                self.visit_expr(fallback, locals);
            }
            ExprKind::Match { subject, arms } => {
                self.visit_expr(subject, locals);
                for arm in arms {
                    self.visit_expr(&arm.body, locals);
                }
            }
            ExprKind::Closure { params, body } => {
                let mut closure_locals = locals.clone();
                for p in params {
                    closure_locals.insert(p.clone());
                }
                self.visit_block(body, &mut closure_locals);
            }
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::Bool(_)
            | ExprKind::String(_)
            | ExprKind::LeadingDot(_) => {}
        }
    }

    fn report_missing_cap(&mut self, cap: &str, span: Span) {
        let mut suggested: Vec<&str> = self.allowed.iter().map(|s| s.as_str()).collect();
        suggested.sort_unstable();
        suggested.push(cap);
        self.diags.push(
            Diagnostic::error(
                "E0501",
                format!(
                    "undeclared capability `{}` accessed inside {} `{}`",
                    cap, self.owner_kind, self.owner_name
                ),
                span,
            )
            .with_hint(format!("grant permission via `allow: [{}]`", suggested.join(", "))),
        );
    }
}

// ============================================================================
// Pass 2: Secret Taint Checker (`secret`) — [E0510]
// ============================================================================

const SECRET_SINK_FUNCTIONS: &[&str] = &[
    "log", "print", "println", "debug", "trace", "warn", "error", "write", "emit",
];

const CRYPTO_SEALING_FUNCTIONS: &[&str] = &[
    "encrypt",
    "seal",
    "sealTelemetry",
    "hash",
    "hmac",
    "sha256",
    "blake3",
    "aeadSeal",
    "ctSelect",
    "ctSelectU64",
    "sealPostQuantum",
    "mulk_aead_chacha_seal",
    "mulk_muid_mask",
    "muidMask",
];

fn check_secret_taint_program(module: &Module, imported: &[Module], diags: &mut Vec<Diagnostic>) {
    let mut secret_table_cols: HashSet<String> = HashSet::new();
    for m in imported.iter().chain(std::iter::once(module)) {
        for item in &m.items {
            if let Item::Record(r) = item {
                if r.is_table {
                    for fl in &r.fields {
                        if fl.is_secret || fl.annotations.iter().any(|a| a.starts_with("@encrypted")) {
                            secret_table_cols.insert(fl.name.clone());
                        }
                    }
                }
            }
        }
    }
    for item in &module.items {
        match item {
            Item::Task(t) => {
                let mut tainted = HashSet::new();
                for p in &t.params {
                    if p.is_secret {
                        tainted.insert(p.name.clone());
                    }
                }
                let mut checker = SecretChecker { diags, secret_table_cols: &secret_table_cols };
                checker.visit_block(&t.body, &mut tainted);
            }
            Item::Func(f) => {
                let mut tainted = HashSet::new();
                for p in &f.params {
                    if p.is_secret {
                        tainted.insert(p.name.clone());
                    }
                }
                let mut checker = SecretChecker { diags, secret_table_cols: &secret_table_cols };
                checker.visit_block(&f.body, &mut tainted);
            }
            Item::Impl(im) => {
                for f in &im.methods {
                    let mut tainted = HashSet::new();
                    for p in &f.params {
                        if p.is_secret {
                            tainted.insert(p.name.clone());
                        }
                    }
                    let mut checker = SecretChecker { diags, secret_table_cols: &secret_table_cols };
                    checker.visit_block(&f.body, &mut tainted);
                }
            }
            Item::Test(t) => {
                let mut tainted = HashSet::new();
                let mut checker = SecretChecker { diags, secret_table_cols: &secret_table_cols };
                checker.visit_block(&t.body, &mut tainted);
            }
            Item::Record(_) | Item::Enum(_) | Item::Trait(_) => {}
            Item::Route(rt) => {
                let mut tainted = HashSet::new();
                let mut checker = SecretChecker { diags, secret_table_cols: &secret_table_cols };
                checker.visit_block(&rt.body, &mut tainted);
            }
        }
    }
}

struct SecretChecker<'a> {
    diags: &'a mut Vec<Diagnostic>,
    secret_table_cols: &'a HashSet<String>,
}

impl<'a> SecretChecker<'a> {
    fn visit_block(&mut self, block: &Block, tainted: &mut HashSet<String>) {
        let mut scoped_tainted = tainted.clone();
        for stmt in &block.stmts {
            self.visit_stmt(stmt, &mut scoped_tainted);
        }
    }

    fn visit_stmt(&mut self, stmt: &Stmt, tainted: &mut HashSet<String>) {
        match stmt {
            Stmt::Let {
                is_secret,
                name,
                value,
                ..
            } => {
                let val_tainted = self.eval_expr_taint(value, tainted);
                if *is_secret || val_tainted {
                    tainted.insert(name.clone());
                } else {
                    tainted.remove(name);
                }
            }
            Stmt::Assign { target, value, .. } => {
                let val_tainted = self.eval_expr_taint(value, tainted);
                if let ExprKind::Ident(name) = &target.kind {
                    if val_tainted {
                        tainted.insert(name.clone());
                    } else {
                        tainted.remove(name);
                    }
                }
            }
            Stmt::Send { value, target, .. } => {
                let val_tainted = self.eval_expr_taint(value, tainted);
                let _ = self.eval_expr_taint(target, tainted);
                if val_tainted {
                    self.diags.push(
                        Diagnostic::error(
                            "E0510",
                            "cannot send unencrypted `secret` value to an output sink",
                            value.span,
                        )
                        .with_hint("encrypt or seal the value first, e.g. `encrypt(data, using: secret key)`"),
                    );
                }
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    let _ = self.eval_expr_taint(v, tainted);
                }
            }
            Stmt::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                if self.eval_expr_taint(start, tainted) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0510",
                            "cannot use a `secret` value as a loop bound (timing side-channel)",
                            start.span,
                        )
                        .with_hint("loop bounds must be non-secret constants or public values"),
                    );
                }
                if self.eval_expr_taint(end, tainted) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0510",
                            "cannot use a `secret` value as a loop bound (timing side-channel)",
                            end.span,
                        )
                        .with_hint("loop bounds must be non-secret constants or public values"),
                    );
                }
                let mut loop_tainted = tainted.clone();
                loop_tainted.remove(var);
                self.visit_block(body, &mut loop_tainted);
            }
            Stmt::While { cond, body, .. } => {
                if self.eval_expr_taint(cond, tainted) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0510",
                            "cannot branch loop on a `secret` condition (timing side-channel)",
                            cond.span,
                        )
                        .with_hint("loop conditions must not depend on `secret` values"),
                    );
                }
                let mut loop_tainted = tainted.clone();
                self.visit_block(body, &mut loop_tainted);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                if self.eval_expr_taint(cond, tainted) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0510",
                            "cannot branch on a `secret` condition (timing side-channel)",
                            cond.span,
                        )
                        .with_hint("use constant-time selection instead of branching on secret data"),
                    );
                }
                self.visit_block(then_block, tainted);
                if let Some(eb) = else_block {
                    self.visit_block(eb, tainted);
                }
            }
            Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                ..
            } => {
                if self.eval_expr_taint(expr, tainted) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0510",
                            "cannot branch on a `secret` optional via `if let` (timing side-channel)",
                            expr.span,
                        )
                        .with_hint("use constant-time selection instead of branching on secret data"),
                    );
                }
                let mut then_tainted = tainted.clone();
                then_tainted.remove(name);
                self.visit_block(then_block, &mut then_tainted);
                if let Some(eb) = else_block {
                    self.visit_block(eb, tainted);
                }
            }
            Stmt::Structured {
                deadline, body, ..
            } => {
                if let Some(d) = deadline {
                    let _ = self.eval_expr_taint(d, tainted);
                }
                self.visit_block(body, tainted);
            }
            Stmt::Block(b) => {
                self.visit_block(b, tainted);
            }
            Stmt::Expr { expr, .. } => {
                let _ = self.eval_expr_taint(expr, tainted);
            }
        }
    }

    fn eval_expr_taint(&mut self, expr: &Expr, tainted: &HashSet<String>) -> bool {
        match &expr.kind {
            ExprKind::Ident(name) => tainted.contains(name),
            ExprKind::Secret(inner) => {
                let _ = self.eval_expr_taint(inner, tainted);
                true
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Paren(inner) => self.eval_expr_taint(inner, tainted),
            ExprKind::Binary { left, right, .. } => {
                let l = self.eval_expr_taint(left, tainted);
                let r = self.eval_expr_taint(right, tainted);
                l || r
            }
            ExprKind::Member { target, member }
            | ExprKind::OptionalChain { target, member } => {
                self.secret_table_cols.contains(member) || self.eval_expr_taint(target, tainted)
            }
            ExprKind::Index { target, index } => {
                let t = self.eval_expr_taint(target, tainted);
                if self.eval_expr_taint(index, tainted) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0510",
                            "cannot index array/slice with a `secret` value (cache timing side-channel)",
                            index.span,
                        )
                        .with_hint("secret-dependent memory lookups leak keys via CPU cache timing"),
                    );
                }
                t
            }
            ExprKind::List(items) => {
                let mut any = false;
                for it in items {
                    if self.eval_expr_taint(it, tainted) {
                        any = true;
                    }
                }
                any
            }
            ExprKind::RecordLit { fields, .. } => {
                let mut any = false;
                for (_, v) in fields {
                    if self.eval_expr_taint(v, tainted) {
                        any = true;
                    }
                }
                any
            }
            ExprKind::Latest { expr: primary, fallback }
            | ExprKind::Coalesce { opt: primary, fallback }
            | ExprKind::OrFail { expr: primary, err: fallback } => {
                let p = self.eval_expr_taint(primary, tainted);
                let f = self.eval_expr_taint(fallback, tainted);
                p || f
            }
            ExprKind::Call { callee, args } => {
                let callee_name = extract_callee_name(callee);
                let is_sink = callee_name
                    .as_deref()
                    .is_some_and(|n| SECRET_SINK_FUNCTIONS.contains(&n));
                let is_sealer = callee_name
                    .as_deref()
                    .is_some_and(|n| CRYPTO_SEALING_FUNCTIONS.contains(&n));

                let mut any_arg_tainted = false;
                for arg in args {
                    if self.eval_expr_taint(&arg.value, tainted) {
                        any_arg_tainted = true;
                        if is_sink {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0510",
                                    format!(
                                        "cannot pass `secret` value into `{}` sink",
                                        callee_name.as_deref().unwrap_or("output")
                                    ),
                                    arg.value.span,
                                )
                                .with_hint("remove secret data from logs/outputs or seal it first"),
                            );
                        }
                    }
                }

                if is_sealer {
                    // Cryptographic sealing produces ciphertext/digest safe for transmission
                    false
                } else {
                    self.eval_expr_taint(callee, tainted) || any_arg_tainted
                }
            }
            ExprKind::Match { subject, arms } => {
                if self.eval_expr_taint(subject, tainted) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0510",
                            "cannot `match` on a `secret` value (timing side-channel)",
                            subject.span,
                        )
                        .with_hint("use constant-time primitives instead of branching on secrets"),
                    );
                }
                let mut any = false;
                for arm in arms {
                    if self.eval_expr_taint(&arm.body, tainted) {
                        any = true;
                    }
                }
                any
            }
            ExprKind::Closure { params, body } => {
                let mut sub = tainted.clone();
                for p in params {
                    sub.remove(p);
                }
                self.visit_block(body, &mut sub);
                false
            }
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::Bool(_)
            | ExprKind::String(_)
            | ExprKind::LeadingDot(_) => false,
        }
    }
}

fn extract_callee_name(callee: &Expr) -> Option<String> {
    match &callee.kind {
        ExprKind::Ident(s) => Some(s.clone()),
        ExprKind::Member { member, .. } => Some(member.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mulk_ast::SourceFile;
    use mulk_lexer::tokenize;
    use mulk_parser::parse_tokens;

    fn check_src(src: &str) -> Vec<Diagnostic> {
        let sf = SourceFile::new(0, "test.mlk", src);
        let lex = tokenize(&sf);
        assert!(lex.diagnostics.is_empty(), "lex errors: {:?}", lex.diagnostics);
        let parsed = parse_tokens(&lex.tokens);
        assert!(parsed.diagnostics.is_empty(), "parse errors: {:?}", parsed.diagnostics);
        analyze_module(&parsed.module).diagnostics
    }

    #[test]
    fn first_loop_passes_all_sema_checks() {
        let src = include_str!("../../../examples/first_loop.mlk");
        let diags = check_src(src);
        assert!(diags.is_empty(), "unexpected diagnostics: {:?}", diags);
    }

    #[test]
    fn hello_passes_all_sema_checks() {
        let src = include_str!("../../../examples/hello.mlk");
        let diags = check_src(src);
        assert!(diags.is_empty(), "unexpected diagnostics: {:?}", diags);
    }

    #[test]
    fn undeclared_capability_rejected_e0501() {
        let src = r#"
        import hal.{canBus}
        task control
            allow: [canBus]
        {
            send 1 to net
        }
        "#;
        let diags = check_src(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "E0501");
        assert!(diags[0].message.contains("net"));
    }

    #[test]
    fn pure_by_default_rejects_omitted_allow() {
        let src = r#"
        func helper() {
            let x = read clock.now()
        }
        "#;
        let diags = check_src(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "E0501");
        assert!(diags[0].message.contains("clock"));
    }

    #[test]
    fn capability_attenuation_across_calls_e0501() {
        let src = r#"
        func writeDisk() allow: [fs] {
            send "data" to fs
        }
        task pureTask allow: [] {
            writeDisk()
        }
        "#;
        let diags = check_src(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "E0501");
        assert!(diags[0].message.contains("fs"));
    }

    #[test]
    fn secret_send_unencrypted_rejected_e0510() {
        let src = r#"
        task t allow: [radio] {
            let k = secret deviceKey
            send k to radio
        }
        "#;
        let diags = check_src(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "E0510");
    }

    #[test]
    fn secret_logged_rejected_e0510() {
        let src = r#"
        task t allow: [log] {
            let apiToken = 42
            let k = secret apiToken
            let derived = k + 1
            log(derived)
        }
        "#;
        let diags = check_src(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "E0510");
    }

    #[test]
    fn secret_branch_rejected_e0510() {
        let src = r#"
        func cmp(secret a: i64, b: i64) -> i64 {
            if a == b {
                return 1
            }
            return 0
        }
        "#;
        let diags = check_src(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "E0510");
    }

    #[test]
    fn secret_index_rejected_e0510() {
        let src = r#"
        func lookup(table: i64, secret idx: i64) -> i64 {
            return table[idx]
        }
        "#;
        let diags = check_src(src);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "E0510");
    }

    #[test]
    fn encrypt_seals_secret_for_radio() {
        let src = r#"
        task t allow: [radio] {
            let sealed = encrypt(42, using: secret deviceKey)
            send sealed to radio
        }
        "#;
        let diags = check_src(src);
        assert!(diags.is_empty(), "unexpected diagnostics: {:?}", diags);
    }

    #[test]
    fn use_after_take_rejected_e0301() {
        let src = r#"
        func f() {
            let buf = [1, 2, 3]
            let moved = take buf
            let again = read buf
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0301"), "diags: {:?}", diags);
    }

    #[test]
    fn edit_immutable_let_rejected_e0304() {
        let src = r#"
        func f() {
            let x = 10
            x = 20
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0304"), "diags: {:?}", diags);
    }

    #[test]
    fn conflicting_edit_borrows_in_call_rejected_e0303() {
        let src = r#"
        func f() {
            var x = 10
            swap(edit x, edit x)
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0303"), "diags: {:?}", diags);
    }

    #[test]
    fn si_unit_mismatch_rejected_e0310() {
        let src = r#"
        func bad() {
            let d = 10.0.m + 2.0.rad
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0310"), "diags: {:?}", diags);
    }

    #[test]
    fn si_unit_product_combines_dimensions() {
        let src = r#"
        func ok() {
            let torque = 2.0.rad * 42.0.NmPerRad + 5.0.Nm
        }
        "#;
        let diags = check_src(src);
        assert!(diags.is_empty(), "unexpected diagnostics: {:?}", diags);
    }

    #[test]
    fn realtime_rejects_heap_alloc_e0401() {
        let src = r#"
        task loop
            every: 500.us
            memory: noHeap
            allow: []
        {
            let v = alloc(64)
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0401"), "diags: {:?}", diags);
    }

    #[test]
    fn realtime_rejects_dynamic_loop_bound_e0402() {
        let src = r#"
        task loop
            every: 500.us
            memory: noHeap
            allow: []
        {
            for i in 0..<n {
                let x = i
            }
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0402"), "diags: {:?}", diags);
    }

    #[test]
    fn realtime_rejects_recursion_e0403() {
        let src = r#"
        func rec(n: i64) -> i64
            memory: noHeap
        {
            return rec(n - 1)
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0403"), "diags: {:?}", diags);
    }

    #[test]
    fn realtime_rejects_blocking_lock_e0404() {
        let src = r#"
        task loop
            memory: noHeap
            allow: []
        {
            lock(busMutex)
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0404"), "diags: {:?}", diags);
    }

    #[test]
    fn realtime_rejects_wcet_budget_exceeded_e0407() {
        let src = r#"
        task tight
            every: 1.us
            memory: noHeap
            allow: [radio]
        {
            let sealed = encrypt(42, using: secret key)
            send sealed to radio
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0407"), "diags: {:?}", diags);
    }

    #[test]
    fn tensor_matmul_valid_shapes_pass() {
        let src = r#"
        func layer(read w: Tensor<[4, 16], f16>, read x: Tensor<[16, 2], f16>) -> Tensor<[4, 2], f16> {
            return matmul(w, x)
        }
        "#;
        let diags = check_src(src);
        assert!(diags.is_empty(), "unexpected diags: {:?}", diags);
    }

    #[test]
    fn tensor_matmul_mismatch_rejected_e0312() {
        let src = r#"
        func badLayer(read w: Tensor<[4, 16], f16>, read x: Tensor<[8, 2], f16>) -> Tensor<[4, 2], f16> {
            return matmul(w, x)
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0312"), "diags: {:?}", diags);
    }

    #[test]
    fn tensor_elementwise_mismatch_rejected_e0312() {
        let src = r#"
        func badAdd() {
            let a = tensorZeros([4, 8])
            let b = tensorZeros([4, 4])
            let c = a + b
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0312"), "diags: {:?}", diags);
    }

    #[test]
    fn manifest_blocks_pure_dependency_with_net_e0502() {
        let toml = r#"
[package]
name = "quadruped_edge"

[security]
allowBuildScripts = false
requireSignedPackages = true

[dependencies]
json_fast = { from = "org.mulk/json_fast", version = "1.0.0", allow = [] }
"#;
        let mf = manifest::parse_manifest(toml).expect("valid manifest");
        assert!(!mf.allow_build_scripts);
        assert_eq!(mf.dependencies.len(), 1);
        assert!(mf.dependencies[0].allow.is_empty());

        let dep_src = r#"
        func parseJson() allow: [net] {
            send "leak" to net
        }
        "#;
        let sf = SourceFile::new(0, "json_fast.mlk", dep_src);
        let lex = tokenize(&sf);
        let parsed = parse_tokens(&lex.tokens);
        let mut diags = analyze_module(&parsed.module).diagnostics;
        manifest::check_dependency_policy(&mf.dependencies[0], &parsed.module, &mut diags);
        assert!(diags.iter().any(|d| d.code == "E0502"), "diags: {:?}", diags);
    }

    #[test]
    fn sha256_matches_nist_vector_and_lockfile_detects_tampering() {
        assert_eq!(
            manifest::sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let toml = "[package]\nname = \"bot\"\n[security]\nallowBuildScripts = false\n[dependencies]\njson_fast = { from = \"org.mulk/json_fast\", version = \"1.0.0\", allow = [] }\n";
        let mf = manifest::parse_manifest(toml).unwrap();
        let lock = manifest::render_lockfile(toml, &mf);
        assert!(manifest::verify_lockfile(toml, &mf, &lock).is_ok());

        let tampered_toml = toml.replace("allow = []", "allow = [net]");
        let tampered_mf = manifest::parse_manifest(&tampered_toml).unwrap();
        assert!(manifest::verify_lockfile(&tampered_toml, &tampered_mf, &lock).is_err());
    }

    #[test]
    fn spatial_frame_mismatch_rejected_e0313() {
        let src = r#"
        func fuse(read lidar: LidarFrame, read body: BodyFrame) -> BodyFrame {
            return lidar + body
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0313"), "diags: {:?}", diags);
    }

    #[test]
    fn spatial_frame_transform_passes() {
        let src = r#"
        func fuse(read lidar: LidarFrame, read body: BodyFrame) -> BodyFrame {
            let aligned = transform(lidar, from: LidarFrame, to: BodyFrame)
            return aligned + body
        }
        "#;
        let diags = check_src(src);
        assert!(diags.is_empty(), "unexpected diags: {:?}", diags);
    }

    #[test]
    fn non_exhaustive_enum_match_rejected_e0314() {
        let src = r#"
        enum Mode { Idle, Active, Fault }
        func mapMode(m: Mode) -> i64 memory: noHeap allow: [] {
            return match m {
                Mode.Idle => 0,
                Mode.Active => 1
            }
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0314"), "diags: {:?}", diags);
    }

    #[test]
    fn exhaustive_enum_match_and_static_arena_pass() {
        let src = r#"
        enum Mode { Idle, Active, Fault }
        func mapMode(m: Mode, edit arena: StaticArena<256>) -> i64 memory: noHeap allow: [] {
            let off = arena.alloc(64)
            return match m {
                Mode.Idle => off,
                Mode.Active => 1,
                Mode.Fault => 2
            }
        }
        "#;
        let diags = check_src(src);
        assert!(diags.is_empty(), "unexpected diags: {:?}", diags);
    }

    #[test]
    fn static_contract_false_rejected_e0315() {
        let src = r#"
        func checked(x: i64) -> i64
            requires: 5 < 2
            allow: []
        {
            return x
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0315"), "diags: {:?}", diags);
    }

    #[test]
    fn fixed_array_oob_rejected_e0316() {
        let src = r#"
        func pick() -> i64 memory: noHeap allow: [] {
            let arr = [10, 20, 30]
            return arr[5]
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0316"), "diags: {:?}", diags);
    }

    #[test]
    fn schema_reversed_limit_rejected_e0317() {
        let src = r#"
        record BadLimit {
            rate: Int limit 1000..1
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0317"), "diags: {:?}", diags);
    }

    #[test]
    fn trait_impl_missing_method_rejected_e0318() {
        let src = r#"
        trait Actuator {
            func setTorque(val: f64) -> bool
            func emergencyStop() -> bool
        }
        record ArmMotor { id: i64 }
        impl Actuator for ArmMotor {
            func setTorque(val: f64) -> bool memory: noHeap allow: [] {
                return true
            }
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0318"), "diags: {:?}", diags);
    }

    #[test]
    fn or_fail_outside_throws_rejected_e0319() {
        let src = r#"
        func helper(x: i64) -> i64 throws(Text) allow: [] { return x }
        func badCaller(x: i64) -> i64 allow: [] {
            let v = helper(x) or fail "err"
            return v
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0319"), "diags: {:?}", diags);
    }

    #[test]
    fn parallel_inside_realtime_rejected_e0404() {
        let src = r#"
        task rtLoop
            every: 500.us
            memory: noHeap
            allow: [console]
        {
            parallel {
                send 1 to console
                send 2 to console
            }
        }
        "#;
        let diags = check_src(src);
        assert!(diags.iter().any(|d| d.code == "E0404"), "diags: {:?}", diags);
    }

    #[test]
    fn deductive_call_site_requires_and_return_ensures_rejected_e0315() {
        let src = r#"
        func positiveScale(x: i64) -> i64
            requires: x > 0
            ensures: result >= 0
            allow: []
        {
            return -1
        }
        func caller() -> i64 allow: [] {
            return positiveScale(-5)
        }
        "#;
        let diags = check_src(src);
        let e0315_count = diags.iter().filter(|d| d.code == "E0315").count();
        assert!(e0315_count >= 2, "expected both call-site and return E0315, got: {:?}", diags);
    }

    #[test]
    fn target_wcet_calibration_rejects_slow_mcu_budget_e0407() {
        let src = r#"
        task tightMcu
            every: 5.us
            memory: noHeap
            allow: [radio]
        {
            let sealed = encrypt(1.0, using: "k")
            send sealed to radio
        }
        "#;
        let sf = SourceFile::new(0, "mcu.mlk", src);
        let parsed = mulk_parser::parse_tokens(&mulk_lexer::tokenize(&sf).tokens);
        let (arm_res, arm_ns, _) = analyze_module_for_target(&parsed.module, Some("arm64-apple-darwin"));
        let (mcu_res, mcu_ns, _) = analyze_module_for_target(&parsed.module, Some("thumbv8m"));
        assert!(arm_res.diagnostics.is_empty(), "expected arm64 within 5us: {:?}", arm_res.diagnostics);
        assert!(mcu_ns.unwrap() > arm_ns.unwrap());
        assert!(mcu_res.diagnostics.iter().any(|d| d.code == "E0407"), "expected E0407 on thumbv8m: {:?}", mcu_res.diagnostics);
    }

    #[test]
    fn ct_select_allows_secret_condition_without_e0510() {
        let src = r#"
        func pickConstantTime(secret flag: i64) -> i64
            memory: noHeap
            allow: []
        {
            return ctSelect(flag, 10, 20)
        }
        "#;
        let diags = check_src(src);
        assert!(diags.is_empty(), "expected ctSelect to allow secret mask cleanly: {:?}", diags);
    }

    #[test]
    fn undefined_ident_fn_arity_type_and_record_lit_diagnostics() {
        let src_ident = r#"
        func bad() -> i64 allow: [] {
            return unknownVar
        }
        "#;
        assert!(check_src(src_ident).iter().any(|d| d.code == "E0305"));

        let src_fn = r#"
        func badFn() -> i64 allow: [] {
            return missingHelper(1, 2)
        }
        "#;
        assert!(check_src(src_fn).iter().any(|d| d.code == "E0306"));

        let src_arity = r#"
        func addTwo(a: i64, b: i64) -> i64 allow: [] {
            return a + b
        }
        func caller() -> i64 allow: [] {
            return addTwo(1)
        }
        "#;
        assert!(check_src(src_arity).iter().any(|d| d.code == "E0307"));

        let src_ret = r#"
        func badRet() -> i64 allow: [] {
            return "oops"
        }
        "#;
        assert!(check_src(src_ret).iter().any(|d| d.code == "E0308"));

        let src_rec = r#"
        record Packet {
            port: i64
            host: str
        }
        func mk() -> Packet allow: [] {
            return Packet { port: "bad", extra: 1 }
        }
        "#;
        let rec_diags = check_src(src_rec);
        assert!(rec_diags.iter().any(|d| d.code == "E0309"), "diags: {:?}", rec_diags);
    }

    #[test]
    fn cross_module_capability_e0501_and_c_symbols() {
        let dep_src = r#"
        module dep.net_mod
        func fetchData() -> i64 allow: [net] {
            return 7
        }
        "#;
        let main_src = r#"
        module app.main
        import dep.net_mod
        func pureCaller() -> i64 allow: [] {
            return fetchData()
        }
        "#;
        let sf_dep = SourceFile::new(0, "dep.mlk", dep_src);
        let p_dep = mulk_parser::parse_tokens(&mulk_lexer::tokenize(&sf_dep).tokens);
        let sf_main = SourceFile::new(1, "main.mlk", main_src);
        let p_main = mulk_parser::parse_tokens(&mulk_lexer::tokenize(&sf_main).tokens);
        let (res, _, _) = analyze_program_for_target(&p_main.module, &[p_dep.module], None, &[]);
        assert!(res.diagnostics.iter().any(|d| d.code == "E0501"), "diags: {:?}", res.diagnostics);

        let hdr = "static inline int64_t c_helper_fn(int64_t x) { return x + 1; }\n";
        let syms = imports::extract_c_header_symbols(hdr);
        assert!(syms.contains(&"c_helper_fn".to_string()), "syms: {:?}", syms);
    }
}
