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
    let empty_protos = HashMap::new();
    check_program_contracts_and_safety_with_c_protos(
        module,
        imported,
        c_symbols,
        &empty_protos,
        diags,
    );
}

pub fn check_program_contracts_and_safety_with_c_protos(
    module: &Module,
    imported: &[Module],
    c_symbols: &[String],
    c_ret_types: &HashMap<String, Option<CProtoRetType>>,
    diags: &mut Vec<Diagnostic>,
) {
    let mut enums: HashMap<String, Vec<String>> = HashMap::new();
    let mut enum_decls: HashMap<String, &EnumDecl> = HashMap::new();
    let mut traits: HashMap<String, &TraitDecl> = HashMap::new();
    let mut trait_impls: HashSet<(String, String)> = HashSet::new();
    let mut records: HashMap<String, &RecordDecl> = HashMap::new();
    let mut func_sigs: HashMap<String, &FuncDecl> = HashMap::new();
    let mut impl_methods: HashMap<(String, String), &FuncDecl> = HashMap::new();
    let mut known_globals: HashSet<String> = [
        "nil", "none", "some", "ok", "err",
        "canBus", "npu0", "npu1", "gpu0", "radio", "net", "fs", "files", "env", "clock",
        "console", "stdout", "stderr", "log", "print", "println", "assert", "assertEq",
        "matmul", "tensorZeros", "tensorOnes", "tensorScale", "staticArena", "predict",
        "channel", "spawn", "await", "ctSelect", "ctSelectU64", "aeadSeal", "aeadOpen", "encrypt",
        "decrypt", "seal", "sealTelemetry", "sealedTagU64", "sealedHex", "hash", "hmac",
        "hmacSha256Hex", "sha256", "blake3", "declassify",
        "wrappingAdd", "wrappingSub", "wrappingMul",
        "saturatingAdd", "saturatingSub", "saturatingMul",
        "checkedAdd", "checkedSub", "checkedMul",
        "check", "parse", "tryParse", "toJson", "toJsonSchema", "toOpenApiSchema", "schemaLastError",
        "schemaAgentHint", "checkForm", "parseForm", "checkEnv", "parseEnv", "checkWire",
        "fromFrames", "transform", "transformFrame", "supervisorTick",
        "LidarFrame", "BodyFrame", "WorldFrame", "JointSpace", "SensorFrame",
        "db", "dbReadOnly", "sql", "dbAutoMigrate", "dbInsertRecord", "dbTransaction",
        "muidNew", "muidNewTyped", "muidNewFor", "muidNewUuidV7", "muidFrom",
        "muidMask", "muidUnmask", "muidIsValid", "muidTimestampMs", "muidSeedDeterministic",
        "step", "waitSignal", "sse", "fleet",
        "withinOk", "raceWinner", "raceCancelled", "superviseRestarts",
        "rtOverruns", "rtLastJitterNs", "rtTicks", "rtP99JitterNs", "rtElapsedNs",
        "toKelvin", "toCelsius",
        "Own", "Option", "Result", "Some", "None", "Ok", "Err",
        "List", "Map", "Set", "Text", "TextBuf", "Bytes", "Lock", "ReadWrite", "Atomic",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();

    let mut has_c_imports = false;
    enums
        .entry("Option".to_string())
        .or_insert_with(|| vec!["Some".to_string(), "None".to_string()]);
    enums
        .entry("Result".to_string())
        .or_insert_with(|| vec!["Ok".to_string(), "Err".to_string()]);
    let mut seen_funcs: HashSet<(usize, String)> = HashSet::new();
    for (midx, m) in imported.iter().chain(std::iter::once(module)).enumerate() {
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
                    enum_decls.insert(e.name.clone(), e);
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
                    if !seen_funcs.insert((midx, f.name.clone())) {
                        diags.push(
                            Diagnostic::error(
                                "E0305",
                                format!("duplicate function declaration `{}` in module", f.name),
                                f.span,
                            )
                            .with_hint("rename or remove the duplicate top-level `func`"),
                        );
                    } else {
                        known_globals.insert(f.name.clone());
                        func_sigs.insert(f.name.clone(), f);
                    }
                }
                Item::Task(t) => {
                    known_globals.insert(t.name.clone());
                }
                Item::Impl(im) => {
                    if let Some(tr_name) = &im.trait_name {
                        trait_impls.insert((tr_name.clone(), im.target.name.clone()));
                    }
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
        enum_decls,
        traits,
        trait_impls,
        records,
        generic_order_tparams: func_sigs
            .iter()
            .filter(|(_, f)| !f.type_params.is_empty())
            .map(|(n, f)| (n.clone(), collect_generic_order_tparams(f)))
            .collect(),
        func_sigs,
        impl_methods,
        known_globals,
        has_unloaded_c_headers: has_c_imports && c_symbols.is_empty(),
        c_ret_types: c_ret_types.clone(),
        diags,
        in_throws: false,
        in_contract: false,
        loop_depth: 0,
        cur_return_type: None,
        cur_return_type_name: None,
        cur_ensures: Vec::new(),
    };
    checker.check_module(module);
}

fn collect_generic_order_tparams(f: &FuncDecl) -> HashSet<String> {
    let mut var_tp: HashMap<String, String> = HashMap::new();
    for p in &f.params {
        if f.type_params.contains(&p.ty.name) {
            var_tp.insert(p.name.clone(), p.ty.name.clone());
        }
    }
    let mut out = HashSet::new();
    fn visit_expr(e: &Expr, var_tp: &HashMap<String, String>, out: &mut HashSet<String>) {
        match &e.kind {
            ExprKind::Binary { op, left, right } => {
                if matches!(op, BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge) {
                    if let ExprKind::Ident(l) = &left.kind {
                        if let Some(tp) = var_tp.get(l) {
                            out.insert(tp.clone());
                        }
                    }
                    if let ExprKind::Ident(r) = &right.kind {
                        if let Some(tp) = var_tp.get(r) {
                            out.insert(tp.clone());
                        }
                    }
                }
                visit_expr(left, var_tp, out);
                visit_expr(right, var_tp, out);
            }
            ExprKind::Paren(i) | ExprKind::Unary { expr: i, .. } | ExprKind::Secret(i) | ExprKind::Ownership { expr: i, .. } => {
                visit_expr(i, var_tp, out);
            }
            ExprKind::Call { callee, args } => {
                visit_expr(callee, var_tp, out);
                for a in args {
                    visit_expr(&a.value, var_tp, out);
                }
            }
            ExprKind::Block(b) => visit_block(b, var_tp, out),
            _ => {}
        }
    }
    fn visit_block(b: &Block, var_tp: &HashMap<String, String>, out: &mut HashSet<String>) {
        for s in &b.stmts {
            match s {
                Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } | Stmt::Let { value: v, .. } => {
                    visit_expr(v, var_tp, out);
                }
                Stmt::If { cond, then_block, else_block, .. } => {
                    visit_expr(cond, var_tp, out);
                    visit_block(then_block, var_tp, out);
                    if let Some(eb) = else_block {
                        visit_block(eb, var_tp, out);
                    }
                }
                Stmt::While { cond, body, .. } => {
                    visit_expr(cond, var_tp, out);
                    visit_block(body, var_tp, out);
                }
                Stmt::For { body, .. } | Stmt::ForEach { body, .. } | Stmt::Block(body) | Stmt::Cleanup { body, .. } => {
                    visit_block(body, var_tp, out);
                }
                _ => {}
            }
        }
    }
    visit_block(&f.body, &var_tp, &mut out);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SimpleType {
    /// Used strictly for external C header FFI calls / generic `T` / untyped polymorphic builtins
    External,
    /// Void (`()` / C `void`) return type — invalid in value/sink positions
    Void,
    /// Imported C function whose prototype return type could not be determined
    UnknownC,
    /// Sentinel after emitting `E0308` so downstream checks do not cascade
    Error,
    Int,
    Float,
    Bool,
    Str,
    Muid(Option<String>),
    Sealed(Box<SimpleType>),
    Fn(Vec<SimpleType>, Box<SimpleType>),
    Record(String),
    Enum(String),
}

fn extract_fixed_array_len(ty: &TypeExpr) -> Option<usize> {
    if ty.name != "Array" {
        return None;
    }
    match ty.generics.get(1) {
        Some(TypeArg::Dim(DimArg::Const(n))) => Some(*n),
        _ => None,
    }
}

fn map_simple_type(ty: &TypeExpr) -> SimpleType {
    if ty.name == "Muid" {
        let entity = ty.generics.first().and_then(|g| match g {
            TypeArg::Type(inner) => Some(inner.name.clone()),
            _ => None,
        });
        return SimpleType::Muid(entity);
    }
    if ty.name == "Sealed" {
        let inner = ty
            .generics
            .first()
            .and_then(|g| match g {
                TypeArg::Type(t) => Some(map_simple_type(t)),
                _ => None,
            })
            .unwrap_or(SimpleType::External);
        return SimpleType::Sealed(Box::new(inner));
    }
    match ty.name.as_str() {
        "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "Int" | "Port" => SimpleType::Int,
        "f16" | "f32" | "f64" | "Float" => SimpleType::Float,
        "bool" | "Bool" => SimpleType::Bool,
        "str" | "Text" | "Email" | "Uuid" | "Url" | "Ipv4" | "Hostname" | "Slug"
        | "MacAddress" | "IsoDate" | "SemVer" | "Decimal" | "Timestamp" | "Bytes" => SimpleType::Str,
        _ => SimpleType::External,
    }
}

struct SafetyChecker<'a> {
    enums: HashMap<String, Vec<String>>,
    enum_decls: HashMap<String, &'a EnumDecl>,
    traits: HashMap<String, &'a TraitDecl>,
    trait_impls: HashSet<(String, String)>,
    records: HashMap<String, &'a RecordDecl>,
    generic_order_tparams: HashMap<String, HashSet<String>>,
    func_sigs: HashMap<String, &'a FuncDecl>,
    impl_methods: HashMap<(String, String), &'a FuncDecl>,
    known_globals: HashSet<String>,
    has_unloaded_c_headers: bool,
    c_ret_types: HashMap<String, Option<CProtoRetType>>,
    diags: &'a mut Vec<Diagnostic>,
    in_throws: bool,
    in_contract: bool,
    loop_depth: usize,
    cur_return_type: Option<SimpleType>,
    cur_return_type_name: Option<String>,
    cur_ensures: Vec<Expr>,
}

#[derive(Default, Clone)]
struct LocalEnv {
    vars: HashSet<String>,
    var_types: HashMap<String, SimpleType>,
    var_type_names: HashMap<String, String>,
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
                    self.cur_return_type_name = t.return_type.as_ref().map(|r| r.name.clone());
                    self.cur_ensures.clear();
                    let mut env = LocalEnv::default();
                    for p in &t.params {
                        env.vars.insert(p.name.clone());
                        env.var_types.insert(p.name.clone(), self.resolve_type(&p.ty));
                        env.var_type_names.insert(p.name.clone(), p.ty.name.clone());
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
                    self.cur_return_type_name = None;
                    self.check_block(&t.body, &mut env);
                }
                Item::Route(rt) => {
                    let mut env = LocalEnv::default();
                    for p in &["db", "req", "path", "query", "headers", "body", "auth", "redis", "queue", "sse", "ws", "fleet", "net"] {
                        env.vars.insert((*p).to_string());
                    }
                    self.in_throws = rt.throws.is_some();
                    self.cur_return_type = None;
                    self.cur_return_type_name = None;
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
        self.cur_return_type_name = f.return_type.as_ref().map(|t| t.name.clone());
        let mut env = LocalEnv::default();
        for p in &f.params {
            env.vars.insert(p.name.clone());
            env.var_types.insert(p.name.clone(), self.resolve_type(&p.ty));
            env.var_type_names.insert(p.name.clone(), p.ty.name.clone());
            if self.enums.contains_key(&p.ty.name) {
                env.enum_types.insert(p.name.clone(), p.ty.name.clone());
            }
            if p.ty.name == "StaticArena" {
                if let Some(cap) = extract_static_arena_cap(&p.ty) {
                    env.fixed_lens.insert(p.name.clone(), cap);
                }
            } else if let Some(cap) = extract_fixed_array_len(&p.ty) {
                env.fixed_lens.insert(p.name.clone(), cap);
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
        self.cur_return_type_name = None;
        self.in_throws = false;
    }

    fn resolve_type(&self, ty: &TypeExpr) -> SimpleType {
        if ty.name == "Fn" && !ty.generics.is_empty() {
            let n = ty.generics.len() - 1;
            let ps = ty.generics[..n]
                .iter()
                .map(|g| match g {
                    TypeArg::Type(t) => self.resolve_type(t),
                    _ => SimpleType::External,
                })
                .collect();
            let rt = match ty.generics.last() {
                Some(TypeArg::Type(t)) => self.resolve_type(t),
                _ => SimpleType::External,
            };
            return SimpleType::Fn(ps, Box::new(rt));
        }
        if matches!(
            ty.name.as_str(),
            "Radians" | "NewtonMeters" | "NmPerRad" | "Microseconds" | "Milliseconds"
                | "Seconds" | "Meters" | "Kilometers" | "Millimeters" | "Degrees"
                | "Nanoseconds" | "Hertz" | "Kelvin" | "TempC" | "TempF" | "DeltaC"
                | "DeltaCelsius" | "Volts" | "Amperes" | "Watts" | "Joules" | "Newtons"
        ) {
            return SimpleType::Float;
        }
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
            ExprKind::Int { .. } => SimpleType::Int,
            ExprKind::Float { .. } => SimpleType::Float,
            ExprKind::Bool(_) => SimpleType::Bool,
            ExprKind::String(_) => SimpleType::Str,
            ExprKind::Ident(n) => {
                if let Some(ty) = env.var_types.get(n) {
                    return ty.clone();
                }
                if self.enums.contains_key(n) {
                    return SimpleType::Enum(n.clone());
                }
                if self.records.contains_key(n) {
                    return SimpleType::Record(n.clone());
                }
                if matches!(
                    n.as_str(),
                    "canBus" | "npu0" | "npu1" | "gpu0" | "radio" | "net" | "fs" | "files"
                        | "env" | "clock" | "console" | "stdout" | "stderr" | "db" | "dbReadOnly"
                ) {
                    return SimpleType::Int;
                }
                SimpleType::External
            }
            ExprKind::RecordLit { name, .. } => SimpleType::Record(name.clone()),
            ExprKind::Paren(inner) | ExprKind::Secret(inner) | ExprKind::Ownership { expr: inner, .. } => {
                self.infer_simple_expr_type(inner, env)
            }
            ExprKind::Unary { op, expr: inner } => match op {
                UnaryOp::Not => SimpleType::Bool,
                UnaryOp::Neg => {
                    let it = self.infer_simple_expr_type(inner, env);
                    if matches!(it, SimpleType::Int | SimpleType::Float | SimpleType::External) {
                        it
                    } else {
                        SimpleType::Error
                    }
                }
            },
            ExprKind::Binary { op, left, right } => {
                let lt = self.infer_simple_expr_type(left, env);
                let rt = self.infer_simple_expr_type(right, env);
                match op {
                    BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
                    | BinaryOp::And | BinaryOp::Or => SimpleType::Bool,
                    BinaryOp::Add => match (&lt, &rt) {
                        (SimpleType::Error, _) | (_, SimpleType::Error) => SimpleType::Error,
                        (SimpleType::Str, SimpleType::Str) => SimpleType::Str,
                        (SimpleType::Str, SimpleType::External) | (SimpleType::External, SimpleType::Str) => {
                            SimpleType::Str
                        }
                        (SimpleType::Float, SimpleType::Float | SimpleType::Int | SimpleType::External)
                        | (SimpleType::Int | SimpleType::External, SimpleType::Float) => SimpleType::Float,
                        (SimpleType::Int, SimpleType::Int | SimpleType::External)
                        | (SimpleType::External, SimpleType::Int) => SimpleType::Int,
                        (SimpleType::External, SimpleType::External) => SimpleType::External,
                        _ => SimpleType::Error,
                    },
                    BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => match (&lt, &rt) {
                        (SimpleType::Error, _) | (_, SimpleType::Error) => SimpleType::Error,
                        (SimpleType::Float, SimpleType::Float | SimpleType::Int | SimpleType::External)
                        | (SimpleType::Int | SimpleType::External, SimpleType::Float) => SimpleType::Float,
                        (SimpleType::Int, SimpleType::Int | SimpleType::External)
                        | (SimpleType::External, SimpleType::Int) => SimpleType::Int,
                        (SimpleType::External, SimpleType::External) => SimpleType::External,
                        _ => SimpleType::Error,
                    },
                }
            }
            ExprKind::Member { target, member } => {
                if let ExprKind::Ident(enum_name) = &target.kind {
                    if self.enums.contains_key(enum_name) {
                        return SimpleType::Enum(enum_name.clone());
                    }
                }
                if let SimpleType::Record(rec_name) = self.infer_simple_expr_type(target, env) {
                    if let Some(rec) = self.records.get(&rec_name) {
                        if let Some(rf) = rec.fields.iter().find(|f| &f.name == member) {
                            return self.resolve_type(&rf.ty);
                        }
                    }
                }
                SimpleType::External
            }
            ExprKind::Coalesce { fallback, .. } => {
                self.infer_simple_expr_type(fallback, env)
            }
            ExprKind::Latest { fallback, .. } => self.infer_simple_expr_type(fallback, env),
            ExprKind::IfExpr {
                then_expr,
                else_expr,
                ..
            } => {
                let tt = self.infer_simple_expr_type(then_expr, env);
                let et = self.infer_simple_expr_type(else_expr, env);
                if matches!((&tt, &et), (SimpleType::Float, SimpleType::Int) | (SimpleType::Int, SimpleType::Float)) {
                    SimpleType::Float
                } else if matches!(tt, SimpleType::External) {
                    et
                } else {
                    tt
                }
            }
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
                    if matches!(fn_name.as_str(), "toJson" | "toJsonSchema" | "toOpenApiSchema" | "schemaLastError" | "schemaAgentHint" | "parseForm" | "parseEnv") {
                        return SimpleType::Str;
                    }
                    if matches!(fn_name.as_str(), "dbAutoMigrate" | "dbInsertRecord" | "sql" | "dbTransaction" | "muidTimestampMs" | "muidSeedDeterministic") {
                        return SimpleType::Int;
                    }
                    if matches!(fn_name.as_str(), "muidIsValid") {
                        return SimpleType::Bool;
                    }
                    if fn_name == "declassify" && !args.is_empty() {
                        return self.infer_simple_expr_type(&args[0].value, env);
                    }
                    if matches!(fn_name.as_str(), "encrypt" | "aeadSeal") && !args.is_empty() {
                        let inner = self.infer_simple_expr_type(&args[0].value, env);
                        return SimpleType::Sealed(Box::new(inner));
                    }
                    if fn_name == "sealTelemetry" {
                        return SimpleType::Sealed(Box::new(SimpleType::Float));
                    }
                    if matches!(fn_name.as_str(), "decrypt" | "aeadOpen") && !args.is_empty() {
                        let s_ty = self.infer_simple_expr_type(&args[0].value, env);
                        if let SimpleType::Sealed(inner) = s_ty {
                            return *inner;
                        }
                        return SimpleType::External;
                    }
                    if matches!(fn_name.as_str(), "sealedHex" | "hmacSha256Hex") {
                        return SimpleType::Str;
                    }
                    if matches!(
                        fn_name.as_str(),
                        "sealedTagU64" | "seal" | "hash" | "hmac" | "ctSelect" | "ctSelectU64"
                            | "wrappingAdd" | "wrappingSub" | "wrappingMul"
                            | "saturatingAdd" | "saturatingSub" | "saturatingMul"
                    ) {
                        return SimpleType::Int;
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
                    if let Some(fn_name) = match &callee.kind {
                        ExprKind::Ident(s) => Some(s),
                        _ => None,
                    } {
                        if let Some(SimpleType::Fn(_, rt)) = env.var_types.get(fn_name) {
                            return (**rt).clone();
                        }
                        if let Some(fdecl) = self.func_sigs.get(fn_name.as_str()).copied() {
                            if let Some(rt) = &fdecl.return_type {
                                return self.resolve_type(rt);
                            }
                        }
                        if let Some(proto_ret) = self.c_ret_types.get(fn_name.as_str()) {
                            return match proto_ret {
                                Some(
                                    CProtoRetType::I8
                                    | CProtoRetType::I16
                                    | CProtoRetType::I32
                                    | CProtoRetType::I64
                                    | CProtoRetType::U8
                                    | CProtoRetType::U16
                                    | CProtoRetType::U32
                                    | CProtoRetType::U64,
                                ) => SimpleType::Int,
                                Some(CProtoRetType::F32 | CProtoRetType::F64) => SimpleType::Float,
                                Some(CProtoRetType::Bool) => SimpleType::Bool,
                                Some(CProtoRetType::Str) => SimpleType::Str,
                                Some(CProtoRetType::Void) => SimpleType::Void,
                                Some(CProtoRetType::Sealed) => {
                                    SimpleType::Sealed(Box::new(SimpleType::External))
                                }
                                None => SimpleType::UnknownC,
                            };
                        }
                    }
                }
                if let ExprKind::Member { target, .. } = &callee.kind {
                    if let ExprKind::Ident(en) = &target.kind {
                        if self.enums.contains_key(en) {
                            return SimpleType::Enum(en.clone());
                        }
                    }
                }
                if let ExprKind::Member { target, member } = &callee.kind {
                    if let SimpleType::Record(rec_name) = self.infer_simple_expr_type(target, env) {
                        if let Some(meth) = self.impl_methods.get(&(rec_name, member.clone())) {
                            if let Some(rt) = &meth.return_type {
                                return self.resolve_type(rt);
                            }
                        }
                    }
                    if matches!(member.as_str(), "count" | "all" | "delete" | "transaction" | "savepoint" | "remaining" | "alloc") {
                        return SimpleType::Int;
                    }
                    if matches!(member.as_str(), "asStr" | "toStrOwned") {
                        return SimpleType::Str;
                    }
                }
                SimpleType::External
            }
            ExprKind::Closure {
                params,
                param_types,
                return_type,
                is_fn_syntax,
                body,
            } => {
                if *is_fn_syntax || !param_types.is_empty() || return_type.is_some() {
                    let ps: Vec<SimpleType> = (0..params.len())
                        .map(|i| {
                            param_types
                                .get(i)
                                .and_then(|o| o.as_ref())
                                .map(|t| self.resolve_type(t))
                                .unwrap_or(SimpleType::External)
                        })
                        .collect();
                    let rt = if let Some(r) = return_type {
                        self.resolve_type(r)
                    } else {
                        let mut c_env = env.clone();
                        for (p, pty) in params.iter().zip(&ps) {
                            c_env.vars.insert(p.clone());
                            c_env.var_types.insert(p.clone(), pty.clone());
                        }
                        match body.stmts.last() {
                            Some(Stmt::Expr { expr: le, .. }) => self.infer_simple_expr_type(le, &c_env),
                            Some(Stmt::Return { value: Some(le), .. }) => self.infer_simple_expr_type(le, &c_env),
                            _ => SimpleType::External,
                        }
                    };
                    return SimpleType::Fn(ps, Box::new(rt));
                }
                SimpleType::External
            }
            _ => SimpleType::External,
        }
    }

    fn is_type_compatible(expected: &SimpleType, actual: &SimpleType) -> bool {
        match (expected, actual) {
            (SimpleType::Error, _) | (_, SimpleType::Error) => true,
            (SimpleType::External, _) | (_, SimpleType::External) => true,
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
            (SimpleType::Sealed(a), SimpleType::Sealed(b)) => Self::is_type_compatible(a, b),
            (SimpleType::Fn(ep, er), SimpleType::Fn(ap, ar)) => {
                ep.len() == ap.len()
                    && ep.iter().zip(ap.iter()).all(|(e, a)| {
                        matches!(
                            (e, a),
                            (SimpleType::External | SimpleType::Error, _)
                                | (_, SimpleType::External | SimpleType::Error)
                        ) || e == a
                    })
                    && (matches!(er.as_ref(), SimpleType::External | SimpleType::Error)
                        || matches!(ar.as_ref(), SimpleType::External | SimpleType::Error)
                        || er == ar)
            }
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
        let mut block_locals: HashSet<String> = HashSet::new();
        for stmt in &block.stmts {
            if let Stmt::Let { name, span, .. } = stmt {
                if name != "_" && !block_locals.insert(name.clone()) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0305",
                            format!("duplicate local declaration `{}` in the same block", name),
                            *span,
                        )
                        .with_hint("assign without `let`/`var` (`x = ...`) or choose a distinct name"),
                    );
                }
            }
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
                    env.var_type_names.insert(name.clone(), t.name.clone());
                    self.check_int_literal_range(&t.name, value);
                    if let ExprKind::List(items) = &value.kind {
                        let elem_name = match t.generics.first() {
                            Some(TypeArg::Type(inner)) => inner.name.as_str(),
                            _ => t.name.trim_start_matches('[').trim_end_matches(']'),
                        };
                        if !elem_name.is_empty() {
                            for item in items {
                                self.check_int_literal_range(elem_name, item);
                            }
                        }
                    }
                    if self.enums.contains_key(&t.name) {
                        env.enum_types.insert(name.clone(), t.name.clone());
                        if let Some(ed) = self.enum_decls.get(&t.name).copied() {
                            if !ed.type_params.is_empty() && t.generics.len() == ed.type_params.len() {
                                if let ExprKind::Call { callee, args } = &value.kind {
                                    if let ExprKind::Member { target, member } = &callee.kind {
                                        if matches!(&target.kind, ExprKind::Ident(en) if en == &t.name) {
                                            if let Some(ev) = ed.variants.iter().find(|v| &v.name == member) {
                                                if args.len() != ev.fields.len() {
                                                    self.diags.push(Diagnostic::error(
                                                        "E0307",
                                                        format!(
                                                            "enum variant `{}.{}` expects {} argument(s), found {}",
                                                            t.name, member, ev.fields.len(), args.len()
                                                        ),
                                                        value.span,
                                                    ));
                                                } else {
                                                    let tp_map: HashMap<&str, &TypeExpr> = ed
                                                        .type_params
                                                        .iter()
                                                        .zip(t.generics.iter())
                                                        .filter_map(|(tp, ga)| match ga {
                                                            TypeArg::Type(sub) => Some((tp.as_str(), sub)),
                                                            _ => None,
                                                        })
                                                        .collect();
                                                    for (vf, arg) in ev.fields.iter().zip(args.iter()) {
                                                        let concrete_ty = tp_map.get(vf.name.as_str()).copied().unwrap_or(vf);
                                                        let exp = self.resolve_type(concrete_ty);
                                                        let act = self.infer_simple_expr_type(&arg.value, env);
                                                        if !Self::is_type_compatible(&exp, &act) {
                                                            self.diags.push(Diagnostic::error(
                                                                "E0308",
                                                                format!(
                                                                    "argument to `{}.{}` has wrong type: expected `{:?}`, found `{:?}`",
                                                                    t.name, member, exp, act
                                                                ),
                                                                arg.value.span,
                                                            ));
                                                        }
                                                        self.check_int_literal_range(&concrete_ty.name, &arg.value);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if t.name == "StaticArena" {
                        if let Some(cap) = extract_static_arena_cap(t) {
                            env.fixed_lens.insert(name.clone(), cap);
                        }
                    } else if let Some(cap) = extract_fixed_array_len(t) {
                        env.fixed_lens.insert(name.clone(), cap);
                    }
                } else {
                    if matches!(inferred, SimpleType::Void | SimpleType::UnknownC) {
                        self.diags.push(Diagnostic::error(
                            "E0308",
                            format!(
                                "cannot infer type for `{}` from C call with void or unknown return type",
                                name
                            ),
                            value.span,
                        ));
                    }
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
                let target_ty = self.infer_simple_expr_type(target, env);
                let val_ty = self.infer_simple_expr_type(value, env);
                if !Self::is_type_compatible(&target_ty, &val_ty) {
                    self.diags.push(Diagnostic::error(
                        "E0308",
                        format!(
                            "assignment type mismatch: expected `{:?}`, found `{:?}`",
                            target_ty, val_ty
                        ),
                        value.span,
                    ));
                }
                if let ExprKind::Ident(name) = &target.kind {
                    if let Some(tname) = env.var_type_names.get(name).cloned() {
                        self.check_int_literal_range(&tname, value);
                    }
                    if let Some(iv) = eval_static_int_env(value, env) {
                        env.const_ints.insert(name.clone(), iv);
                    } else {
                        env.const_ints.remove(name);
                    }
                } else if let ExprKind::Member { target: rec_target, member } = &target.kind {
                    if let SimpleType::Record(rec_name) = self.infer_simple_expr_type(rec_target, env) {
                        if let Some(rec) = self.records.get(&rec_name).copied() {
                            if let Some(rf) = rec.fields.iter().find(|f| &f.name == member) {
                                self.check_int_literal_range(&rf.ty.name, value);
                                if !rec.is_table {
                                    self.check_field_limit_clause(&rec_name, rf, value, env);
                                }
                            }
                        }
                    }
                }
            }
            Stmt::Send { value, target, .. } => {
                self.check_expr(value, env);
                let val_ty = self.infer_simple_expr_type(value, env);
                if matches!(val_ty, SimpleType::Void | SimpleType::UnknownC) {
                    self.diags.push(Diagnostic::error(
                        "E0308",
                        "cannot send value from C FFI call with void or unknown return type",
                        value.span,
                    ));
                }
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
                    if let Some(ref tname) = self.cur_return_type_name.clone() {
                        self.check_int_literal_range(tname, v);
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
            Stmt::ForEach {
                var, iter, body, ..
            } => {
                self.check_expr(iter, env);
                let mut child = env.clone();
                child.vars.insert(var.clone());
                self.loop_depth += 1;
                self.check_block(body, &mut child);
                self.loop_depth -= 1;
            }
            Stmt::While { cond, body, .. } => {
                self.check_expr(cond, env);
                let cond_ty = self.infer_simple_expr_type(cond, env);
                if !Self::is_type_compatible(&SimpleType::Bool, &cond_ty) {
                    self.diags.push(Diagnostic::error(
                        "E0308",
                        format!("`while` condition must have type `bool`, found `{:?}`", cond_ty),
                        cond.span,
                    ));
                }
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
                let cond_ty = self.infer_simple_expr_type(cond, env);
                if !Self::is_type_compatible(&SimpleType::Bool, &cond_ty) {
                    self.diags.push(Diagnostic::error(
                        "E0308",
                        format!("`if` condition must have type `bool`, found `{:?}`", cond_ty),
                        cond.span,
                    ));
                }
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
            Stmt::Block(b) | Stmt::Cleanup { body: b, .. } => {
                let mut child = env.clone();
                self.check_block(b, &mut child);
            }
            Stmt::Expr { expr, .. } => self.check_expr(expr, env),
        }
    }

    fn check_int_literal_range(&mut self, ty_name: &str, expr: &Expr) {
        let Some((min_v, max_v)) = int_type_bounds(ty_name) else {
            return;
        };
        if let Some(res) = parse_int_literal_i128(expr) {
            let out_of_range = match res {
                Ok(v) => v < min_v || v > max_v,
                Err(()) => true,
            };
            if out_of_range {
                self.diags.push(
                    Diagnostic::error(
                        "E0308",
                        format!(
                            "integer literal out of range for `{}` (valid range: {}..={})",
                            ty_name, min_v, max_v
                        ),
                        expr.span,
                    )
                    .with_hint(format!("widen the target type or choose a value in {}..={}", min_v, max_v)),
                );
            }
        }
    }

    fn check_field_limit_clause(&mut self, rec_name: &str, rf: &FieldDecl, val: &Expr, env: &LocalEnv) {
        let Some((lo_expr, hi_expr)) = &rf.limit else {
            return;
        };
        let (Some(lo), Some(hi)) = (
            eval_static_limit_num(lo_expr, env),
            eval_static_limit_num(hi_expr, env),
        ) else {
            return;
        };
        if lo > hi {
            return;
        }
        let is_str_ty = matches!(
            rf.ty.name.as_str(),
            "str" | "Text" | "Email" | "Uuid" | "Muid" | "Url" | "Hostname" | "Slug"
                | "Ipv4" | "MacAddress" | "IsoDate" | "SemVer"
        );
        if is_str_ty {
            if let Some(s) = extract_static_string(val) {
                let len = s.len() as f64;
                if len < lo || len > hi {
                    let display_val = if rf.is_secret {
                        "[REDACTED]".to_string()
                    } else {
                        format!("length {}", s.len())
                    };
                    self.diags.push(Diagnostic::error(
                        "E0317",
                        format!(
                            "field `{}.{}` ({}) violates `limit {}..{}`",
                            rec_name, rf.name, display_val, lo as i64, hi as i64
                        ),
                        val.span,
                    ));
                }
            }
            return;
        }
        if let Some(v) = eval_static_limit_num(val, env) {
            if v < lo || v > hi {
                let display_val = if rf.is_secret {
                    "[REDACTED]".to_string()
                } else {
                    format!("value {}", v)
                };
                self.diags.push(Diagnostic::error(
                    "E0317",
                    format!(
                        "field `{}.{}` ({}) violates `limit {}..{}`",
                        rec_name, rf.name, display_val, lo, hi
                    ),
                    val.span,
                ));
            }
        }
    }

    fn check_expr(&mut self, expr: &Expr, env: &LocalEnv) {
        match &expr.kind {
            ExprKind::Binary { op, left, right } => {
                self.check_expr(left, env);
                self.check_expr(right, env);
                let lt = self.infer_simple_expr_type(left, env);
                let rt = self.infer_simple_expr_type(right, env);
                let bad = match (&lt, &rt) {
                    (SimpleType::Error, _) | (_, SimpleType::Error) => false,
                    _ => match op {
                        BinaryOp::Add => !matches!(
                            (&lt, &rt),
                            (SimpleType::Str, SimpleType::Str)
                                | (SimpleType::Str, SimpleType::External)
                                | (SimpleType::External, SimpleType::Str)
                                | (
                                    SimpleType::Int | SimpleType::Float | SimpleType::External,
                                    SimpleType::Int | SimpleType::Float | SimpleType::External
                                )
                        ),
                        BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => !matches!(
                            (&lt, &rt),
                            (
                                SimpleType::Int | SimpleType::Float | SimpleType::External,
                                SimpleType::Int | SimpleType::Float | SimpleType::External
                            )
                        ),
                        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => !matches!(
                            (&lt, &rt),
                            (SimpleType::Str, SimpleType::Str)
                                | (SimpleType::Str, SimpleType::External)
                                | (SimpleType::External, SimpleType::Str)
                                | (
                                    SimpleType::Int | SimpleType::Float | SimpleType::External,
                                    SimpleType::Int | SimpleType::Float | SimpleType::External
                                )
                        ),
                        BinaryOp::Eq | BinaryOp::Ne => {
                            !Self::is_type_compatible(&lt, &rt) && !Self::is_type_compatible(&rt, &lt)
                        }
                        BinaryOp::And | BinaryOp::Or => {
                            !matches!(lt, SimpleType::Bool | SimpleType::External)
                                || !matches!(rt, SimpleType::Bool | SimpleType::External)
                        }
                    },
                };
                if bad {
                    self.diags.push(Diagnostic::error(
                        "E0308",
                        format!(
                            "incompatible operand types for operator `{:?}`: `{:?}` and `{:?}`",
                            op, lt, rt
                        ),
                        expr.span,
                    ));
                }
            }
            ExprKind::Coalesce { opt: left, fallback: right } => {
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
            ExprKind::Unary { op, expr: inner } => {
                self.check_expr(inner, env);
                let it = self.infer_simple_expr_type(inner, env);
                match op {
                    UnaryOp::Neg => {
                        if matches!(it, SimpleType::Str | SimpleType::Bool | SimpleType::Record(_) | SimpleType::Enum(_)) {
                            self.diags.push(Diagnostic::error(
                                "E0308",
                                format!("cannot apply unary `-` to `{:?}`", it),
                                expr.span,
                            ));
                        }
                    }
                    UnaryOp::Not => {
                        if !matches!(it, SimpleType::Bool | SimpleType::External | SimpleType::Error) {
                            self.diags.push(Diagnostic::error(
                                "E0308",
                                format!("unary `!` requires `bool`, found `{:?}`", it),
                                expr.span,
                            ));
                        }
                    }
                }
            }
            ExprKind::Ownership { expr: inner, .. }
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
                            if args.iter().any(|a| a.label.is_some()) {
                                let mut seen_label = false;
                                let mut seen_lbls: HashSet<&str> = HashSet::new();
                                for a in args {
                                    if let Some(lbl) = &a.label {
                                        seen_label = true;
                                        if !callee_fn.params.iter().any(|p| &p.name == lbl) {
                                            self.diags.push(Diagnostic::error(
                                                "E0318",
                                                format!("unknown argument label `{}` in call to `{}`", lbl, fn_name),
                                                a.value.span,
                                            ));
                                        } else if !seen_lbls.insert(lbl.as_str()) {
                                            self.diags.push(Diagnostic::error(
                                                "E0318",
                                                format!("duplicate argument label `{}` in call to `{}`", lbl, fn_name),
                                                a.value.span,
                                            ));
                                        }
                                    } else if seen_label {
                                        self.diags.push(Diagnostic::error(
                                            "E0318",
                                            format!("positional argument cannot follow a labelled argument in call to `{}`", fn_name),
                                            a.value.span,
                                        ));
                                    }
                                }
                            }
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
                                let ordered_args: Vec<&CallArg> = if args.iter().any(|a| a.label.is_some()) {
                                    let mut slots: Vec<Option<&CallArg>> = vec![None; callee_fn.params.len()];
                                    for (i, a) in args.iter().enumerate() {
                                        if let Some(lbl) = &a.label {
                                            if let Some(pi) = callee_fn.params.iter().position(|p| &p.name == lbl) {
                                                slots[pi] = Some(a);
                                            }
                                        } else if i < slots.len() {
                                            slots[i] = Some(a);
                                        }
                                    }
                                    if slots.iter().all(|s| s.is_some()) {
                                        slots.into_iter().flatten().collect()
                                    } else {
                                        args.iter().collect()
                                    }
                                } else {
                                    args.iter().collect()
                                };
                                for (param, arg) in callee_fn.params.iter().zip(ordered_args.iter().copied()) {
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
                                    if let Some(exp_len) = extract_fixed_array_len(&param.ty) {
                                        let act_len = match &arg.value.kind {
                                            ExprKind::List(items) => Some(items.len()),
                                            ExprKind::Ident(vn) => env.fixed_lens.get(vn).copied(),
                                            _ => None,
                                        };
                                        if let Some(got_len) = act_len {
                                            if got_len != exp_len {
                                                self.diags.push(Diagnostic::error(
                                                    "E0316",
                                                    format!(
                                                        "array length mismatch for parameter `{}` of `{}`: expected {} element(s), found {}",
                                                        param.name, fn_name, exp_len, got_len
                                                    ),
                                                    arg.value.span,
                                                ));
                                            }
                                        }
                                    }
                                    self.check_int_literal_range(&param.ty.name, &arg.value);
                                }
                                // Check mixed argument types mapped to the same generic type parameter
                                for tp in &callee_fn.type_params {
                                    let mut bound_ty: Option<SimpleType> = None;
                                    for (param, arg) in callee_fn.params.iter().zip(ordered_args.iter().copied()) {
                                        if param.ty.name == *tp {
                                            let act = self.infer_simple_expr_type(&arg.value, env);
                                            if matches!(act, SimpleType::External | SimpleType::Error) {
                                                continue;
                                            }
                                            if let Some(ref prev) = bound_ty {
                                                if prev != &act {
                                                    self.diags.push(Diagnostic::error(
                                                        "E0308",
                                                        format!(
                                                            "inconsistent types inferred for type parameter `{}` in call to `{}`: expected `{:?}`, found `{:?}`",
                                                            tp, fn_name, prev, act
                                                        ),
                                                        arg.value.span,
                                                    ));
                                                }
                                            } else {
                                                bound_ty = Some(act);
                                            }
                                        }
                                    }
                                }
                                // Check ordering operations used on generic type params in callee body
                                if let Some(ord_tps) = self.generic_order_tparams.get(fn_name).cloned() {
                                    for tp in ord_tps {
                                        if callee_fn.trait_bounds.iter().any(|(btp, tr)| btp == &tp && matches!(tr.as_str(), "Order" | "Compare")) {
                                            continue;
                                        }
                                        for (param, arg) in callee_fn.params.iter().zip(ordered_args.iter().copied()) {
                                            if param.ty.name == tp {
                                                let arg_simple = self.infer_simple_expr_type(&arg.value, env);
                                                if matches!(arg_simple, SimpleType::External | SimpleType::Error | SimpleType::Int | SimpleType::Float | SimpleType::Str) {
                                                    continue;
                                                }
                                                let concrete = match &arg_simple {
                                                    SimpleType::Record(r) | SimpleType::Enum(r) => Some(r.clone()),
                                                    _ => match &arg.value.kind {
                                                        ExprKind::RecordLit { name, .. } => Some(name.clone()),
                                                        ExprKind::Ident(vn) => env.var_type_names.get(vn).cloned(),
                                                        _ => None,
                                                    },
                                                };
                                                let impl_ok = concrete.as_ref().is_some_and(|rn| {
                                                    self.trait_impls.contains(&("Order".to_string(), rn.clone()))
                                                        || self.trait_impls.contains(&("Compare".to_string(), rn.clone()))
                                                });
                                                if !impl_ok {
                                                    let ty_label = concrete.unwrap_or_else(|| format!("{:?}", arg_simple));
                                                    self.diags.push(
                                                        Diagnostic::error(
                                                            "E0318",
                                                            format!(
                                                                "type `{}` does not implement trait `Order` required by comparison in generic function `{}`",
                                                                ty_label, fn_name
                                                            ),
                                                            arg.value.span,
                                                        )
                                                        .with_hint(format!("add `where {}: Order` and `impl Order for {}`", tp, ty_label)),
                                                    );
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                                for (tp, tr_name) in &callee_fn.trait_bounds {
                                    let bound_known = matches!(
                                        tr_name.as_str(),
                                        "Order" | "Compare" | "Equal" | "Hash" | "Show"
                                    ) || self.traits.contains_key(tr_name);
                                    if !bound_known {
                                        self.diags.push(Diagnostic::error(
                                            "E0318",
                                            format!("unknown trait `{}` in `where {} : {}` bound of `{}`", tr_name, tp, tr_name, fn_name),
                                            expr.span,
                                        ));
                                        continue;
                                    }
                                    for (param, arg) in callee_fn.params.iter().zip(ordered_args.iter().copied()) {
                                        let matches_tp = param.ty.name == *tp;
                                        if matches_tp {
                                            let arg_simple = self.infer_simple_expr_type(&arg.value, env);
                                            if matches!(arg_simple, SimpleType::External | SimpleType::Error) {
                                                continue;
                                            }
                                            let concrete = match &arg_simple {
                                                SimpleType::Record(r) | SimpleType::Enum(r) => Some(r.clone()),
                                                _ => match &arg.value.kind {
                                                    ExprKind::RecordLit { name, .. } => Some(name.clone()),
                                                    ExprKind::Ident(vn) => env.var_type_names.get(vn).cloned(),
                                                    _ => None,
                                                },
                                            };
                                            let is_primitive_ok = matches!(
                                                tr_name.as_str(),
                                                "Order" | "Compare" | "Equal" | "Hash" | "Show"
                                            ) && matches!(
                                                arg_simple,
                                                SimpleType::Int | SimpleType::Float | SimpleType::Str | SimpleType::Bool
                                            );
                                            let impl_ok = concrete
                                                .as_ref()
                                                .is_some_and(|rn| self.trait_impls.contains(&(tr_name.clone(), rn.clone())));
                                            if !is_primitive_ok && !impl_ok {
                                                let ty_label = concrete.unwrap_or_else(|| format!("{:?}", arg_simple));
                                                self.diags.push(
                                                    Diagnostic::error(
                                                        "E0318",
                                                        format!(
                                                            "type `{}` does not implement trait `{}` required by `where {}: {}` on `{}`",
                                                            ty_label, tr_name, tp, tr_name, fn_name
                                                        ),
                                                        arg.value.span,
                                                    )
                                                    .with_hint(format!("implement `impl {} for {} {{ ... }}`", tr_name, ty_label)),
                                                );
                                            }
                                        }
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
                        } else if matches!(
                            fn_name.as_str(),
                            "encrypt" | "aeadSeal" | "decrypt" | "aeadOpen"
                        ) {
                            if args.len() != 2 {
                                self.diags.push(Diagnostic::error(
                                    "E0307",
                                    format!("builtin `{}` expects 2 argument(s), found {}", fn_name, args.len()),
                                    expr.span,
                                ));
                            } else {
                                let key_ty = self.infer_simple_expr_type(&args[1].value, env);
                                if matches!(
                                    key_ty,
                                    SimpleType::Int | SimpleType::Float | SimpleType::Bool
                                ) {
                                    self.diags.push(Diagnostic::error(
                                        "E0308",
                                        format!(
                                            "`{}` requires a high-entropy string or 256-bit key, not a 64-bit `{:?}` scalar",
                                            fn_name, key_ty
                                        ),
                                        args[1].value.span,
                                    ));
                                }
                                if matches!(fn_name.as_str(), "encrypt" | "aeadSeal") {
                                    if let ExprKind::String(s) = &args[0].value.kind {
                                        if s.len() > 511 {
                                            self.diags.push(Diagnostic::error(
                                                "E0308",
                                                format!(
                                                    "AEAD string literal length ({} bytes) exceeds 511-byte limit",
                                                    s.len()
                                                ),
                                                args[0].value.span,
                                            ));
                                        }
                                    }
                                }
                            }
                        } else if let Some(rec) = self.records.get(fn_name).copied() {
                            if args.len() != rec.fields.len() {
                                self.diags.push(Diagnostic::error(
                                    "E0307",
                                    format!(
                                        "record `{}` expects {} positional field(s), found {}",
                                        fn_name,
                                        rec.fields.len(),
                                        args.len()
                                    ),
                                    expr.span,
                                ));
                            } else {
                                for (rf, arg) in rec.fields.iter().zip(args.iter()) {
                                    let exp = self.resolve_type(&rf.ty);
                                    let act = self.infer_simple_expr_type(&arg.value, env);
                                    if !Self::is_type_compatible(&exp, &act) {
                                        self.diags.push(Diagnostic::error(
                                            "E0308",
                                            format!(
                                                "field `{}.{}` expected `{:?}`, found `{:?}`",
                                                fn_name, rf.name, exp, act
                                            ),
                                            arg.value.span,
                                        ));
                                    }
                                    self.check_int_literal_range(&rf.ty.name, &arg.value);
                                    if !rec.is_table {
                                        self.check_field_limit_clause(fn_name, rf, &arg.value, env);
                                    }
                                }
                            }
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
                        } else if let Some(ed) = match &target.kind {
                            ExprKind::Ident(id) => self.enum_decls.get(id).copied(),
                            _ => None,
                        } {
                            if let Some(v) = ed.variants.iter().find(|v| &v.name == member) {
                                if args.len() != v.fields.len() {
                                    self.diags.push(Diagnostic::error(
                                        "E0307",
                                        format!(
                                            "enum variant `{}.{}` expects {} field(s), found {}",
                                            ed.name,
                                            member,
                                            v.fields.len(),
                                            args.len()
                                        ),
                                        expr.span,
                                    ));
                                } else {
                                    for (ft, arg) in v.fields.iter().zip(args.iter()) {
                                        let exp = self.resolve_type(ft);
                                        let act = self.infer_simple_expr_type(&arg.value, env);
                                        if !Self::is_type_compatible(&exp, &act) {
                                            self.diags.push(Diagnostic::error(
                                                "E0308",
                                                format!(
                                                    "variant `{}.{}` argument expected `{:?}`, found `{:?}`",
                                                    ed.name, member, exp, act
                                                ),
                                                arg.value.span,
                                            ));
                                        }
                                        self.check_int_literal_range(&ft.name, &arg.value);
                                    }
                                }
                            } else {
                                self.diags.push(Diagnostic::error(
                                    "E0306",
                                    format!("no variant `{}` on enum `{}`", member, ed.name),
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
                                self.check_int_literal_range(&rf.ty.name, fval);
                                if !rec.is_table {
                                    self.check_field_limit_clause(name, rf, fval, env);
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
                let target_enum = self
                    .infer_enum_from_expr(subject, env)
                    .or_else(|| self.infer_enum_from_arms(arms));
                for arm in arms {
                    let mut arm_env = env.clone();
                    let vp = arm
                        .pattern
                        .split_once('.')
                        .map(|(_, v)| v)
                        .unwrap_or(arm.pattern.as_str());
                    let variant_fields = target_enum
                        .as_deref()
                        .and_then(|en| self.enum_decls.get(en))
                        .and_then(|ed| ed.variants.iter().find(|v| v.name == vp))
                        .map(|v| &v.fields);
                    if vp != "_" {
                        if let Some(fields) = variant_fields {
                            if arm.bindings.len() != fields.len() {
                                self.diags.push(Diagnostic::error(
                                    "E0314",
                                    format!(
                                        "pattern `{}` binds {} field(s), but variant `{}` has {} field(s)",
                                        arm.pattern,
                                        arm.bindings.len(),
                                        vp,
                                        fields.len()
                                    ),
                                    arm.body.span,
                                ));
                            }
                        }
                    }
                    for (idx, b) in arm.bindings.iter().enumerate() {
                        arm_env.vars.insert(b.clone());
                        if let Some(fields) = variant_fields {
                            if let Some(fty) = fields.get(idx) {
                                arm_env.var_types.insert(b.clone(), self.resolve_type(fty));
                                arm_env.var_type_names.insert(b.clone(), fty.name.clone());
                            }
                        }
                    }
                    self.check_expr(&arm.body, &arm_env);
                    for b in &arm.bindings {
                        let _ = b;
                    }
                }
                self.check_match_exhaustiveness(subject, arms, expr.span, env);
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                self.check_expr(cond, env);
                let ct = self.infer_simple_expr_type(cond, env);
                if !Self::is_type_compatible(&SimpleType::Bool, &ct) {
                    self.diags.push(Diagnostic::error(
                        "E0308",
                        format!("`if` expression condition must be `bool`, found `{:?}`", ct),
                        cond.span,
                    ));
                }
                self.check_expr(then_expr, env);
                self.check_expr(else_expr, env);
                let tt = self.infer_simple_expr_type(then_expr, env);
                let et = self.infer_simple_expr_type(else_expr, env);
                if !Self::is_type_compatible(&tt, &et) {
                    self.diags.push(Diagnostic::error(
                        "E0308",
                        format!(
                            "incompatible branch types in `if` expression: `{:?}` vs `{:?}`",
                            tt, et
                        ),
                        expr.span,
                    ));
                }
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
            ExprKind::Block(body) => {
                let mut child = env.clone();
                self.check_block(body, &mut child);
            }
            ExprKind::Closure {
                params,
                param_types,
                body,
                ..
            } => {
                let mut child = env.clone();
                for (i, p) in params.iter().enumerate() {
                    child.vars.insert(p.clone());
                    if let Some(Some(pt)) = param_types.get(i) {
                        child.var_types.insert(p.clone(), self.resolve_type(pt));
                        child.var_type_names.insert(p.clone(), pt.name.clone());
                    }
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
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Member { target, .. } = &callee.kind {
                    if let ExprKind::Ident(enum_name) = &target.kind {
                        if self.enums.contains_key(enum_name) {
                            return Some(enum_name.clone());
                        }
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

fn int_type_bounds(ty_name: &str) -> Option<(i128, i128)> {
    match ty_name {
        "i8" => Some((i8::MIN as i128, i8::MAX as i128)),
        "i16" => Some((i16::MIN as i128, i16::MAX as i128)),
        "i32" => Some((i32::MIN as i128, i32::MAX as i128)),
        "i64" | "Int" => Some((i64::MIN as i128, i64::MAX as i128)),
        "u8" => Some((0, u8::MAX as i128)),
        "u16" | "Port" => Some((0, u16::MAX as i128)),
        "u32" => Some((0, u32::MAX as i128)),
        "u64" => Some((0, u64::MAX as i128)),
        _ => None,
    }
}

fn parse_int_literal_i128(expr: &Expr) -> Option<Result<i128, ()>> {
    match &expr.kind {
        ExprKind::Paren(inner) => parse_int_literal_i128(inner),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr: inner,
        } => match parse_int_literal_i128(inner)? {
            Ok(v) => Some(v.checked_neg().ok_or(())),
            Err(()) => Some(Err(())),
        },
        ExprKind::Int { raw, .. } => {
            let clean = raw.replace('_', "");
            let parsed = if let Some(h) = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X")) {
                i128::from_str_radix(h, 16)
            } else if let Some(b) = clean.strip_prefix("0b").or_else(|| clean.strip_prefix("0B")) {
                i128::from_str_radix(b, 2)
            } else if let Some(o) = clean.strip_prefix("0o").or_else(|| clean.strip_prefix("0O")) {
                i128::from_str_radix(o, 8)
            } else {
                clean.parse::<i128>()
            };
            Some(parsed.map_err(|_| ()))
        }
        _ => None,
    }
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

fn extract_static_string(expr: &Expr) -> Option<&str> {
    match &expr.kind {
        ExprKind::String(s) => Some(s.as_str()),
        ExprKind::Paren(inner) | ExprKind::Secret(inner) => extract_static_string(inner),
        _ => None,
    }
}

fn eval_static_limit_num(expr: &Expr, env: &LocalEnv) -> Option<f64> {
    match &expr.kind {
        ExprKind::Int { raw, unit } | ExprKind::Float { raw, unit } => {
            let v = raw.replace('_', "").parse::<f64>().ok()?;
            if let Some(u) = unit {
                if let Some((scale, offset)) = mulk_ast::si_unit_scale_offset(u) {
                    return Some(v * scale + offset);
                }
            }
            Some(v)
        }
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr: inner,
        } => eval_static_limit_num(inner, env).map(|v| -v),
        ExprKind::Paren(inner) | ExprKind::Secret(inner) => eval_static_limit_num(inner, env),
        _ => eval_static_int_env(expr, env).map(|i| i as f64),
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
