use std::collections::{HashMap, HashSet};

use mulk_ast::*;

/// Verifies exhaustive `match` (`[E0314]`), static `requires`/`ensures` contracts (`[E0315]`),
/// fixed array/arena bounds (`[E0316]`), cross-module calls/types (`[E0305]`-`[E0309]`), and traits (`[E0318]`).
pub fn check_module_contracts_and_safety(module: &Module, diags: &mut Vec<Diagnostic>) {
    check_program_contracts_and_safety(module, &[], &[], diags);
}

pub fn check_program_contracts_and_safety(
    module: &Module,
    imported: &[Module],
    c_symbols: &[String],
    diags: &mut Vec<Diagnostic>,
) {
    let mut enums: HashMap<String, Vec<String>> = HashMap::new();
    let mut traits: HashMap<String, &TraitDecl> = HashMap::new();
    let mut records: HashMap<String, &RecordDecl> = HashMap::new();
    let mut func_sigs: HashMap<String, &FuncDecl> = HashMap::new();
    let mut impl_methods: HashMap<(String, String), &FuncDecl> = HashMap::new();
    let mut known_globals: HashSet<String> = [
        "nil", "none", "some", "ok", "err", "deviceKey", "defaultPose",
        "canBus", "npu0", "npu1", "gpu0", "radio", "net", "fs", "files", "env", "clock",
        "console", "stdout", "stderr", "log", "print", "println", "assert", "assertEq",
        "matmul", "tensorZeros", "tensorOnes", "tensorScale", "staticArena", "predict",
        "channel", "spawn", "await", "ctSelect", "ctSelectU64", "aeadSeal", "encrypt",
        "seal", "sealTelemetry", "hash", "hmac", "sha256", "blake3",
        "check", "parse", "toJsonSchema", "toOpenApiSchema", "schemaLastError",
        "schemaAgentHint", "checkForm", "parseForm", "checkEnv", "parseEnv", "checkWire",
        "fromFrames", "transform", "transformFrame", "supervisorTick",
        "LidarFrame", "BodyFrame", "WorldFrame", "JointSpace", "SensorFrame",
        "db", "dbReadOnly", "sql", "dbAutoMigrate", "dbInsertRecord", "dbTransaction",
        "muidNew", "muidNewTyped", "muidNewFor", "muidNewUuidV7", "muidFrom",
        "muidMask", "muidUnmask", "muidIsValid", "muidTimestampMs", "muidSeedDeterministic",
        "step", "waitSignal", "sse", "fleet",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();

    let mut has_c_imports = false;
    for m in imported.iter().chain(std::iter::once(module)) {
        for imp in &m.imports {
            if imp.c_header.is_some() {
                has_c_imports = true;
            }
            for s in &imp.symbols {
                known_globals.insert(s.clone());
            }
            if imp.symbols.is_empty() && !imp.path.is_empty() && imp.c_header.is_none() {
                if let Some(last) = imp.path.last() {
                    known_globals.insert(last.clone());
                }
            }
        }
        for item in &m.items {
            match item {
                Item::Enum(e) => {
                    known_globals.insert(e.name.clone());
                    enums.insert(
                        e.name.clone(),
                        e.variants.iter().map(|v| v.name.clone()).collect(),
                    );
                }
                Item::Trait(tr) => {
                    known_globals.insert(tr.name.clone());
                    traits.insert(tr.name.clone(), tr);
                }
                Item::Record(r) => {
                    known_globals.insert(r.name.clone());
                    records.insert(r.name.clone(), r);
                }
                Item::Func(f) => {
                    known_globals.insert(f.name.clone());
                    func_sigs.insert(f.name.clone(), f);
                }
                Item::Task(t) => {
                    known_globals.insert(t.name.clone());
                }
                Item::Impl(im) => {
                    for method in &im.methods {
                        known_globals.insert(method.name.clone());
                        impl_methods.insert((im.target.name.clone(), method.name.clone()), method);
                    }
                }
                Item::Test(_) | Item::Route(_) => {}
            }
        }
    }
    for sym in c_symbols {
        known_globals.insert(sym.clone());
    }

    let checker = SafetyChecker {
        enums,
        traits,
        records,
        func_sigs,
        impl_methods,
        known_globals,
        has_unloaded_c_headers: has_c_imports && c_symbols.is_empty(),
        diags,
        in_throws: false,
        in_contract: false,
        loop_depth: 0,
        cur_return_type: None,
        cur_ensures: Vec::new(),
    };
    checker.check_module(module);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SimpleType {
    Unknown,
    Int,
    Float,
    Bool,
    Str,
    Muid(Option<String>),
    Record(String),
    Enum(String),
}

fn map_simple_type(ty: &TypeExpr) -> SimpleType {
    if ty.name == "Muid" {
        let entity = ty.generics.first().and_then(|g| match g {
            TypeArg::Type(inner) => Some(inner.name.clone()),
            _ => None,
        });
        return SimpleType::Muid(entity);
    }
    match ty.name.as_str() {
        "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "Int" | "Port" => SimpleType::Int,
        "f16" | "f32" | "f64" | "Float" => SimpleType::Float,
        "bool" | "Bool" => SimpleType::Bool,
        "str" | "Text" | "Email" | "Uuid" | "Url" | "Ipv4" | "Hostname" | "Slug"
        | "MacAddress" | "IsoDate" | "SemVer" | "Decimal" | "Timestamp" | "Bytes" => SimpleType::Str,
        _ => SimpleType::Unknown,
    }
}

struct SafetyChecker<'a> {
    enums: HashMap<String, Vec<String>>,
    traits: HashMap<String, &'a TraitDecl>,
    records: HashMap<String, &'a RecordDecl>,
    func_sigs: HashMap<String, &'a FuncDecl>,
    impl_methods: HashMap<(String, String), &'a FuncDecl>,
    known_globals: HashSet<String>,
    has_unloaded_c_headers: bool,
    diags: &'a mut Vec<Diagnostic>,
    in_throws: bool,
    in_contract: bool,
    loop_depth: usize,
    cur_return_type: Option<SimpleType>,
    cur_ensures: Vec<Expr>,
}

#[derive(Default, Clone)]
struct LocalEnv {
    vars: HashSet<String>,
    var_types: HashMap<String, SimpleType>,
    enum_types: HashMap<String, String>,
    fixed_lens: HashMap<String, usize>,
    const_ints: HashMap<String, i64>,
    const_bools: HashMap<String, bool>,
    intervals: HashMap<String, (i128, i128)>,
}

fn tighten_interval_from_cond(cond: &Expr, invert: bool, env: &mut LocalEnv) {
    if let ExprKind::Binary { op, left, right } = &cond.kind {
        let eff_op = if invert {
            match op {
                BinaryOp::Eq => BinaryOp::Ne,
                BinaryOp::Ne => BinaryOp::Eq,
                BinaryOp::Lt => BinaryOp::Ge,
                BinaryOp::Le => BinaryOp::Gt,
                BinaryOp::Gt => BinaryOp::Le,
                BinaryOp::Ge => BinaryOp::Lt,
                other => *other,
            }
        } else {
            *op
        };
        if let (ExprKind::Ident(var), Some(k)) = (&left.kind, eval_static_int_env(right, env)) {
            let k128 = k as i128;
            let (cur_lo, cur_hi) = env.intervals.get(var).copied().unwrap_or((i128::MIN / 4, i128::MAX / 4));
            let next = match eff_op {
                BinaryOp::Gt => (cur_lo.max(k128 + 1), cur_hi),
                BinaryOp::Ge => (cur_lo.max(k128), cur_hi),
                BinaryOp::Lt => (cur_lo, cur_hi.min(k128 - 1)),
                BinaryOp::Le => (cur_lo, cur_hi.min(k128)),
                BinaryOp::Eq => (cur_lo.max(k128), cur_hi.min(k128)),
                _ => (cur_lo, cur_hi),
            };
            env.intervals.insert(var.clone(), next);
        }
    }
}

fn eval_interval_env(expr: &Expr, env: &LocalEnv) -> Option<(i128, i128)> {
    match &expr.kind {
        ExprKind::Int { raw, unit: None } => {
            let v = raw.replace('_', "").parse::<i128>().ok()?;
            Some((v, v))
        }
        ExprKind::Ident(n) => {
            if let Some(c) = env.const_ints.get(n) {
                return Some((*c as i128, *c as i128));
            }
            env.intervals.get(n).copied()
        }
        ExprKind::Paren(inner) => eval_interval_env(inner, env),
        ExprKind::Unary { op: UnaryOp::Neg, expr: inner } => {
            let (lo, hi) = eval_interval_env(inner, env)?;
            Some((-hi, -lo))
        }
        ExprKind::Binary { op, left, right } => {
            let (l_lo, l_hi) = eval_interval_env(left, env)?;
            let (r_lo, r_hi) = eval_interval_env(right, env)?;
            match op {
                BinaryOp::Add => Some((l_lo.saturating_add(r_lo), l_hi.saturating_add(r_hi))),
                BinaryOp::Sub => Some((l_lo.saturating_sub(r_hi), l_hi.saturating_sub(r_lo))),
                BinaryOp::Mul => {
                    let cands = [
                        l_lo.saturating_mul(r_lo),
                        l_lo.saturating_mul(r_hi),
                        l_hi.saturating_mul(r_lo),
                        l_hi.saturating_mul(r_hi),
                    ];
                    Some((*cands.iter().min().unwrap(), *cands.iter().max().unwrap()))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

impl<'a> SafetyChecker<'a> {
    fn check_module(mut self, module: &Module) {
        for item in &module.items {
            match item {
                Item::Task(t) => {
                    self.in_throws = t.throws.is_some();
                    self.cur_return_type = t.return_type.as_ref().map(|r| self.resolve_type(r));
                    self.cur_ensures.clear();
                    let mut env = LocalEnv::default();
                    for p in &t.params {
                        env.vars.insert(p.name.clone());
                        env.var_types.insert(p.name.clone(), self.resolve_type(&p.ty));
                        if self.enums.contains_key(&p.ty.name) {
                            env.enum_types.insert(p.name.clone(), p.ty.name.clone());
                        }
                    }
                    self.in_contract = true;
                    for req in &t.requires {
                        self.check_contract_expr("requires", &t.name, req, &env);
                        self.check_expr(req, &env);
                    }
                    self.in_contract = false;
                    self.cur_ensures = t.ensures.clone();
                    self.check_block(&t.body, &mut env);
                    self.in_contract = true;
                    for ens in &t.ensures {
                        self.check_contract_expr("ensures", &t.name, ens, &env);
                        self.check_expr(ens, &env);
                    }
                    self.in_contract = false;
                    self.cur_ensures.clear();
                }
                Item::Func(f) => {
                    self.check_func_decl(f);
                }
                Item::Record(r) => {
                    for f in &r.fields {
                        if let Some((lo, hi)) = &f.limit {
                            self.check_expr(lo, &LocalEnv::default());
                            self.check_expr(hi, &LocalEnv::default());
                            if let (Some(a), Some(b)) = (eval_static_num(lo), eval_static_num(hi)) {
                                if a > b {
                                    self.diags.push(
                                        Diagnostic::error(
                                            "E0317",
                                            format!(
                                                "invalid schema limit range on `{}.{}`: minimum {} exceeds maximum {}",
                                                r.name, f.name, a, b
                                            ),
                                            f.span,
                                        )
                                        .with_hint("specify `limit min..max` with min <= max"),
                                    );
                                }
                            }
                        }
                    }
                    for ens in &r.ensures {
                        self.check_contract_expr("ensure", &r.name, &ens.cond, &LocalEnv::default());
                    }
                }
                Item::Enum(_) | Item::Trait(_) => {}
                Item::Test(t) => {
                    let mut env = LocalEnv::default();
                    self.in_throws = false;
                    self.cur_return_type = None;
                    self.check_block(&t.body, &mut env);
                }
                Item::Route(rt) => {
                    let mut env = LocalEnv::default();
                    for p in &["db", "req", "path", "query", "headers", "body", "auth", "redis", "queue", "sse", "ws", "fleet", "net"] {
                        env.vars.insert((*p).to_string());
                    }
                    self.in_throws = rt.throws.is_some();
                    self.cur_return_type = None;
                    self.check_block(&rt.body, &mut env);
                    self.in_throws = false;
                }
                Item::Impl(im) => {
                    if let Some(tr_name) = &im.trait_name {
                        if let Some(tr) = self.traits.get(tr_name).copied() {
                            for sig in &tr.methods {
                                match im.methods.iter().find(|m| m.name == sig.name) {
                                    None => {
                                        self.diags.push(
                                            Diagnostic::error(
                                                "E0318",
                                                format!(
                                                    "impl of trait `{}` for `{}` is missing required method `{}`",
                                                    tr_name, im.target.name, sig.name
                                                ),
                                                im.span,
                                            )
                                            .with_hint(format!("implement `func {}` inside `impl {} for {}`", sig.name, tr_name, im.target.name)),
                                        );
                                    }
                                    Some(found) if found.params.len() != sig.params.len() => {
                                        self.diags.push(
                                            Diagnostic::error(
                                                "E0318",
                                                format!(
                                                    "method `{}` in `impl {} for {}` has {} parameter(s), trait expects {}",
                                                    sig.name,
                                                    tr_name,
                                                    im.target.name,
                                                    found.params.len(),
                                                    sig.params.len()
                                                ),
                                                found.span,
                                            ),
                                        );
                                    }
                                    _ => {}
                                }
                            }
                        } else {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0318",
                                    format!("unknown trait `{}` in `impl {} for {}`", tr_name, tr_name, im.target.name),
                                    im.span,
                                )
                                .with_hint("define `trait` before implementing it or omit trait name for inherent `impl`"),
                            );
                        }
                    }
                    for m in &im.methods {
                        self.check_func_decl(m);
                    }
                }
            }
        }
    }

    fn check_func_decl(&mut self, f: &FuncDecl) {
        self.in_throws = f.throws.is_some();
        self.cur_return_type = f.return_type.as_ref().map(|t| self.resolve_type(t));
        let mut env = LocalEnv::default();
        for p in &f.params {
            env.vars.insert(p.name.clone());
            env.var_types.insert(p.name.clone(), self.resolve_type(&p.ty));
            if self.enums.contains_key(&p.ty.name) {
                env.enum_types.insert(p.name.clone(), p.ty.name.clone());
            }
            if p.ty.name == "StaticArena" {
                if let Some(cap) = extract_static_arena_cap(&p.ty) {
                    env.fixed_lens.insert(p.name.clone(), cap);
                }
            }
        }
        self.in_contract = true;
        for req in &f.requires {
            self.check_contract_expr("requires", &f.name, req, &env);
            self.check_expr(req, &env);
            tighten_interval_from_cond(req, false, &mut env);
        }
        self.in_contract = false;
        self.cur_ensures = f.ensures.clone();
        self.check_block(&f.body, &mut env);
        self.in_contract = true;
        for ens in &f.ensures {
            self.check_contract_expr("ensures", &f.name, ens, &env);
            self.check_expr(ens, &env);
        }
        self.in_contract = false;
        self.cur_ensures.clear();
        self.cur_return_type = None;
        self.in_throws = false;
    }

    fn resolve_type(&self, ty: &TypeExpr) -> SimpleType {
        if self.records.contains_key(&ty.name) {
            SimpleType::Record(ty.name.clone())
        } else if self.enums.contains_key(&ty.name) {
            SimpleType::Enum(ty.name.clone())
        } else {
            map_simple_type(ty)
        }
    }

    fn infer_simple_expr_type(&self, expr: &Expr, env: &LocalEnv) -> SimpleType {
        match &expr.kind {
            ExprKind::Int { unit: None, .. } => SimpleType::Int,
            ExprKind::Float { unit: None, .. } => SimpleType::Float,
            ExprKind::Bool(_) => SimpleType::Bool,
            ExprKind::String(_) => SimpleType::Str,
            ExprKind::Ident(n) => env.var_types.get(n).cloned().unwrap_or(SimpleType::Unknown),
            ExprKind::RecordLit { name, .. } => SimpleType::Record(name.clone()),
            ExprKind::Paren(inner) => self.infer_simple_expr_type(inner, env),
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if let Some(f) = self.func_sigs.get(fn_name) {
                        if let Some(rt) = &f.return_type {
                            return self.resolve_type(rt);
                        }
                    }
                    if matches!(fn_name.as_str(), "check" | "checkForm" | "checkEnv" | "checkWire") {
                        return SimpleType::Bool;
                    }
                    if matches!(fn_name.as_str(), "toJsonSchema" | "toOpenApiSchema" | "schemaLastError" | "schemaAgentHint") {
                        return SimpleType::Str;
                    }
                    if matches!(fn_name.as_str(), "dbAutoMigrate" | "dbInsertRecord" | "sql" | "dbTransaction" | "muidTimestampMs" | "muidSeedDeterministic") {
                        return SimpleType::Int;
                    }
                    if fn_name == "muidIsValid" {
                        return SimpleType::Bool;
                    }
                    if fn_name == "muidNewFor" {
                        let entity = args.first().and_then(|a| {
                            if let ExprKind::Ident(n) = &a.value.kind {
                                if self.records.contains_key(n.as_str()) {
                                    return Some(n.clone());
                                }
                            }
                            None
                        });
                        return SimpleType::Muid(entity);
                    }
                    if matches!(fn_name.as_str(), "muidNew" | "muidNewTyped" | "muidNewUuidV7" | "muidFrom" | "muidMask" | "muidUnmask") {
                        return SimpleType::Muid(None);
                    }
                }
                if let ExprKind::Member { member, .. } = &callee.kind {
                    if matches!(member.as_str(), "count" | "all" | "delete" | "transaction" | "savepoint") {
                        return SimpleType::Int;
                    }
                }
                SimpleType::Unknown
            }
            _ => SimpleType::Unknown,
        }
    }

    fn is_type_compatible(expected: &SimpleType, actual: &SimpleType) -> bool {
        match (expected, actual) {
            (SimpleType::Unknown, _) | (_, SimpleType::Unknown) => true,
            (SimpleType::Int, SimpleType::Int)
            | (SimpleType::Float, SimpleType::Float)
            | (SimpleType::Float, SimpleType::Int)
            | (SimpleType::Bool, SimpleType::Bool)
            | (SimpleType::Str, SimpleType::Str) => true,
            (SimpleType::Muid(None), SimpleType::Muid(_))
            | (SimpleType::Muid(_), SimpleType::Muid(None)) => true,
            (SimpleType::Muid(Some(a)), SimpleType::Muid(Some(b))) => a == b,
            (SimpleType::Muid(_), SimpleType::Str) | (SimpleType::Str, SimpleType::Muid(_)) => true,
            (SimpleType::Record(a), SimpleType::Record(b)) => a == b,
            (SimpleType::Enum(a), SimpleType::Enum(b)) => a == b,
            _ => false,
        }
    }

    fn check_contract_expr(&mut self, kind: &str, owner: &str, expr: &Expr, env: &LocalEnv) {
        if eval_static_bool_env(expr, env) == Some(false) {
            self.diags.push(
                Diagnostic::error(
                    "E0315",
                    format!(
                        "static contract violation in `{}`: `{}` condition evaluates to false",
                        owner, kind
                    ),
                    expr.span,
                )
                .with_hint("fix the invariant or input range so the contract holds"),
            );
        }
    }

    fn check_block(&mut self, block: &Block, env: &mut LocalEnv) {
        for stmt in &block.stmts {
            self.check_stmt(stmt, env);
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt, env: &mut LocalEnv) {
        match stmt {
            Stmt::Let { name, ty, value, .. } => {
                self.check_expr(value, env);
                env.vars.insert(name.clone());
                let inferred = self.infer_simple_expr_type(value, env);
                if let Some(t) = ty {
                    let expected = self.resolve_type(t);
                    if !Self::is_type_compatible(&expected, &inferred) {
                        self.diags.push(Diagnostic::error(
                            "E0308",
                            format!(
                                "type mismatch on `{}`: expected `{:?}`, found `{:?}`",
                                name, expected, inferred
                            ),
                            value.span,
                        ));
                    }
                    env.var_types.insert(name.clone(), expected);
                    if self.enums.contains_key(&t.name) {
                        env.enum_types.insert(name.clone(), t.name.clone());
                    }
                    if t.name == "StaticArena" {
                        if let Some(cap) = extract_static_arena_cap(t) {
                            env.fixed_lens.insert(name.clone(), cap);
                        }
                    }
                } else {
                    env.var_types.insert(name.clone(), inferred);
                    if let Some(en) = self.infer_enum_from_expr(value, env) {
                        env.enum_types.insert(name.clone(), en);
                    }
                }
                if let ExprKind::List(items) = &value.kind {
                    env.fixed_lens.insert(name.clone(), items.len());
                }
                if let Some(iv) = eval_static_int_env(value, env) {
                    env.const_ints.insert(name.clone(), iv);
                    env.intervals.insert(name.clone(), (iv as i128, iv as i128));
                } else {
                    env.const_ints.remove(name);
                    if let Some(iv_rng) = eval_interval_env(value, env) {
                        env.intervals.insert(name.clone(), iv_rng);
                    }
                }
                if let Some(bv) = eval_static_bool_env(value, env) {
                    env.const_bools.insert(name.clone(), bv);
                } else {
                    env.const_bools.remove(name);
                }
            }
            Stmt::Assign { target, value, .. } => {
                self.check_expr(target, env);
                self.check_expr(value, env);
                if let ExprKind::Ident(name) = &target.kind {
                    if let Some(iv) = eval_static_int_env(value, env) {
                        env.const_ints.insert(name.clone(), iv);
                    } else {
                        env.const_ints.remove(name);
                    }
                }
            }
            Stmt::Send { value, target, .. } => {
                self.check_expr(value, env);
                self.check_expr(target, env);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.check_expr(v, env);
                    if let Some(ref exp_ret) = self.cur_return_type {
                        let actual_ret = self.infer_simple_expr_type(v, env);
                        if !Self::is_type_compatible(exp_ret, &actual_ret) {
                            self.diags.push(Diagnostic::error(
                                "E0308",
                                format!(
                                    "return type mismatch: expected `{:?}`, found `{:?}`",
                                    exp_ret, actual_ret
                                ),
                                v.span,
                            ));
                        }
                    }
                    if !self.cur_ensures.is_empty() {
                        let mut post_env = env.clone();
                        if let Some(iv) = eval_static_int_env(v, env) {
                            post_env.const_ints.insert("result".to_string(), iv);
                            post_env.intervals.insert("result".to_string(), (iv as i128, iv as i128));
                        } else if let Some(iv_rng) = eval_interval_env(v, env) {
                            post_env.intervals.insert("result".to_string(), iv_rng);
                        }
                        if let Some(bv) = eval_static_bool_env(v, env) {
                            post_env.const_bools.insert("result".to_string(), bv);
                        }
                        for ens in &self.cur_ensures {
                            if eval_static_bool_env(ens, &post_env) == Some(false) {
                                self.diags.push(
                                    Diagnostic::error(
                                        "E0315",
                                        "return expression violates function `ensures` postcondition",
                                        v.span,
                                    )
                                    .with_hint("adjust returned value or postcondition invariant"),
                                );
                            }
                        }
                    }
                }
            }
            Stmt::For {
                var, start, end, body, ..
            } => {
                self.check_expr(start, env);
                self.check_expr(end, env);
                let mut child = env.clone();
                child.vars.insert(var.clone());
                child.var_types.insert(var.clone(), SimpleType::Int);
                self.loop_depth += 1;
                self.check_block(body, &mut child);
                self.loop_depth -= 1;
            }
            Stmt::While { cond, body, .. } => {
                self.check_expr(cond, env);
                let mut child = env.clone();
                self.loop_depth += 1;
                self.check_block(body, &mut child);
                self.loop_depth -= 1;
            }
            Stmt::Break { span } | Stmt::Continue { span } => {
                if self.loop_depth == 0 {
                    self.diags.push(Diagnostic::error(
                        "E0320",
                        "`break`/`continue` used outside of a loop",
                        *span,
                    ));
                }
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                self.check_expr(cond, env);
                let mut t_env = env.clone();
                tighten_interval_from_cond(cond, false, &mut t_env);
                self.check_block(then_block, &mut t_env);
                if let Some(eb) = else_block {
                    let mut e_env = env.clone();
                    tighten_interval_from_cond(cond, true, &mut e_env);
                    self.check_block(eb, &mut e_env);
                }
            }
            Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                ..
            } => {
                self.check_expr(expr, env);
                let mut t_env = env.clone();
                t_env.vars.insert(name.clone());
                self.check_block(then_block, &mut t_env);
                if let Some(eb) = else_block {
                    let mut e_env = env.clone();
                    self.check_block(eb, &mut e_env);
                }
            }
            Stmt::Structured {
                deadline, body, ..
            } => {
                if let Some(d) = deadline {
                    self.check_expr(d, env);
                }
                let mut child = env.clone();
                self.check_block(body, &mut child);
            }
            Stmt::Block(b) => {
                let mut child = env.clone();
                self.check_block(b, &mut child);
            }
            Stmt::Expr { expr, .. } => self.check_expr(expr, env),
        }
    }

    fn check_expr(&mut self, expr: &Expr, env: &LocalEnv) {
        match &expr.kind {
            ExprKind::Binary { left, right, .. }
            | ExprKind::Coalesce { opt: left, fallback: right } => {
                self.check_expr(left, env);
                self.check_expr(right, env);
            }
            ExprKind::Latest {
                expr: left,
                fallback: right,
            } => {
                let mut handled_predict = false;
                if let ExprKind::Call { callee, args } = &left.kind {
                    if let ExprKind::Member { member, .. } = &callee.kind {
                        if member == "predict" {
                            for arg in args {
                                self.check_expr(&arg.value, env);
                            }
                            handled_predict = true;
                        }
                    }
                }
                if !handled_predict {
                    self.check_expr(left, env);
                }
                self.check_expr(right, env);
            }
            ExprKind::OrFail { expr: inner, err } => {
                if !self.in_throws {
                    self.diags.push(
                        Diagnostic::error(
                            "E0319",
                            "`or fail` error propagation used outside a `throws(...)` function",
                            expr.span,
                        )
                        .with_hint("add `-> RetType throws(ErrType)` to the enclosing function or handle with `??`"),
                    );
                }
                self.check_expr(inner, env);
                self.check_expr(err, env);
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner)
            | ExprKind::Member { target: inner, .. }
            | ExprKind::OptionalChain { target: inner, .. } => self.check_expr(inner, env),
            ExprKind::Call { callee, args } => {
                for arg in args {
                    self.check_expr(&arg.value, env);
                }
                match &callee.kind {
                    ExprKind::Ident(fn_name) => {
                        if let Some(callee_fn) = self.func_sigs.get(fn_name).copied() {
                            if args.len() != callee_fn.params.len() {
                                self.diags.push(Diagnostic::error(
                                    "E0307",
                                    format!(
                                        "function `{}` expects {} argument(s), found {}",
                                        fn_name,
                                        callee_fn.params.len(),
                                        args.len()
                                    ),
                                    expr.span,
                                ));
                            } else {
                                for (param, arg) in callee_fn.params.iter().zip(args.iter()) {
                                    let exp = self.resolve_type(&param.ty);
                                    let act = self.infer_simple_expr_type(&arg.value, env);
                                    if !Self::is_type_compatible(&exp, &act) {
                                        self.diags.push(Diagnostic::error(
                                            "E0308",
                                            format!(
                                                "argument `{}` to `{}` has wrong type: expected `{:?}`, found `{:?}`",
                                                param.name, fn_name, exp, act
                                            ),
                                            arg.value.span,
                                        ));
                                    }
                                }
                            }
                            if !callee_fn.requires.is_empty() && callee_fn.params.len() == args.len() {
                                let mut call_env = LocalEnv::default();
                                for (param, arg) in callee_fn.params.iter().zip(args.iter()) {
                                    if let Some(iv) = eval_static_int_env(&arg.value, env) {
                                        call_env.const_ints.insert(param.name.clone(), iv);
                                    }
                                    if let Some(bv) = eval_static_bool_env(&arg.value, env) {
                                        call_env.const_bools.insert(param.name.clone(), bv);
                                    }
                                }
                                for req in &callee_fn.requires {
                                    if eval_static_bool_env(req, &call_env) == Some(false) {
                                        self.diags.push(
                                            Diagnostic::error(
                                                "E0315",
                                                format!(
                                                    "call to `{}` violates `requires` precondition",
                                                    fn_name
                                                ),
                                                expr.span,
                                            )
                                            .with_hint("ensure argument values satisfy the callee's `requires` contract"),
                                        );
                                    }
                                }
                            }
                        } else if fn_name == "assert" && args.len() != 1 {
                            self.diags.push(Diagnostic::error(
                                "E0307",
                                format!("builtin `assert` expects 1 argument(s), found {}", args.len()),
                                expr.span,
                            ));
                        } else if fn_name == "assertEq" && args.len() != 2 {
                            self.diags.push(Diagnostic::error(
                                "E0307",
                                format!("builtin `assertEq` expects 2 argument(s), found {}", args.len()),
                                expr.span,
                            ));
                        } else if !self.known_globals.contains(fn_name)
                            && !env.vars.contains(fn_name)
                            && !(self.has_unloaded_c_headers && fn_name.starts_with("mulk_"))
                        {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0306",
                                    format!("undefined function `{}`", fn_name),
                                    callee.span,
                                )
                                .with_hint("declare `func` or import the providing `std.*` / C header module"),
                            );
                        }
                    }
                    ExprKind::Member { target, member } => {
                        self.check_expr(target, env);
                        let mut static_rec: Option<&str> = None;
                        if let ExprKind::Ident(id) = &target.kind {
                            if self.impl_methods.keys().any(|(r, _)| r == id) {
                                static_rec = Some(id.as_str());
                            }
                        }
                        if let Some(rec_name) = static_rec {
                            if let Some(meth) = self.impl_methods.get(&(rec_name.to_string(), member.clone())).copied() {
                                if args.len() != meth.params.len() {
                                    self.diags.push(Diagnostic::error(
                                        "E0307",
                                        format!("method `{}.{}` expects {} argument(s), found {}", rec_name, member, meth.params.len(), args.len()),
                                        expr.span,
                                    ));
                                }
                            } else {
                                self.diags.push(Diagnostic::error(
                                    "E0306",
                                    format!("no method `{}` on type `{}`", member, rec_name),
                                    callee.span,
                                ));
                            }
                        } else if let SimpleType::Record(rec_name) = self.infer_simple_expr_type(target, env) {
                            let has_any_impl = self.impl_methods.keys().any(|(r, _)| r == &rec_name);
                            if has_any_impl {
                                if let Some(meth) = self.impl_methods.get(&(rec_name.clone(), member.clone())).copied() {
                                    let expected_args = meth.params.iter().filter(|p| p.name != "self").count();
                                    if args.len() != expected_args {
                                        self.diags.push(Diagnostic::error(
                                            "E0307",
                                            format!("method `{}.{}` expects {} argument(s), found {}", rec_name, member, expected_args, args.len()),
                                            expr.span,
                                        ));
                                    }
                                } else {
                                    self.diags.push(Diagnostic::error(
                                        "E0306",
                                        format!("no method `{}` on record `{}`", member, rec_name),
                                        callee.span,
                                    ));
                                }
                            }
                        }
                    }
                    ExprKind::OptionalChain { target, .. } => {
                        self.check_expr(target, env);
                    }
                    _ => {
                        self.check_expr(callee, env);
                    }
                }
            }
            ExprKind::RecordLit { name, fields } => {
                for (_, v) in fields {
                    self.check_expr(v, env);
                }
                if let Some(rec) = self.records.get(name).copied() {
                    let mut seen = HashSet::new();
                    for (fname, fval) in fields {
                        if !seen.insert(fname.as_str()) {
                            self.diags.push(Diagnostic::error(
                                "E0309",
                                format!("duplicate field `{}` in `{}` record literal", fname, name),
                                fval.span,
                            ));
                        }
                        match rec.fields.iter().find(|rf| &rf.name == fname) {
                            None => {
                                self.diags.push(Diagnostic::error(
                                    "E0309",
                                    format!("record `{}` has no field named `{}`", name, fname),
                                    fval.span,
                                ));
                            }
                            Some(rf) => {
                                let exp = self.resolve_type(&rf.ty);
                                let act = self.infer_simple_expr_type(fval, env);
                                if !Self::is_type_compatible(&exp, &act) {
                                    self.diags.push(Diagnostic::error(
                                        "E0308",
                                        format!(
                                            "field `{}.{}` expected `{:?}`, found `{:?}`",
                                            name, fname, exp, act
                                        ),
                                        fval.span,
                                    ));
                                }
                            }
                        }
                    }
                    for rf in &rec.fields {
                        if !rf.ty.optional && !seen.contains(rf.name.as_str()) {
                            self.diags.push(Diagnostic::error(
                                "E0309",
                                format!("missing required field `{}` in `{}` literal", rf.name, name),
                                expr.span,
                            ));
                        }
                    }
                } else {
                    self.diags.push(Diagnostic::error(
                        "E0309",
                        format!("unknown record type `{}` in record literal", name),
                        expr.span,
                    ));
                }
            }
            ExprKind::List(items) => {
                for it in items {
                    self.check_expr(it, env);
                }
            }
            ExprKind::Index { target, index } => {
                self.check_expr(target, env);
                self.check_expr(index, env);
                let fixed_len = match &target.kind {
                    ExprKind::Ident(name) => env.fixed_lens.get(name).copied(),
                    ExprKind::List(items) => Some(items.len()),
                    _ => None,
                };
                if let (Some(len), Some(idx)) = (fixed_len, eval_static_int(index)) {
                    if idx < 0 || (idx as usize) >= len {
                        self.diags.push(
                            Diagnostic::error(
                                "E0316",
                                format!(
                                    "index {} is out of bounds for fixed container of length {}",
                                    idx, len
                                ),
                                index.span,
                            )
                            .with_hint(format!("index must satisfy 0 <= index < {}", len)),
                        );
                    }
                }
            }
            ExprKind::Match { subject, arms } => {
                self.check_expr(subject, env);
                for arm in arms {
                    self.check_expr(&arm.body, env);
                }
                self.check_match_exhaustiveness(subject, arms, expr.span, env);
            }
            ExprKind::Ident(name) => {
                if !self.in_contract
                    && !env.vars.contains(name)
                    && !self.known_globals.contains(name)
                    && !self.enums.contains_key(name)
                    && !self.records.contains_key(name)
                    && !(self.has_unloaded_c_headers && name.starts_with("mulk_"))
                {
                    self.diags.push(
                        Diagnostic::error(
                            "E0305",
                            format!("undefined identifier `{}`", name),
                            expr.span,
                        )
                        .with_hint("declare with `let` / `var` or import the defining module"),
                    );
                }
            }
            ExprKind::Closure { params, body } => {
                let mut child = env.clone();
                for p in params {
                    child.vars.insert(p.clone());
                }
                self.check_block(body, &mut child);
            }
            ExprKind::LeadingDot(_)
            | ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::Bool(_)
            | ExprKind::String(_) => {}
        }
    }

    fn infer_enum_from_expr(&self, expr: &Expr, env: &LocalEnv) -> Option<String> {
        match &expr.kind {
            ExprKind::Ident(n) => env.enum_types.get(n).cloned(),
            ExprKind::Member { target, .. } => {
                if let ExprKind::Ident(enum_name) = &target.kind {
                    if self.enums.contains_key(enum_name) {
                        return Some(enum_name.clone());
                    }
                }
                None
            }
            ExprKind::Paren(inner) => self.infer_enum_from_expr(inner, env),
            _ => None,
        }
    }

    fn infer_enum_from_arms(&self, arms: &[MatchArm]) -> Option<String> {
        let mut matched_enums = Vec::new();
        for (enum_name, variants) in &self.enums {
            let all_belong = arms.iter().filter(|a| a.pattern != "_").all(|a| {
                if let Some((prefix, var)) = a.pattern.split_once('.') {
                    prefix == enum_name && variants.iter().any(|v| v == var)
                } else {
                    variants.iter().any(|v| v == &a.pattern)
                }
            });
            if all_belong && arms.iter().any(|a| a.pattern != "_") {
                matched_enums.push(enum_name.clone());
            }
        }
        if matched_enums.len() == 1 {
            matched_enums.pop()
        } else {
            None
        }
    }

    fn check_match_exhaustiveness(
        &mut self,
        subject: &Expr,
        arms: &[MatchArm],
        span: Span,
        env: &LocalEnv,
    ) {
        let mut has_wildcard = false;
        let mut seen = HashSet::new();
        for arm in arms {
            if arm.pattern == "_" {
                has_wildcard = true;
            }
            let norm = arm
                .pattern
                .split_once('.')
                .map(|(_, v)| v.to_string())
                .unwrap_or_else(|| arm.pattern.clone());
            if !seen.insert(norm) {
                self.diags.push(Diagnostic::error(
                    "E0314",
                    format!("duplicate match arm `{}`", arm.pattern),
                    arm.span,
                ));
            }
        }

        let target_enum = self
            .infer_enum_from_expr(subject, env)
            .or_else(|| self.infer_enum_from_arms(arms));

        if let Some(enum_name) = target_enum {
            let variants = &self.enums[&enum_name];
            let mut covered = HashSet::new();
            for arm in arms {
                if arm.pattern == "_" {
                    continue;
                }
                let variant = match arm.pattern.split_once('.') {
                    Some((prefix, var)) => {
                        if prefix != enum_name {
                            self.diags.push(Diagnostic::error(
                                "E0314",
                                format!(
                                    "pattern `{}` belongs to `{}` instead of matched enum `{}`",
                                    arm.pattern, prefix, enum_name
                                ),
                                arm.span,
                            ));
                            continue;
                        }
                        var
                    }
                    None => arm.pattern.as_str(),
                };
                if !variants.iter().any(|v| v == variant) {
                    self.diags.push(Diagnostic::error(
                        "E0314",
                        format!("unknown variant `{}` for enum `{}`", variant, enum_name),
                        arm.span,
                    ));
                } else {
                    covered.insert(variant.to_string());
                }
            }

            if !has_wildcard {
                let missing: Vec<&str> = variants
                    .iter()
                    .filter(|v| !covered.contains(v.as_str()))
                    .map(|s| s.as_str())
                    .collect();
                if !missing.is_empty() {
                    self.diags.push(
                        Diagnostic::error(
                            "E0314",
                            format!(
                                "non-exhaustive `match` on enum `{}`: missing variant(s) {}",
                                enum_name,
                                missing.join(", ")
                            ),
                            span,
                        )
                        .with_hint(format!(
                            "handle `{}` or add a wildcard `_ => ...` arm",
                            missing.join("`, `")
                        )),
                    );
                }
            }
        } else if !has_wildcard {
            self.diags.push(
                Diagnostic::error(
                    "E0314",
                    "non-exhaustive `match` expression: wildcard `_` arm required for non-enum subject",
                    span,
                )
                .with_hint("add `_ => ...` as the final match arm"),
            );
        }
    }
}

fn extract_static_arena_cap(ty: &TypeExpr) -> Option<usize> {
    for g in &ty.generics {
        if let TypeArg::Dim(DimArg::Const(n)) = g {
            return Some(*n);
        }
    }
    None
}

fn eval_static_int(expr: &Expr) -> Option<i64> {
    eval_static_int_env(expr, &LocalEnv::default())
}

fn eval_static_int_env(expr: &Expr, env: &LocalEnv) -> Option<i64> {
    match &expr.kind {
        ExprKind::Ident(name) => env.const_ints.get(name).copied(),
        ExprKind::Int { raw, unit: None } => raw.replace('_', "").parse::<i64>().ok(),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr: inner,
        } => eval_static_int_env(inner, env).map(|v| -v),
        ExprKind::Paren(inner) => eval_static_int_env(inner, env),
        ExprKind::Binary { op, left, right } => {
            let l = eval_static_int_env(left, env)?;
            let r = eval_static_int_env(right, env)?;
            match op {
                BinaryOp::Add => l.checked_add(r),
                BinaryOp::Sub => l.checked_sub(r),
                BinaryOp::Mul => l.checked_mul(r),
                BinaryOp::Div if r != 0 => l.checked_div(r),
                BinaryOp::Mod if r != 0 => l.checked_rem(r),
                _ => None,
            }
        }
        _ => None,
    }
}

fn eval_static_num(expr: &Expr) -> Option<f64> {
    match &expr.kind {
        ExprKind::Int { raw, .. } => raw.replace('_', "").parse::<f64>().ok(),
        ExprKind::Float { raw, .. } => raw.replace('_', "").parse::<f64>().ok(),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr: inner,
        } => eval_static_num(inner).map(|v| -v),
        ExprKind::Paren(inner) => eval_static_num(inner),
        _ => None,
    }
}

fn eval_static_bool_env(expr: &Expr, env: &LocalEnv) -> Option<bool> {
    match &expr.kind {
        ExprKind::Ident(name) => env.const_bools.get(name).copied(),
        ExprKind::Bool(b) => Some(*b),
        ExprKind::Paren(inner) => eval_static_bool_env(inner, env),
        ExprKind::Unary {
            op: UnaryOp::Not,
            expr: inner,
        } => eval_static_bool_env(inner, env).map(|b| !b),
        ExprKind::Binary { op, left, right } => match op {
            BinaryOp::And => match (eval_static_bool_env(left, env), eval_static_bool_env(right, env)) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(true), Some(true)) => Some(true),
                _ => None,
            },
            BinaryOp::Or => match (eval_static_bool_env(left, env), eval_static_bool_env(right, env)) {
                (Some(true), _) | (_, Some(true)) => Some(true),
                (Some(false), Some(false)) => Some(false),
                _ => None,
            },
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                if let (Some(l), Some(r)) = (eval_static_int_env(left, env), eval_static_int_env(right, env)) {
                    return Some(match op {
                        BinaryOp::Eq => l == r,
                        BinaryOp::Ne => l != r,
                        BinaryOp::Lt => l < r,
                        BinaryOp::Le => l <= r,
                        BinaryOp::Gt => l > r,
                        BinaryOp::Ge => l >= r,
                        _ => unreachable!(),
                    });
                }
                if let (Some((l_lo, l_hi)), Some((r_lo, r_hi))) = (eval_interval_env(left, env), eval_interval_env(right, env)) {
                    return match op {
                        BinaryOp::Ge => if l_lo >= r_hi { Some(true) } else if l_hi < r_lo { Some(false) } else { None },
                        BinaryOp::Gt => if l_lo > r_hi { Some(true) } else if l_hi <= r_lo { Some(false) } else { None },
                        BinaryOp::Le => if l_hi <= r_lo { Some(true) } else if l_lo > r_hi { Some(false) } else { None },
                        BinaryOp::Lt => if l_hi < r_lo { Some(true) } else if l_lo >= r_hi { Some(false) } else { None },
                        BinaryOp::Eq => if l_lo == l_hi && r_lo == r_hi && l_lo == r_lo { Some(true) } else if l_hi < r_lo || l_lo > r_hi { Some(false) } else { None },
                        BinaryOp::Ne => if l_hi < r_lo || l_lo > r_hi { Some(true) } else if l_lo == l_hi && r_lo == r_hi && l_lo == r_lo { Some(false) } else { None },
                        _ => None,
                    };
                }
                None
            }
            _ => None,
        },
        _ => None,
    }
}
