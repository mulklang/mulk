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
    /// Audited trusted `@declassifies` functions referenced during checking: `(qualified_fn, resolved_file)`.
    pub trusted_declassifiers: Vec<(String, String)>,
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
    let empty_wcets = HashMap::new();
    analyze_program_for_target_with_wcets(module, imported, target, c_symbols, &empty_wcets)
}

pub fn analyze_program_for_target_with_wcets(
    module: &Module,
    imported: &[Module],
    target: Option<&str>,
    c_symbols: &[String],
    c_wcets: &HashMap<String, u64>,
) -> (SemaResult, Option<u64>, &'static str) {
    let empty_protos = HashMap::new();
    analyze_program_for_target_with_c_info(
        module,
        imported,
        target,
        c_symbols,
        c_wcets,
        &empty_protos,
    )
}

pub fn analyze_program_for_target_with_c_info(
    module: &Module,
    imported: &[Module],
    target: Option<&str>,
    c_symbols: &[String],
    c_wcets: &HashMap<String, u64>,
    c_ret_types: &HashMap<String, Option<CProtoRetType>>,
) -> (SemaResult, Option<u64>, &'static str) {
    let mut diagnostics = Vec::new();
    check_capabilities_program(module, imported, c_symbols, &mut diagnostics);
    let trusted_declassifiers = check_secret_taint_program(module, imported, &mut diagnostics);
    ownership::check_ownership_program(module, imported, &mut diagnostics);
    checks::check_program_contracts_and_safety_with_c_protos(
        module,
        imported,
        c_symbols,
        c_ret_types,
        &mut diagnostics,
    );
    units::check_units_program(module, imported, &mut diagnostics);
    tensor::check_tensors(module, &mut diagnostics);
    let wcet_ns = realtime::check_realtime_program_with_ffi_for_target(
        module,
        imported,
        target,
        c_symbols,
        c_wcets,
        &mut diagnostics,
    );
    db::check_db_and_web_program(module, imported, &mut diagnostics);
    let target_name = realtime::WcetTarget::from_triple(target).profile().name;
    (
        SemaResult {
            diagnostics,
            trusted_declassifiers,
        },
        wcet_ns,
        target_name,
    )
}

// ============================================================================
// Pass 1: Capability Checker (`allow`) — [E0501]
// ============================================================================

const BUILTIN_CAPABILITIES: &[&str] = &[
    "canBus", "npu0", "npu1", "gpu0", "radio", "net", "fs", "files", "env", "clock", "console",
    "stdout", "stderr", "log", "print", "println", "gpio", "uart", "spi", "i2c", "socket", "db",
    "dbReadOnly", "ffi",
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

fn cap_satisfied(allowed: &HashSet<String>, req_cap: &str) -> bool {
    if allowed.contains(req_cap) {
        return true;
    }
    if let Some(root) = req_cap.split('.').next() {
        if root != req_cap && allowed.contains(root) {
            return true;
        }
    }
    allowed.contains("db") && req_cap == "dbReadOnly"
}

fn is_trusted_stdlib_module(m: &Module, std_root: Option<&std::path::Path>) -> bool {
    let is_std_path = m.path.as_ref().is_some_and(|p| {
        matches!(
            p.path.first().map(|s| s.as_str()),
            Some("std") | Some("mulk")
        )
    });
    if !is_std_path {
        return false;
    }
    match m.source_file.as_deref() {
        Some(sf) => imports::is_path_in_toolchain_std(sf, std_root),
        None => false,
    }
}

fn module_display_name(m: &Module, idx: usize) -> String {
    if let Some(p) = &m.path {
        p.path.join(".")
    } else if let Some(sf) = &m.source_file {
        sf.clone()
    } else {
        format!("<module#{}>", idx)
    }
}

#[derive(Clone)]
struct CapFnInfo<'a> {
    short_name: String,
    owner_name: String,
    params: &'a [Param],
    ret_type_name: Option<String>,
    declared_allow: HashSet<String>,
    direct_caps: HashMap<String, Span>,
    callees: Vec<(usize, Span)>,
}

struct CapProgramIndex<'a> {
    modules: Vec<&'a Module>,
    module_names: Vec<String>,
    is_stdlib: Vec<bool>,
    mod_has_c_imports: Vec<bool>,
    c_sym_set: HashSet<String>,
    known_caps_per_mod: Vec<HashSet<String>>,
    fns: Vec<CapFnInfo<'a>>,
    /// `(mod_idx, short_name)` -> list of FnIds
    by_mod_short: HashMap<(usize, String), Vec<usize>>,
    /// `(mod_idx, TypeName, method_name)` -> FnId
    by_mod_method: HashMap<(usize, String, String), usize>,
    /// `short_name` -> all FnIds globally (only used as fallback when no explicit import matches)
    by_short_global: HashMap<String, Vec<usize>>,
}

impl<'a> CapProgramIndex<'a> {
    fn resolve_callee_with_types(
        &self,
        caller_mod: usize,
        callee: &Expr,
        var_types: &HashMap<String, String>,
    ) -> Vec<usize> {
        match &callee.kind {
            ExprKind::Ident(fn_name) => {
                if let Some(ids) = self.by_mod_short.get(&(caller_mod, fn_name.clone())) {
                    return ids.clone();
                }
                let mut matched = Vec::new();
                let caller = self.modules[caller_mod];
                for imp in &caller.imports {
                    if imp.c_header.is_some() {
                        continue;
                    }
                    let imp_mod_name = imp.path.join(".");
                    let symbol_allowed = imp.symbols.is_empty() || imp.symbols.contains(fn_name);
                    if !symbol_allowed {
                        continue;
                    }
                    for (midx, mname) in self.module_names.iter().enumerate() {
                        if mname == &imp_mod_name {
                            if let Some(ids) = self.by_mod_short.get(&(midx, fn_name.clone())) {
                                matched.extend(ids.iter().copied());
                            }
                        }
                    }
                }
                if !matched.is_empty() {
                    return matched;
                }
                // Fallback for synthetic multi-module tests where `module` declarations omit explicit `import` paths
                if caller.imports.is_empty() {
                    if let Some(ids) = self.by_short_global.get(fn_name) {
                        return ids.clone();
                    }
                }
                Vec::new()
            }
            ExprKind::Member { target, member } => {
                if let ExprKind::Ident(prefix) = &target.kind {
                    let recv_type = var_types.get(prefix);
                    let mut matched = Vec::new();
                    if let Some(&id) = self.by_mod_method.get(&(caller_mod, prefix.clone(), member.clone())) {
                        matched.push(id);
                    }
                    if let Some(rty) = recv_type {
                        if let Some(&id) = self.by_mod_method.get(&(caller_mod, rty.clone(), member.clone())) {
                            if !matched.contains(&id) {
                                matched.push(id);
                            }
                        }
                    }
                    let caller = self.modules[caller_mod];
                    for imp in &caller.imports {
                        if imp.c_header.is_some() {
                            continue;
                        }
                        let imp_mod_name = imp.path.join(".");
                        let sym_ok = imp.symbols.is_empty()
                            || imp.symbols.contains(prefix)
                            || recv_type.is_some_and(|rty| imp.symbols.contains(rty))
                            || imp.symbols.contains(member);
                        for (midx, mname) in self.module_names.iter().enumerate() {
                            if mname == &imp_mod_name {
                                if sym_ok {
                                    if let Some(&id) =
                                        self.by_mod_method.get(&(midx, prefix.clone(), member.clone()))
                                    {
                                        if !matched.contains(&id) {
                                            matched.push(id);
                                        }
                                    }
                                    if let Some(rty) = recv_type {
                                        if let Some(&id) =
                                            self.by_mod_method.get(&(midx, rty.clone(), member.clone()))
                                        {
                                            if !matched.contains(&id) {
                                                matched.push(id);
                                            }
                                        }
                                    }
                                }
                                if imp.path.last().is_some_and(|l| l == prefix) {
                                    if let Some(ids) = self.by_mod_short.get(&(midx, member.clone())) {
                                        for &id in ids {
                                            if !matched.contains(&id) {
                                                matched.push(id);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    return matched;
                }
                // Dotted module path like `lib.evil.exfil`
                let mut parts = Vec::new();
                let mut cur = target.as_ref();
                loop {
                    match &cur.kind {
                        ExprKind::Member { target: inner, member: m } => {
                            parts.push(m.clone());
                            cur = inner.as_ref();
                        }
                        ExprKind::Ident(head) => {
                            parts.push(head.clone());
                            break;
                        }
                        _ => return Vec::new(),
                    }
                }
                parts.reverse();
                let target_mod = parts.join(".");
                let mut matched = Vec::new();
                for (midx, mname) in self.module_names.iter().enumerate() {
                    if mname == &target_mod {
                        if let Some(ids) = self.by_mod_short.get(&(midx, member.clone())) {
                            matched.extend(ids.iter().copied());
                        }
                    }
                }
                matched
            }
            _ => Vec::new(),
        }
    }

    fn resolve_callee(&self, caller_mod: usize, callee: &Expr) -> Vec<usize> {
        self.resolve_callee_with_types(caller_mod, callee, &HashMap::new())
    }

    fn infer_expr_type_name(
        &self,
        caller_mod: usize,
        expr: &Expr,
        var_types: &HashMap<String, String>,
    ) -> Option<String> {
        match &expr.kind {
            ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Paren(inner)
            | ExprKind::Secret(inner) => self.infer_expr_type_name(caller_mod, inner, var_types),
            ExprKind::RecordLit { name, .. } => Some(name.clone()),
            ExprKind::Ident(name) => var_types.get(name).cloned(),
            ExprKind::Call { callee, .. } => {
                let ids = self.resolve_callee_with_types(caller_mod, callee, var_types);
                ids.first().and_then(|&id| self.fns[id].ret_type_name.clone())
            }
            _ => None,
        }
    }

    fn is_direct_c_ffi_call(&self, mod_idx: usize, callee: &Expr, locals: &HashSet<String>) -> bool {
        if self.is_stdlib[mod_idx] {
            return false;
        }
        let ExprKind::Ident(fn_name) = &callee.kind else {
            return false;
        };
        if locals.contains(fn_name)
            || matches!(
                fn_name.as_str(),
                "assert"
                    | "assertEq"
                    | "some"
                    | "none"
                    | "ok"
                    | "err"
                    | "matmul"
                    | "tensorZeros"
                    | "tensorOnes"
                    | "tensorScale"
                    | "staticArena"
                    | "predict"
                    | "channel"
                    | "spawn"
                    | "await"
                    | "ctSelect"
                    | "ctSelectU64"
                    | "aeadSeal"
                    | "aeadOpen"
                    | "encrypt"
                    | "decrypt"
                    | "seal"
                    | "sealTelemetry"
                    | "sealedTagU64"
                    | "sealedHex"
                    | "hmac"
                    | "hmacSha256Hex"
                    | "wrappingAdd"
                    | "wrappingSub"
                    | "wrappingMul"
                    | "saturatingAdd"
                    | "saturatingSub"
                    | "saturatingMul"
                    | "checkedAdd"
                    | "checkedSub"
                    | "checkedMul"
                    | "sha256"
                    | "blake3"
                    | "check"
                    | "parse"
                    | "toJson"
                    | "toJsonSchema"
                    | "toOpenApiSchema"
                    | "schemaLastError"
                    | "schemaAgentHint"
                    | "checkForm"
                    | "parseForm"
                    | "checkEnv"
                    | "parseEnv"
                    | "checkWire"
                    | "fromFrames"
                    | "transform"
                    | "transformFrame"
                    | "supervisorTick"
                    | "dbAutoMigrate"
                    | "dbInsertRecord"
                    | "sql"
                    | "dbTransaction"
                    | "muidNew"
                    | "muidNewTyped"
                    | "muidNewFor"
                    | "muidNewUuidV7"
                    | "muidFrom"
                    | "muidMask"
                    | "muidUnmask"
                    | "muidIsValid"
                    | "muidTimestampMs"
                    | "muidSeedDeterministic"
                    | "step"
                    | "waitSignal"
            )
        {
            return false;
        }
        // Check if resolved to a native Mulk function in scope
        if !self.resolve_callee(mod_idx, callee).is_empty() {
            return false;
        }
        if self.c_sym_set.contains(fn_name) {
            return true;
        }
        // Fallback only when C headers were imported but c_symbols were not extracted by caller
        self.mod_has_c_imports[mod_idx]
            && self.c_sym_set.is_empty()
            && !self.known_caps_per_mod[mod_idx].contains(fn_name)
            && !self.by_short_global.contains_key(fn_name)
    }
}

fn check_capabilities_program(
    module: &Module,
    imported: &[Module],
    c_symbols: &[String],
    diags: &mut Vec<Diagnostic>,
) {
    let mut modules: Vec<&Module> = imported.iter().collect();
    modules.push(module);
    let main_idx = modules.len() - 1;

    let module_names: Vec<String> = modules
        .iter()
        .enumerate()
        .map(|(i, m)| module_display_name(m, i))
        .collect();
    let std_root = imports::find_toolchain_std_root();
    let is_stdlib: Vec<bool> = modules
        .iter()
        .map(|m| is_trusted_stdlib_module(m, std_root.as_deref()))
        .collect();
    let mod_has_c_imports: Vec<bool> = modules
        .iter()
        .map(|m| m.imports.iter().any(|imp| imp.c_header.is_some()))
        .collect();
    let known_caps_per_mod: Vec<HashSet<String>> = modules
        .iter()
        .map(|m| collect_declared_capabilities(m))
        .collect();
    let c_sym_set: HashSet<String> = c_symbols.iter().cloned().collect();

    let mut fns: Vec<CapFnInfo<'_>> = Vec::new();
    let mut by_mod_short: HashMap<(usize, String), Vec<usize>> = HashMap::new();
    let mut by_mod_method: HashMap<(usize, String, String), usize> = HashMap::new();
    let mut by_short_global: HashMap<String, Vec<usize>> = HashMap::new();

    for (midx, m) in modules.iter().enumerate() {
        for item in &m.items {
            match item {
                Item::Func(f) => {
                    let id = fns.len();
                    let declared_allow: HashSet<String> =
                        f.allow.clone().unwrap_or_default().into_iter().collect();
                    fns.push(CapFnInfo {
                        short_name: f.name.clone(),
                        owner_name: f.name.clone(),
                        params: &f.params,
                        ret_type_name: f.return_type.as_ref().map(|t| t.name.clone()),
                        declared_allow,
                        direct_caps: HashMap::new(),
                        callees: Vec::new(),
                    });
                    by_mod_short.entry((midx, f.name.clone())).or_default().push(id);
                    by_short_global.entry(f.name.clone()).or_default().push(id);
                }
                Item::Impl(im) => {
                    for method in &im.methods {
                        let id = fns.len();
                        let owner_name = format!("{}.{}", im.target.name, method.name);
                        let declared_allow: HashSet<String> =
                            method.allow.clone().unwrap_or_default().into_iter().collect();
                        fns.push(CapFnInfo {
                            short_name: owner_name.clone(),
                            owner_name,
                            params: &method.params,
                            ret_type_name: method.return_type.as_ref().map(|t| t.name.clone()),
                            declared_allow,
                            direct_caps: HashMap::new(),
                            callees: Vec::new(),
                        });
                        by_mod_method.insert((midx, im.target.name.clone(), method.name.clone()), id);
                        by_short_global.entry(method.name.clone()).or_default().push(id);
                    }
                }
                _ => {}
            }
        }
    }

    let mut idx = CapProgramIndex {
        modules,
        module_names,
        is_stdlib,
        mod_has_c_imports,
        c_sym_set,
        known_caps_per_mod,
        fns,
        by_mod_short,
        by_mod_method,
        by_short_global,
    };

    // Pass 1a: collect direct capability uses and outgoing edges for every Func / Impl method across ALL modules
    type CollectedBody = (HashMap<String, Span>, Vec<(usize, Span)>);
    let fn_count = idx.fns.len();
    let mut collected_bodies: Vec<CollectedBody> = Vec::with_capacity(fn_count);
    for (midx, m) in idx.modules.iter().enumerate() {
        for item in &m.items {
            match item {
                Item::Func(f) => {
                    let mut locals: HashSet<String> = f.params.iter().map(|p| p.name.clone()).collect();
                    let mut var_types: HashMap<String, String> =
                        f.params.iter().map(|p| (p.name.clone(), p.ty.name.clone())).collect();
                    let mut collector = CapBodyCollector {
                        idx: &idx,
                        mod_idx: midx,
                        direct_caps: HashMap::new(),
                        callees: Vec::new(),
                    };
                    collector.visit_block(&f.body, &mut locals, &mut var_types);
                    collected_bodies.push((collector.direct_caps, collector.callees));
                }
                Item::Impl(im) => {
                    for method in &im.methods {
                        let mut locals: HashSet<String> =
                            method.params.iter().map(|p| p.name.clone()).collect();
                        let mut var_types: HashMap<String, String> = method
                            .params
                            .iter()
                            .map(|p| (p.name.clone(), p.ty.name.clone()))
                            .collect();
                        let mut collector = CapBodyCollector {
                            idx: &idx,
                            mod_idx: midx,
                            direct_caps: HashMap::new(),
                            callees: Vec::new(),
                        };
                        collector.visit_block(&method.body, &mut locals, &mut var_types);
                        collected_bodies.push((collector.direct_caps, collector.callees));
                    }
                }
                _ => {}
            }
        }
    }
    debug_assert_eq!(collected_bodies.len(), fn_count);
    for (i, (direct_caps, callees)) in collected_bodies.into_iter().enumerate() {
        idx.fns[i].direct_caps = direct_caps;
        idx.fns[i].callees = callees;
    }

    // Pass 1b: transitive fixpoint over the whole-program call graph (handles chains + mutual recursion)
    // `eff_req[fn_id]` maps `cap_name -> transitive call chain (empty if direct in fn_id)`
    let mut eff_req: Vec<HashMap<String, String>> = vec![HashMap::new(); fn_count];
    for (id, info) in idx.fns.iter().enumerate() {
        for cap in &info.declared_allow {
            eff_req[id].entry(cap.clone()).or_default();
        }
        for cap in info.direct_caps.keys() {
            eff_req[id].entry(cap.clone()).or_default();
        }
    }
    loop {
        let mut changed = false;
        for u in 0..fn_count {
            let edges = idx.fns[u].callees.clone();
            for (v, _) in edges {
                let v_name = idx.fns[v].short_name.clone();
                let v_reqs: Vec<(String, String)> = eff_req[v]
                    .iter()
                    .map(|(k, chain)| (k.clone(), chain.clone()))
                    .collect();
                for (cap, v_chain) in v_reqs {
                    if let std::collections::hash_map::Entry::Vacant(e) = eff_req[u].entry(cap) {
                        let next_chain = if v_chain.is_empty() {
                            v_name.clone()
                        } else {
                            format!("{} -> {}", v_name, v_chain)
                        };
                        e.insert(next_chain);
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }

    // Pass 1c: verify EVERY callable item across imported modules AND main module against its own `allow`
    let mut fn_cursor = 0usize;
    for (midx, m) in idx.modules.iter().enumerate() {
        let file_tag = if midx != main_idx {
            m.source_file
                .clone()
                .or_else(|| m.path.as_ref().map(|p| format!("{}.mlk", p.path.join("/"))))
        } else {
            None
        };

        for item in &m.items {
            match item {
                Item::Task(t) => {
                    let allowed: HashSet<String> =
                        t.allow.clone().unwrap_or_default().into_iter().collect();
                    let mut locals: HashSet<String> = t.params.iter().map(|p| p.name.clone()).collect();
                    let mut var_types: HashMap<String, String> =
                        t.params.iter().map(|p| (p.name.clone(), p.ty.name.clone())).collect();
                    let mut checker = CapChecker {
                        idx: &idx,
                        eff_req: &eff_req,
                        mod_idx: midx,
                        file_tag: &file_tag,
                        owner_kind: "task",
                        owner_name: &t.name,
                        allowed: &allowed,
                        diags,
                    };
                    checker.visit_block(&t.body, &mut locals, &mut var_types);
                }
                Item::Func(f) => {
                    let allowed: HashSet<String> =
                        f.allow.clone().unwrap_or_default().into_iter().collect();
                    let mut locals: HashSet<String> = f.params.iter().map(|p| p.name.clone()).collect();
                    let mut var_types: HashMap<String, String> =
                        f.params.iter().map(|p| (p.name.clone(), p.ty.name.clone())).collect();
                    let mut checker = CapChecker {
                        idx: &idx,
                        eff_req: &eff_req,
                        mod_idx: midx,
                        file_tag: &file_tag,
                        owner_kind: "func",
                        owner_name: &f.name,
                        allowed: &allowed,
                        diags,
                    };
                    checker.visit_block(&f.body, &mut locals, &mut var_types);
                    fn_cursor += 1;
                }
                Item::Impl(im) => {
                    for f in &im.methods {
                        let allowed: HashSet<String> =
                            f.allow.clone().unwrap_or_default().into_iter().collect();
                        let mut locals: HashSet<String> =
                            f.params.iter().map(|p| p.name.clone()).collect();
                        let mut var_types: HashMap<String, String> =
                            f.params.iter().map(|p| (p.name.clone(), p.ty.name.clone())).collect();
                        let mut checker = CapChecker {
                            idx: &idx,
                            eff_req: &eff_req,
                            mod_idx: midx,
                            file_tag: &file_tag,
                            owner_kind: "func",
                            owner_name: &idx.fns[fn_cursor].owner_name,
                            allowed: &allowed,
                            diags,
                        };
                        checker.visit_block(&f.body, &mut locals, &mut var_types);
                        fn_cursor += 1;
                    }
                }
                Item::Test(t) => {
                    if let Some(allow_list) = &t.allow {
                        let allowed: HashSet<String> = allow_list.iter().cloned().collect();
                        let mut locals = HashSet::new();
                        let mut var_types = HashMap::new();
                        let mut checker = CapChecker {
                            idx: &idx,
                            eff_req: &eff_req,
                            mod_idx: midx,
                            file_tag: &file_tag,
                            owner_kind: "test",
                            owner_name: &t.name,
                            allowed: &allowed,
                            diags,
                        };
                        checker.visit_block(&t.body, &mut locals, &mut var_types);
                    }
                }
                Item::Record(_) | Item::Enum(_) | Item::Trait(_) => {}
                Item::Route(rt) => {
                    let allowed: HashSet<String> =
                        rt.allow.clone().unwrap_or_default().into_iter().collect();
                    let mut locals: HashSet<String> = [
                        "db", "req", "path", "query", "headers", "body", "auth", "redis", "queue",
                        "sse", "fleet", "net", "tx", "sp", "out", "row", "o", "orgRow",
                    ]
                    .into_iter()
                    .map(str::to_string)
                    .collect();
                    let mut var_types = HashMap::new();
                    let mut checker = CapChecker {
                        idx: &idx,
                        eff_req: &eff_req,
                        mod_idx: midx,
                        file_tag: &file_tag,
                        owner_kind: "route",
                        owner_name: &rt.path,
                        allowed: &allowed,
                        diags,
                    };
                    checker.visit_block(&rt.body, &mut locals, &mut var_types);
                }
            }
        }
    }
}

struct CapBodyCollector<'a> {
    idx: &'a CapProgramIndex<'a>,
    mod_idx: usize,
    direct_caps: HashMap<String, Span>,
    callees: Vec<(usize, Span)>,
}

impl<'a> CapBodyCollector<'a> {
    fn visit_block(
        &mut self,
        block: &Block,
        locals: &mut HashSet<String>,
        var_types: &mut HashMap<String, String>,
    ) {
        let mut scoped_locals = locals.clone();
        let mut scoped_types = var_types.clone();
        for stmt in &block.stmts {
            self.visit_stmt(stmt, &mut scoped_locals, &mut scoped_types);
        }
    }

    fn visit_stmt(
        &mut self,
        stmt: &Stmt,
        locals: &mut HashSet<String>,
        var_types: &mut HashMap<String, String>,
    ) {
        match stmt {
            Stmt::Let { name, ty, value, .. } => {
                self.visit_expr(value, locals, var_types);
                locals.insert(name.clone());
                if let Some(t) = ty {
                    var_types.insert(name.clone(), t.name.clone());
                } else if let Some(inferred) =
                    self.idx.infer_expr_type_name(self.mod_idx, value, var_types)
                {
                    var_types.insert(name.clone(), inferred);
                } else {
                    var_types.remove(name);
                }
            }
            Stmt::Assign { target, value, .. } | Stmt::Send { value, target, .. } => {
                self.visit_expr(target, locals, var_types);
                self.visit_expr(value, locals, var_types);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.visit_expr(v, locals, var_types);
                }
            }
            Stmt::For { var, start, end, body, .. } => {
                self.visit_expr(start, locals, var_types);
                self.visit_expr(end, locals, var_types);
                let mut loop_locals = locals.clone();
                let mut loop_types = var_types.clone();
                loop_locals.insert(var.clone());
                loop_types.remove(var);
                self.visit_block(body, &mut loop_locals, &mut loop_types);
            }
            Stmt::ForEach { var, iter, body, .. } => {
                self.visit_expr(iter, locals, var_types);
                let mut loop_locals = locals.clone();
                let mut loop_types = var_types.clone();
                loop_locals.insert(var.clone());
                loop_types.remove(var);
                self.visit_block(body, &mut loop_locals, &mut loop_types);
            }
            Stmt::While { cond, body, .. } => {
                self.visit_expr(cond, locals, var_types);
                let mut loop_locals = locals.clone();
                let mut loop_types = var_types.clone();
                self.visit_block(body, &mut loop_locals, &mut loop_types);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::If { cond, then_block, else_block, .. } => {
                self.visit_expr(cond, locals, var_types);
                self.visit_block(then_block, locals, var_types);
                if let Some(eb) = else_block {
                    self.visit_block(eb, locals, var_types);
                }
            }
            Stmt::IfLet { name, expr, then_block, else_block, .. } => {
                self.visit_expr(expr, locals, var_types);
                let mut then_locals = locals.clone();
                let mut then_types = var_types.clone();
                then_locals.insert(name.clone());
                then_types.remove(name);
                self.visit_block(then_block, &mut then_locals, &mut then_types);
                if let Some(eb) = else_block {
                    self.visit_block(eb, locals, var_types);
                }
            }
            Stmt::Structured { deadline, body, .. } => {
                if let Some(d) = deadline {
                    self.visit_expr(d, locals, var_types);
                }
                self.visit_block(body, locals, var_types);
            }
            Stmt::Block(b) | Stmt::Cleanup { body: b, .. } => self.visit_block(b, locals, var_types),
            Stmt::Expr { expr, .. } => self.visit_expr(expr, locals, var_types),
        }
    }

    fn visit_expr(
        &mut self,
        expr: &Expr,
        locals: &HashSet<String>,
        var_types: &HashMap<String, String>,
    ) {
        match &expr.kind {
            ExprKind::Ident(name) => {
                if !locals.contains(name) && self.idx.known_caps_per_mod[self.mod_idx].contains(name) {
                    self.direct_caps.entry(name.clone()).or_insert(expr.span);
                }
            }
            ExprKind::List(items) => {
                for it in items {
                    self.visit_expr(it, locals, var_types);
                }
            }
            ExprKind::RecordLit { fields, .. } => {
                for (_, v) in fields {
                    self.visit_expr(v, locals, var_types);
                }
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner)
            | ExprKind::Member { target: inner, .. }
            | ExprKind::OptionalChain { target: inner, .. } => self.visit_expr(inner, locals, var_types),
            ExprKind::Binary { left, right, .. }
            | ExprKind::Index { target: left, index: right }
            | ExprKind::Latest { expr: left, fallback: right }
            | ExprKind::Coalesce { opt: left, fallback: right }
            | ExprKind::OrFail { expr: left, err: right } => {
                self.visit_expr(left, locals, var_types);
                self.visit_expr(right, locals, var_types);
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                self.visit_expr(cond, locals, var_types);
                self.visit_expr(then_expr, locals, var_types);
                self.visit_expr(else_expr, locals, var_types);
            }
            ExprKind::Call { callee, args } => {
                if self.idx.is_direct_c_ffi_call(self.mod_idx, callee, locals) {
                    self.direct_caps.entry("ffi".to_string()).or_insert(callee.span);
                }
                let resolved = self.idx.resolve_callee_with_types(self.mod_idx, callee, var_types);
                for cid in &resolved {
                    self.callees.push((*cid, callee.span));
                }
                if resolved.is_empty() {
                    self.visit_expr(callee, locals, var_types);
                }
                for arg in args {
                    self.visit_expr(&arg.value, locals, var_types);
                }
            }
            ExprKind::Match { subject, arms } => {
                self.visit_expr(subject, locals, var_types);
                for arm in arms {
                    let mut arm_locals = locals.clone();
                    let mut arm_types = var_types.clone();
                    for b in &arm.bindings {
                        arm_locals.insert(b.clone());
                        arm_types.remove(b);
                    }
                    self.visit_expr(&arm.body, &arm_locals, &arm_types);
                }
            }
            ExprKind::Closure { params, body, .. } => {
                let mut closure_locals = locals.clone();
                let mut closure_types = var_types.clone();
                for p in params {
                    closure_locals.insert(p.clone());
                    closure_types.remove(p);
                }
                self.visit_block(body, &mut closure_locals, &mut closure_types);
            }
            ExprKind::Block(body) => {
                let mut blk_locals = locals.clone();
                let mut blk_types = var_types.clone();
                self.visit_block(body, &mut blk_locals, &mut blk_types);
            }
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::Bool(_)
            | ExprKind::String(_)
            | ExprKind::LeadingDot(_) => {}
        }
    }
}

struct CapChecker<'a> {
    idx: &'a CapProgramIndex<'a>,
    eff_req: &'a [HashMap<String, String>],
    mod_idx: usize,
    file_tag: &'a Option<String>,
    owner_kind: &'a str,
    owner_name: &'a str,
    allowed: &'a HashSet<String>,
    diags: &'a mut Vec<Diagnostic>,
}

impl<'a> CapChecker<'a> {
    fn push_diag(&mut self, mut d: Diagnostic) {
        if let Some(f) = self.file_tag {
            if d.file.is_none() {
                d = d.with_file(f.clone());
            }
        }
        self.diags.push(d);
    }

    fn visit_block(
        &mut self,
        block: &Block,
        locals: &mut HashSet<String>,
        var_types: &mut HashMap<String, String>,
    ) {
        let mut scoped_locals = locals.clone();
        let mut scoped_types = var_types.clone();
        for stmt in &block.stmts {
            self.visit_stmt(stmt, &mut scoped_locals, &mut scoped_types);
        }
    }

    fn visit_stmt(
        &mut self,
        stmt: &Stmt,
        locals: &mut HashSet<String>,
        var_types: &mut HashMap<String, String>,
    ) {
        match stmt {
            Stmt::Let { name, ty, value, .. } => {
                self.visit_expr(value, locals, var_types);
                locals.insert(name.clone());
                if let Some(t) = ty {
                    var_types.insert(name.clone(), t.name.clone());
                } else if let Some(inferred) =
                    self.idx.infer_expr_type_name(self.mod_idx, value, var_types)
                {
                    var_types.insert(name.clone(), inferred);
                } else {
                    var_types.remove(name);
                }
            }
            Stmt::Assign { target, value, .. } => {
                self.visit_expr(target, locals, var_types);
                self.visit_expr(value, locals, var_types);
            }
            Stmt::Send { value, target, .. } => {
                self.visit_expr(value, locals, var_types);
                self.visit_expr(target, locals, var_types);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.visit_expr(v, locals, var_types);
                }
            }
            Stmt::For { var, start, end, body, .. } => {
                self.visit_expr(start, locals, var_types);
                self.visit_expr(end, locals, var_types);
                let mut loop_locals = locals.clone();
                let mut loop_types = var_types.clone();
                loop_locals.insert(var.clone());
                loop_types.remove(var);
                self.visit_block(body, &mut loop_locals, &mut loop_types);
            }
            Stmt::ForEach { var, iter, body, .. } => {
                self.visit_expr(iter, locals, var_types);
                let mut loop_locals = locals.clone();
                let mut loop_types = var_types.clone();
                loop_locals.insert(var.clone());
                loop_types.remove(var);
                self.visit_block(body, &mut loop_locals, &mut loop_types);
            }
            Stmt::While { cond, body, .. } => {
                self.visit_expr(cond, locals, var_types);
                let mut loop_locals = locals.clone();
                let mut loop_types = var_types.clone();
                self.visit_block(body, &mut loop_locals, &mut loop_types);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::If { cond, then_block, else_block, .. } => {
                self.visit_expr(cond, locals, var_types);
                self.visit_block(then_block, locals, var_types);
                if let Some(eb) = else_block {
                    self.visit_block(eb, locals, var_types);
                }
            }
            Stmt::IfLet { name, expr, then_block, else_block, .. } => {
                self.visit_expr(expr, locals, var_types);
                let mut then_locals = locals.clone();
                let mut then_types = var_types.clone();
                then_locals.insert(name.clone());
                then_types.remove(name);
                self.visit_block(then_block, &mut then_locals, &mut then_types);
                if let Some(eb) = else_block {
                    self.visit_block(eb, locals, var_types);
                }
            }
            Stmt::Structured { deadline, body, .. } => {
                if let Some(d) = deadline {
                    self.visit_expr(d, locals, var_types);
                }
                self.visit_block(body, locals, var_types);
            }
            Stmt::Block(b) | Stmt::Cleanup { body: b, .. } => {
                self.visit_block(b, locals, var_types);
            }
            Stmt::Expr { expr, .. } => {
                self.visit_expr(expr, locals, var_types);
            }
        }
    }

    fn visit_expr(
        &mut self,
        expr: &Expr,
        locals: &HashSet<String>,
        var_types: &HashMap<String, String>,
    ) {
        match &expr.kind {
            ExprKind::Ident(name) => {
                if !locals.contains(name)
                    && self.idx.known_caps_per_mod[self.mod_idx].contains(name)
                    && !cap_satisfied(self.allowed, name)
                {
                    self.report_missing_cap(name, expr.span);
                }
            }
            ExprKind::List(items) => {
                for it in items {
                    self.visit_expr(it, locals, var_types);
                }
            }
            ExprKind::RecordLit { fields, .. } => {
                for (_, v) in fields {
                    self.visit_expr(v, locals, var_types);
                }
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner) => {
                self.visit_expr(inner, locals, var_types);
            }
            ExprKind::Binary { left, right, .. } => {
                self.visit_expr(left, locals, var_types);
                self.visit_expr(right, locals, var_types);
            }
            ExprKind::Member { target, .. }
            | ExprKind::OptionalChain { target, .. } => {
                self.visit_expr(target, locals, var_types);
            }
            ExprKind::Index { target, index } => {
                self.visit_expr(target, locals, var_types);
                self.visit_expr(index, locals, var_types);
            }
            ExprKind::Call { callee, args } => {
                if self.idx.is_direct_c_ffi_call(self.mod_idx, callee, locals)
                    && !cap_satisfied(self.allowed, "ffi")
                {
                    let c_name = extract_callee_name(callee).unwrap_or_else(|| "c_ffi".to_string());
                    self.push_diag(
                        Diagnostic::error(
                            "E0501",
                            format!(
                                "{} `{}` calls C FFI symbol `{}` without declaring capability `ffi`",
                                self.owner_kind, self.owner_name, c_name
                            ),
                            callee.span,
                        )
                        .with_hint(format!(
                            "add `ffi` to `allow: [...]` on `{}` or wrap in a `std` module",
                            self.owner_name
                        )),
                    );
                }
                let resolved = self.idx.resolve_callee_with_types(self.mod_idx, callee, var_types);
                for cid in &resolved {
                    let callee_name = self.idx.fns[*cid].short_name.clone();
                    let fn_params = self.idx.fns[*cid].params;
                    let mut reqs: Vec<(&String, &String)> = self.eff_req[*cid].iter().collect();
                    reqs.sort_by(|a, b| a.0.cmp(b.0));
                    for (cap, chain) in reqs {
                        if !cap_satisfied(self.allowed, cap) {
                            let chain_note = if chain.is_empty() {
                                String::new()
                            } else {
                                format!(" transitively via `{} -> {}`", callee_name, chain)
                            };
                            self.push_diag(
                                Diagnostic::error(
                                    "E0501",
                                    format!(
                                        "{} `{}` calls `{}` which{} requires undeclared capability `{}`",
                                        self.owner_kind, self.owner_name, callee_name, chain_note, cap
                                    ),
                                    callee.span,
                                )
                                .with_hint(format!("add `{}` to `allow: [...]` on `{}`", cap, self.owner_name)),
                            );
                        }
                    }
                    // Verify closure arguments passed to `fn(...)` parameters do not smuggle disallowed capabilities
                    for (param, arg) in fn_params.iter().zip(args.iter()) {
                        if param.ty.name == "Fn" {
                            if let ExprKind::Closure { params: cparams, body, .. } = &arg.value.kind {
                                let mut clos_locals = locals.clone();
                                let mut clos_types = var_types.clone();
                                for cp in cparams {
                                    clos_locals.insert(cp.clone());
                                    clos_types.remove(cp);
                                }
                                let mut collector = CapBodyCollector {
                                    idx: self.idx,
                                    mod_idx: self.mod_idx,
                                    direct_caps: HashMap::new(),
                                    callees: Vec::new(),
                                };
                                collector.visit_block(body, &mut clos_locals, &mut clos_types);
                                let mut needed: HashSet<String> =
                                    collector.direct_caps.keys().cloned().collect();
                                for (sub_cid, _) in collector.callees {
                                    needed.extend(self.eff_req[sub_cid].keys().cloned());
                                }
                                let mut sorted_caps: Vec<String> = needed.into_iter().collect();
                                sorted_caps.sort();
                                for cap in sorted_caps {
                                    self.push_diag(
                                        Diagnostic::error(
                                            "E0501",
                                            format!(
                                                "closure passed to `{}` parameter `{}` requires capability `{}`, which `fn(...)` (`allow: []`) does not permit",
                                                callee_name, param.name, cap
                                            ),
                                            arg.value.span,
                                        )
                                        .with_hint("remove the capability-using call from the closure or restrict it to pure operations"),
                                    );
                                }
                            }
                        }
                    }
                }
                if resolved.is_empty() {
                    self.visit_expr(callee, locals, var_types);
                }
                for arg in args {
                    self.visit_expr(&arg.value, locals, var_types);
                }
            }
            ExprKind::Latest { expr: primary, fallback }
            | ExprKind::Coalesce { opt: primary, fallback }
            | ExprKind::OrFail { expr: primary, err: fallback } => {
                self.visit_expr(primary, locals, var_types);
                self.visit_expr(fallback, locals, var_types);
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                self.visit_expr(cond, locals, var_types);
                self.visit_expr(then_expr, locals, var_types);
                self.visit_expr(else_expr, locals, var_types);
            }
            ExprKind::Match { subject, arms } => {
                self.visit_expr(subject, locals, var_types);
                for arm in arms {
                    let mut arm_locals = locals.clone();
                    let mut arm_types = var_types.clone();
                    for b in &arm.bindings {
                        arm_locals.insert(b.clone());
                        arm_types.remove(b);
                    }
                    self.visit_expr(&arm.body, &arm_locals, &arm_types);
                }
            }
            ExprKind::Closure { params, body, .. } => {
                let mut closure_locals = locals.clone();
                let mut closure_types = var_types.clone();
                for p in params {
                    closure_locals.insert(p.clone());
                    closure_types.remove(p);
                }
                self.visit_block(body, &mut closure_locals, &mut closure_types);
            }
            ExprKind::Block(body) => {
                let mut blk_locals = locals.clone();
                let mut blk_types = var_types.clone();
                self.visit_block(body, &mut blk_locals, &mut blk_types);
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
        self.push_diag(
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

fn is_trusted_declassify_module(m: &Module, std_root: Option<&std::path::Path>) -> bool {
    if !is_trusted_stdlib_module(m, std_root) {
        return false;
    }
    let Some(p) = &m.path else {
        return false;
    };
    let joined = p.path.join(".");
    joined == "std.crypto" || joined.starts_with("std.crypto.") || joined == "std.id"
}

#[derive(Clone, Default)]
struct SecretState {
    vars: HashSet<String>,
    fields: HashSet<(String, String)>,
    recs_with_secret: HashSet<String>,
    var_types: HashMap<String, String>,
}

impl SecretState {
    fn clear_var(&mut self, name: &str) {
        self.vars.remove(name);
        self.recs_with_secret.remove(name);
        self.var_types.remove(name);
        self.fields.retain(|(v, _)| v != name);
    }

    fn merge_outer_from(&mut self, child: &SecretState, outer_vars: &HashSet<String>) {
        for v in outer_vars {
            if child.vars.contains(v) {
                self.vars.insert(v.clone());
            }
            if child.recs_with_secret.contains(v) {
                self.recs_with_secret.insert(v.clone());
            }
            if let Some(rt) = child.var_types.get(v) {
                self.var_types.insert(v.clone(), rt.clone());
            }
        }
        for (v, f) in &child.fields {
            if outer_vars.contains(v) {
                self.fields.insert((v.clone(), f.clone()));
            }
        }
    }

    fn outer_snapshot(&self) -> HashSet<String> {
        let mut out: HashSet<String> = self.vars.iter().cloned().collect();
        out.extend(self.recs_with_secret.iter().cloned());
        out.extend(self.var_types.keys().cloned());
        for (v, _) in &self.fields {
            out.insert(v.clone());
        }
        out
    }
}

struct SecretProgramContext<'a> {
    modules: Vec<&'a Module>,
    module_names: Vec<String>,
    /// Functions validated with `@declassifies` inside trusted `std.crypto*` / `std.id`: key = (mod_idx, fn_name)
    trusted_declassifiers: HashSet<(usize, String)>,
    /// Functions defined in user/program modules by short name (preventing shadowing of built-in primitives)
    defined_fn_fqns: HashMap<(usize, String), usize>,
    by_mod_short: HashMap<(usize, String), usize>,
    known_records: HashSet<String>,
    rec_secret_fields: HashMap<String, HashSet<String>>,
    rec_field_types: HashMap<(String, String), String>,
    fn_return_types: HashMap<(usize, String), String>,
    fn_decls: HashMap<(usize, String), &'a FuncDecl>,
    impl_method_secret_return: HashSet<(String, String)>,
    /// Functions whose return value is verified free of un-declassified secrets along every return path
    clean_return_funcs: HashSet<(usize, String)>,
}

impl<'a> SecretProgramContext<'a> {
    fn record_has_any_secret(&self, rec_name: &str, visited: &mut HashSet<String>) -> bool {
        if !visited.insert(rec_name.to_string()) {
            return false;
        }
        if self
            .rec_secret_fields
            .get(rec_name)
            .is_some_and(|fs| !fs.is_empty())
        {
            return true;
        }
        for ((r, _), fty) in &self.rec_field_types {
            if r == rec_name && self.known_records.contains(fty) && self.record_has_any_secret(fty, visited) {
                return true;
            }
        }
        false
    }
    fn resolve_func(&self, caller_mod: usize, callee: &Expr) -> Option<(usize, String)> {
        match &callee.kind {
            ExprKind::Ident(fn_name) => {
                if self.by_mod_short.contains_key(&(caller_mod, fn_name.clone())) {
                    return Some((caller_mod, fn_name.clone()));
                }
                let caller = self.modules[caller_mod];
                for imp in &caller.imports {
                    if imp.c_header.is_some() {
                        continue;
                    }
                    let imp_mod_name = imp.path.join(".");
                    let sym_ok = imp.symbols.is_empty() || imp.symbols.contains(fn_name);
                    if !sym_ok {
                        continue;
                    }
                    for (midx, mname) in self.module_names.iter().enumerate() {
                        if mname == &imp_mod_name && self.by_mod_short.contains_key(&(midx, fn_name.clone())) {
                            return Some((midx, fn_name.clone()));
                        }
                    }
                }
                None
            }
            ExprKind::Member { target, member } => {
                if let ExprKind::Ident(prefix) = &target.kind {
                    let caller = self.modules[caller_mod];
                    for imp in &caller.imports {
                        if imp.c_header.is_some() {
                            continue;
                        }
                        let imp_mod_name = imp.path.join(".");
                        if imp.path.last().is_some_and(|l| l == prefix) {
                            for (midx, mname) in self.module_names.iter().enumerate() {
                                if mname == &imp_mod_name
                                    && self.by_mod_short.contains_key(&(midx, member.clone()))
                                {
                                    return Some((midx, member.clone()));
                                }
                            }
                        }
                    }
                }
                None
            }
            _ => None,
        }
    }
}

fn seed_secret_params(
    params: &[Param],
    ctx: &SecretProgramContext<'_>,
    declared_vars: &mut HashSet<String>,
    st: &mut SecretState,
) {
    for p in params {
        declared_vars.insert(p.name.clone());
        if ctx.known_records.contains(&p.ty.name) {
            st.var_types.insert(p.name.clone(), p.ty.name.clone());
            if ctx.record_has_any_secret(&p.ty.name, &mut HashSet::new()) {
                st.recs_with_secret.insert(p.name.clone());
            }
            if let Some(fs) = ctx.rec_secret_fields.get(&p.ty.name) {
                for f in fs {
                    st.fields.insert((p.name.clone(), f.clone()));
                }
            }
        }
        if p.is_secret {
            st.vars.insert(p.name.clone());
        }
    }
}

fn check_secret_taint_program(
    module: &Module,
    imported: &[Module],
    diags: &mut Vec<Diagnostic>,
) -> Vec<(String, String)> {
    let std_root = imports::find_toolchain_std_root();
    let mut secret_table_cols: HashSet<String> = HashSet::new();
    let mut modules: Vec<&Module> = imported.iter().collect();
    modules.push(module);
    let main_idx = modules.len() - 1;

    let module_names: Vec<String> = modules
        .iter()
        .enumerate()
        .map(|(i, m)| module_display_name(m, i))
        .collect();

    let mut trusted_declassifiers: HashSet<(usize, String)> = HashSet::new();
    let mut trusted_declassifier_sources: Vec<(String, String)> = Vec::new();
    let mut defined_fn_fqns: HashMap<(usize, String), usize> = HashMap::new();
    let mut by_mod_short: HashMap<(usize, String), usize> = HashMap::new();
    let mut known_records: HashSet<String> = HashSet::new();
    let mut rec_secret_fields: HashMap<String, HashSet<String>> = HashMap::new();
    let mut rec_field_types: HashMap<(String, String), String> = HashMap::new();
    let mut fn_return_types: HashMap<(usize, String), String> = HashMap::new();
    let mut fn_decls: HashMap<(usize, String), &FuncDecl> = HashMap::new();

    for (midx, m) in modules.iter().enumerate() {
        let is_crypto_std = is_trusted_declassify_module(m, std_root.as_deref());
        let file_tag = if midx != main_idx {
            m.source_file
                .clone()
                .or_else(|| m.path.as_ref().map(|p| format!("{}.mlk", p.path.join("/"))))
        } else {
            None
        };
        if let Some(p) = &m.path {
            let is_reserved_ns = matches!(
                p.path.first().map(|s| s.as_str()),
                Some("std") | Some("mulk")
            );
            if is_reserved_ns && !is_trusted_stdlib_module(m, std_root.as_deref()) {
                let mut d = Diagnostic::error(
                    "E0510",
                    format!(
                        "module namespace `{}` is reserved for the Mulk toolchain standard library",
                        p.path.join(".")
                    ),
                    p.span,
                )
                .with_hint("only modules resolved from the toolchain `std/` root may declare `std.*` or `mulk.*`");
                if let Some(ref ft) = file_tag {
                    d = d.with_file(ft.clone());
                }
                diags.push(d);
            }
        }
        for item in &m.items {
            match item {
                Item::Record(r) => {
                    known_records.insert(r.name.clone());
                    let entry = rec_secret_fields.entry(r.name.clone()).or_default();
                    for fl in &r.fields {
                        rec_field_types.insert((r.name.clone(), fl.name.clone()), fl.ty.name.clone());
                        if fl.is_secret || fl.annotations.iter().any(|a| a.starts_with("@encrypted")) {
                            entry.insert(fl.name.clone());
                            if r.is_table {
                                secret_table_cols.insert(fl.name.clone());
                            }
                        }
                    }
                }
                Item::Func(f) => {
                    by_mod_short.insert((midx, f.name.clone()), midx);
                    defined_fn_fqns.insert((midx, f.name.clone()), midx);
                    fn_decls.insert((midx, f.name.clone()), f);
                    if let Some(rt) = &f.return_type {
                        fn_return_types.insert((midx, f.name.clone()), rt.name.clone());
                    }
                    if f.declassifies {
                        if is_crypto_std {
                            trusted_declassifiers.insert((midx, f.name.clone()));
                            let src = m
                                .source_file
                                .clone()
                                .unwrap_or_else(|| "<unknown>".to_string());
                            trusted_declassifier_sources.push((
                                format!("{}.{}", module_names[midx], f.name),
                                src,
                            ));
                        } else {
                            let mut d = Diagnostic::error(
                                "E0510",
                                format!(
                                    "`@declassifies` on `{}` is restricted to modules resolved from the toolchain `std/crypto` or `std/id` root",
                                    f.name
                                ),
                                f.span,
                            )
                            .with_hint("use explicit `declassify(expr, \"reason\")` for audited declassification in user code");
                            if let Some(ref ft) = file_tag {
                                d = d.with_file(ft.clone());
                            }
                            diags.push(d);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let mut ctx = SecretProgramContext {
        modules: modules.clone(),
        module_names,
        trusted_declassifiers,
        defined_fn_fqns,
        by_mod_short,
        known_records,
        rec_secret_fields,
        rec_field_types,
        fn_return_types,
        fn_decls,
        impl_method_secret_return: HashSet::new(),
        clean_return_funcs: HashSet::new(),
    };

    let mut impl_secret_returns = HashSet::new();
    for (midx, m) in modules.iter().enumerate() {
        let is_crypto_std = is_trusted_declassify_module(m, std_root.as_deref());
        for item in &m.items {
            if let Item::Impl(im) = item {
                for f in &im.methods {
                    let mut st = SecretState::default();
                    let mut declared_vars = HashSet::new();
                    seed_secret_params(&f.params, &ctx, &mut declared_vars, &mut st);
                    let mut scratch_diags = Vec::new();
                    let mut checked_calls = HashSet::new();
                    let mut checked_rets = HashMap::new();
                    let mut checker = SecretChecker {
                        ctx: &ctx,
                        mod_idx: midx,
                        file_tag: &None,
                        in_trusted_crypto: is_crypto_std,
                        diags: &mut scratch_diags,
                        secret_table_cols: &secret_table_cols,
                        declared_vars,
                        returns_secret: false,
                        forbid_secret_return: false,
                        checked_taint_calls: &mut checked_calls,
                        taint_call_returns: &mut checked_rets,
                    };
                    checker.visit_block(&f.body, &mut st);
                    if checker.returns_secret {
                        impl_secret_returns.insert((im.target.name.clone(), f.name.clone()));
                    }
                }
            }
        }
    }
    ctx.impl_method_secret_return = impl_secret_returns;

    for _pass in 0..3 {
        let mut discovered_clean = HashSet::new();
        for (midx, m) in modules.iter().enumerate() {
            let is_crypto_std = is_trusted_declassify_module(m, std_root.as_deref());
            for item in &m.items {
                if let Item::Func(f) = item {
                    let returns_secret_record = f.return_type.as_ref().is_some_and(|rt| {
                        ctx.known_records.contains(&rt.name)
                            && ctx.record_has_any_secret(&rt.name, &mut HashSet::new())
                    });
                    if returns_secret_record || f.return_type.as_ref().is_some_and(|rt| rt.name == "Sealed") {
                        continue;
                    }
                    let mut st = SecretState::default();
                    let mut declared_vars = HashSet::new();
                    seed_secret_params(&f.params, &ctx, &mut declared_vars, &mut st);
                    for p in &f.params {
                        st.vars.insert(p.name.clone());
                    }
                    let mut scratch_diags = Vec::new();
                    let mut checked_calls = HashSet::new();
                    let mut checked_rets = HashMap::new();
                    let mut checker = SecretChecker {
                        ctx: &ctx,
                        mod_idx: midx,
                        file_tag: &None,
                        in_trusted_crypto: is_crypto_std,
                        diags: &mut scratch_diags,
                        secret_table_cols: &secret_table_cols,
                        declared_vars,
                        returns_secret: false,
                        forbid_secret_return: false,
                        checked_taint_calls: &mut checked_calls,
                        taint_call_returns: &mut checked_rets,
                    };
                    checker.visit_block(&f.body, &mut st);
                    if !checker.returns_secret {
                        discovered_clean.insert((midx, f.name.clone()));
                    }
                }
            }
        }
        ctx.clean_return_funcs = discovered_clean;
    }

    let mut shared_taint_calls: HashSet<(usize, String, u64)> = HashSet::new();
    let mut shared_taint_rets: HashMap<(usize, String, u64), bool> = HashMap::new();
    for (midx, m) in modules.iter().enumerate() {
        let file_tag = if midx != main_idx {
            m.source_file
                .clone()
                .or_else(|| m.path.as_ref().map(|p| format!("{}.mlk", p.path.join("/"))))
        } else {
            None
        };
        let is_crypto_std = is_trusted_declassify_module(m, std_root.as_deref());
        for item in &m.items {
            match item {
                Item::Task(t) => {
                    let mut st = SecretState::default();
                    let mut declared_vars = HashSet::new();
                    seed_secret_params(&t.params, &ctx, &mut declared_vars, &mut st);
                    let mut checker = SecretChecker {
                        ctx: &ctx,
                        mod_idx: midx,
                        file_tag: &file_tag,
                        in_trusted_crypto: is_crypto_std,
                        diags,
                        secret_table_cols: &secret_table_cols,
                        declared_vars,
                        returns_secret: false,
                        forbid_secret_return: false,
                        checked_taint_calls: &mut shared_taint_calls,
                        taint_call_returns: &mut shared_taint_rets,
                    };
                    checker.visit_block(&t.body, &mut st);
                }
                Item::Func(f) => {
                    let mut st = SecretState::default();
                    let mut declared_vars = HashSet::new();
                    seed_secret_params(&f.params, &ctx, &mut declared_vars, &mut st);
                    let forbid_ret = !is_crypto_std && !func_allows_secret_return(f, &ctx);
                    let mut checker = SecretChecker {
                        ctx: &ctx,
                        mod_idx: midx,
                        file_tag: &file_tag,
                        in_trusted_crypto: is_crypto_std,
                        diags,
                        secret_table_cols: &secret_table_cols,
                        declared_vars,
                        returns_secret: false,
                        forbid_secret_return: forbid_ret,
                        checked_taint_calls: &mut shared_taint_calls,
                        taint_call_returns: &mut shared_taint_rets,
                    };
                    checker.visit_block(&f.body, &mut st);
                }
                Item::Impl(im) => {
                    for f in &im.methods {
                        let mut st = SecretState::default();
                        let mut declared_vars = HashSet::new();
                        seed_secret_params(&f.params, &ctx, &mut declared_vars, &mut st);
                        let forbid_ret = !is_crypto_std && !func_allows_secret_return(f, &ctx);
                        let mut checker = SecretChecker {
                            ctx: &ctx,
                            mod_idx: midx,
                            file_tag: &file_tag,
                            in_trusted_crypto: is_crypto_std,
                            diags,
                            secret_table_cols: &secret_table_cols,
                            declared_vars,
                            returns_secret: false,
                            forbid_secret_return: forbid_ret,
                            checked_taint_calls: &mut shared_taint_calls,
                            taint_call_returns: &mut shared_taint_rets,
                        };
                        checker.visit_block(&f.body, &mut st);
                    }
                }
                Item::Test(t) => {
                    let mut st = SecretState::default();
                    let mut checker = SecretChecker {
                        ctx: &ctx,
                        mod_idx: midx,
                        file_tag: &file_tag,
                        in_trusted_crypto: is_crypto_std,
                        diags,
                        secret_table_cols: &secret_table_cols,
                        declared_vars: HashSet::new(),
                        returns_secret: false,
                        forbid_secret_return: false,
                        checked_taint_calls: &mut shared_taint_calls,
                        taint_call_returns: &mut shared_taint_rets,
                    };
                    checker.visit_block(&t.body, &mut st);
                }
                Item::Record(_) | Item::Enum(_) | Item::Trait(_) => {}
                Item::Route(rt) => {
                    let mut st = SecretState::default();
                    let mut checker = SecretChecker {
                        ctx: &ctx,
                        mod_idx: midx,
                        file_tag: &file_tag,
                        in_trusted_crypto: is_crypto_std,
                        diags,
                        secret_table_cols: &secret_table_cols,
                        declared_vars: HashSet::new(),
                        returns_secret: false,
                        forbid_secret_return: false,
                        checked_taint_calls: &mut shared_taint_calls,
                        taint_call_returns: &mut shared_taint_rets,
                    };
                    checker.visit_block(&rt.body, &mut st);
                }
            }
        }
    }
    trusted_declassifier_sources
}

fn func_allows_secret_return(f: &FuncDecl, ctx: &SecretProgramContext<'_>) -> bool {
    if f.params.iter().any(|p| p.is_secret) {
        return true;
    }
    f.return_type.as_ref().is_some_and(|rt| {
        rt.name == "Sealed"
            || (ctx.known_records.contains(&rt.name)
                && ctx.record_has_any_secret(&rt.name, &mut HashSet::new()))
    })
}

struct SecretChecker<'a> {
    ctx: &'a SecretProgramContext<'a>,
    mod_idx: usize,
    file_tag: &'a Option<String>,
    in_trusted_crypto: bool,
    diags: &'a mut Vec<Diagnostic>,
    secret_table_cols: &'a HashSet<String>,
    declared_vars: HashSet<String>,
    returns_secret: bool,
    forbid_secret_return: bool,
    checked_taint_calls: &'a mut HashSet<(usize, String, u64)>,
    taint_call_returns: &'a mut HashMap<(usize, String, u64), bool>,
}

impl<'a> SecretChecker<'a> {
    fn push_diag(&mut self, mut d: Diagnostic) {
        if let Some(f) = self.file_tag {
            if d.file.is_none() {
                d = d.with_file(f.clone());
            }
        }
        self.diags.push(d);
    }

    fn visit_block(&mut self, block: &Block, st: &mut SecretState) {
        let saved_declared = self.declared_vars.clone();
        let mut child_st = st.clone();
        for stmt in &block.stmts {
            self.visit_stmt(stmt, &mut child_st);
        }
        let outer = saved_declared.union(&st.outer_snapshot()).cloned().collect();
        st.merge_outer_from(&child_st, &outer);
        self.declared_vars = saved_declared;
    }

    fn visit_stmt(&mut self, stmt: &Stmt, st: &mut SecretState) {
        match stmt {
            Stmt::Let {
                is_secret,
                name,
                ty,
                value,
                ..
            } => {
                self.declared_vars.insert(name.clone());
                st.clear_var(name);
                let rec_ty = ty
                    .as_ref()
                    .map(|t| t.name.clone())
                    .filter(|n| self.ctx.known_records.contains(n))
                    .or_else(|| self.infer_record_type(value, st));
                if let ExprKind::RecordLit { name: rlit_name, fields } = &value.kind {
                    let mut any_secret_field = false;
                    for (fname, fval) in fields {
                        if self.eval_expr_taint(fval, st)
                            || self.ctx.rec_secret_fields.get(rlit_name).is_some_and(|fs| fs.contains(fname))
                        {
                            st.fields.insert((name.clone(), fname.clone()));
                            any_secret_field = true;
                        }
                    }
                    if let Some(ref rt) = rec_ty {
                        st.var_types.insert(name.clone(), rt.clone());
                        if let Some(fs) = self.ctx.rec_secret_fields.get(rt) {
                            for f in fs {
                                st.fields.insert((name.clone(), f.clone()));
                                any_secret_field = true;
                            }
                        }
                        if self.ctx.record_has_any_secret(rt, &mut HashSet::new()) {
                            any_secret_field = true;
                        }
                    }
                    if *is_secret {
                        st.vars.insert(name.clone());
                    } else if any_secret_field {
                        st.recs_with_secret.insert(name.clone());
                    }
                } else if let ExprKind::Ident(src) = &value.kind {
                    let val_tainted = self.eval_expr_taint(value, st);
                    let src_fields: Vec<String> = st
                        .fields
                        .iter()
                        .filter(|(v, _)| v == src)
                        .map(|(_, f)| f.clone())
                        .collect();
                    let has_src_fields = !src_fields.is_empty() || st.recs_with_secret.contains(src);
                    if let Some(rt) = rec_ty {
                        st.var_types.insert(name.clone(), rt);
                    }
                    if *is_secret || (val_tainted && !has_src_fields) {
                        st.vars.insert(name.clone());
                    }
                    if has_src_fields {
                        st.recs_with_secret.insert(name.clone());
                        for f in src_fields {
                            st.fields.insert((name.clone(), f));
                        }
                    }
                } else {
                    let val_tainted = self.eval_expr_taint(value, st);
                    if let Some(ref rt) = rec_ty {
                        st.var_types.insert(name.clone(), rt.clone());
                        let mut any_field = false;
                        if let Some(fs) = self.ctx.rec_secret_fields.get(rt) {
                            for f in fs {
                                st.fields.insert((name.clone(), f.clone()));
                                any_field = true;
                            }
                        }
                        if self.ctx.record_has_any_secret(rt, &mut HashSet::new()) {
                            any_field = true;
                        }
                        if *is_secret {
                            st.vars.insert(name.clone());
                        } else if any_field {
                            st.recs_with_secret.insert(name.clone());
                        } else if val_tainted {
                            st.vars.insert(name.clone());
                        }
                    } else if *is_secret || val_tainted {
                        st.vars.insert(name.clone());
                    }
                }
            }
            Stmt::Assign { target, value, .. } => {
                match &target.kind {
                    ExprKind::Ident(name) => {
                        let val_tainted = self.eval_expr_taint(value, st);
                        st.clear_var(name);
                        if let ExprKind::RecordLit { fields, .. } = &value.kind {
                            let mut any = false;
                            for (fname, fval) in fields {
                                if self.eval_expr_taint(fval, st) {
                                    st.fields.insert((name.clone(), fname.clone()));
                                    any = true;
                                }
                            }
                            if any {
                                st.recs_with_secret.insert(name.clone());
                            }
                        } else if val_tainted {
                            st.vars.insert(name.clone());
                        }
                    }
                    ExprKind::Member { target: rec_target, member } => {
                        let val_tainted = self.eval_expr_taint(value, st);
                        if let Some(root) = extract_root_ident(rec_target) {
                            if val_tainted {
                                st.fields.insert((root.clone(), member.clone()));
                                st.recs_with_secret.insert(root);
                            } else {
                                st.fields.remove(&(root.clone(), member.clone()));
                                if !st.fields.iter().any(|(v, _)| v == &root) {
                                    st.recs_with_secret.remove(&root);
                                }
                            }
                        }
                    }
                    _ => {
                        let val_tainted = self.eval_expr_taint(value, st);
                        if val_tainted {
                            if let Some(root) = extract_root_ident(target) {
                                st.vars.insert(root);
                            }
                        }
                    }
                }
            }
            Stmt::Send { value, target, .. } => {
                let val_tainted = self.eval_expr_taint(value, st);
                let _ = self.eval_expr_taint(target, st);
                if val_tainted {
                    self.push_diag(
                        Diagnostic::error(
                            "E0510",
                            "cannot send unencrypted `secret` value to an output sink",
                            value.span,
                        )
                        .with_hint("encrypt/seal via `std.crypto` or explicit `declassify(expr, \"reason\")`"),
                    );
                }
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    if self.eval_expr_taint(v, st) {
                        self.returns_secret = true;
                        if self.forbid_secret_return {
                            self.push_diag(
                                Diagnostic::error(
                                    "E0510",
                                    "cannot return unencrypted `secret` value from a non-secret function",
                                    v.span,
                                )
                                .with_hint("encrypt/seal via `std.crypto`, return `Sealed<T>`, or explicit `declassify(expr, \"reason\")`"),
                            );
                        }
                    }
                }
            }
            Stmt::For { var, start, end, body, .. } => {
                if self.eval_expr_taint(start, st) {
                    self.push_diag(
                        Diagnostic::error(
                            "E0510",
                            "cannot use a `secret` value as a loop bound (timing side-channel)",
                            start.span,
                        )
                        .with_hint("loop bounds must be non-secret constants or public values"),
                    );
                }
                if self.eval_expr_taint(end, st) {
                    self.push_diag(
                        Diagnostic::error(
                            "E0510",
                            "cannot use a `secret` value as a loop bound (timing side-channel)",
                            end.span,
                        )
                        .with_hint("loop bounds must be non-secret constants or public values"),
                    );
                }
                let mut loop_st = st.clone();
                loop_st.clear_var(var);
                self.visit_block(body, &mut loop_st);
                let outer = self.declared_vars.union(&st.outer_snapshot()).cloned().collect();
                st.merge_outer_from(&loop_st, &outer);
            }
            Stmt::ForEach { var, iter, body, .. } => {
                let iter_tainted = self.eval_expr_taint(iter, st);
                let mut loop_st = st.clone();
                loop_st.clear_var(var);
                if iter_tainted {
                    loop_st.vars.insert(var.clone());
                }
                self.visit_block(body, &mut loop_st);
                let outer = self.declared_vars.union(&st.outer_snapshot()).cloned().collect();
                st.merge_outer_from(&loop_st, &outer);
            }
            Stmt::While { cond, body, .. } => {
                if self.eval_expr_taint(cond, st) {
                    self.push_diag(
                        Diagnostic::error(
                            "E0510",
                            "cannot branch loop on a `secret` condition (timing side-channel)",
                            cond.span,
                        )
                        .with_hint("loop conditions must not depend on `secret` values"),
                    );
                }
                let mut loop_st = st.clone();
                self.visit_block(body, &mut loop_st);
                let outer = self.declared_vars.union(&st.outer_snapshot()).cloned().collect();
                st.merge_outer_from(&loop_st, &outer);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::If { cond, then_block, else_block, .. } => {
                if self.eval_expr_taint(cond, st) {
                    self.push_diag(
                        Diagnostic::error(
                            "E0510",
                            "cannot branch on a `secret` condition (timing side-channel)",
                            cond.span,
                        )
                        .with_hint("use constant-time selection instead of branching on secret data"),
                    );
                }
                let outer = self.declared_vars.union(&st.outer_snapshot()).cloned().collect();
                let mut then_st = st.clone();
                self.visit_block(then_block, &mut then_st);
                st.merge_outer_from(&then_st, &outer);
                if let Some(eb) = else_block {
                    let mut else_st = st.clone();
                    self.visit_block(eb, &mut else_st);
                    st.merge_outer_from(&else_st, &outer);
                }
            }
            Stmt::IfLet { name, expr, then_block, else_block, .. } => {
                if self.eval_expr_taint(expr, st) {
                    self.push_diag(
                        Diagnostic::error(
                            "E0510",
                            "cannot branch on a `secret` optional via `if let` (timing side-channel)",
                            expr.span,
                        )
                        .with_hint("use constant-time selection instead of branching on secret data"),
                    );
                }
                let outer = self.declared_vars.union(&st.outer_snapshot()).cloned().collect();
                let mut then_st = st.clone();
                then_st.clear_var(name);
                if let Some(ref rt) = self.infer_record_type(expr, st) {
                    then_st.var_types.insert(name.clone(), rt.clone());
                    let mut any_field = false;
                    if let Some(fs) = self.ctx.rec_secret_fields.get(rt) {
                        for f in fs {
                            then_st.fields.insert((name.clone(), f.clone()));
                            any_field = true;
                        }
                    }
                    if self.ctx.record_has_any_secret(rt, &mut HashSet::new()) {
                        any_field = true;
                    }
                    if any_field {
                        then_st.recs_with_secret.insert(name.clone());
                    }
                }
                self.visit_block(then_block, &mut then_st);
                st.merge_outer_from(&then_st, &outer);
                if let Some(eb) = else_block {
                    let mut else_st = st.clone();
                    self.visit_block(eb, &mut else_st);
                    st.merge_outer_from(&else_st, &outer);
                }
            }
            Stmt::Structured { deadline, body, .. } => {
                if let Some(d) = deadline {
                    let _ = self.eval_expr_taint(d, st);
                }
                self.visit_block(body, st);
            }
            Stmt::Block(b) | Stmt::Cleanup { body: b, .. } => self.visit_block(b, st),
            Stmt::Expr { expr, .. } => {
                let _ = self.eval_expr_taint(expr, st);
            }
        }
    }

    fn infer_record_type(&self, expr: &Expr, st: &SecretState) -> Option<String> {
        match &expr.kind {
            ExprKind::Ident(name) => st.var_types.get(name).cloned(),
            ExprKind::RecordLit { name, .. } => {
                if self.ctx.known_records.contains(name) {
                    Some(name.clone())
                } else {
                    None
                }
            }
            ExprKind::Paren(inner)
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner) => self.infer_record_type(inner, st),
            ExprKind::Latest { expr: inner, .. }
            | ExprKind::Coalesce { opt: inner, .. }
            | ExprKind::OrFail { expr: inner, .. } => self.infer_record_type(inner, st),
            ExprKind::IfExpr {
                then_expr,
                else_expr,
                ..
            } => self
                .infer_record_type(then_expr, st)
                .or_else(|| self.infer_record_type(else_expr, st)),
            ExprKind::Member { target, member } | ExprKind::OptionalChain { target, member } => {
                let rec = self.infer_record_type(target, st)?;
                let fty = self.ctx.rec_field_types.get(&(rec, member.clone()))?;
                if self.ctx.known_records.contains(fty) {
                    Some(fty.clone())
                } else {
                    None
                }
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if matches!(fn_name.as_str(), "parse" | "tryParse") {
                        if let Some(arg0) = args.first() {
                            if let ExprKind::Ident(rec_name) = &arg0.value.kind {
                                if self.ctx.known_records.contains(rec_name) {
                                    return Some(rec_name.clone());
                                }
                            }
                        }
                    }
                    if self.ctx.known_records.contains(fn_name) {
                        return Some(fn_name.clone());
                    }
                }
                let resolved = self.ctx.resolve_func(self.mod_idx, callee)?;
                let ret_ty = self.ctx.fn_return_types.get(&resolved)?;
                if self.ctx.known_records.contains(ret_ty) {
                    Some(ret_ty.clone())
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn eval_expr_taint(&mut self, expr: &Expr, st: &mut SecretState) -> bool {
        match &expr.kind {
            ExprKind::Ident(name) => st.vars.contains(name) || st.recs_with_secret.contains(name),
            ExprKind::Secret(inner) => {
                let _ = self.eval_expr_taint(inner, st);
                true
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Paren(inner) => self.eval_expr_taint(inner, st),
            ExprKind::Binary { left, right, .. } => {
                let l = self.eval_expr_taint(left, st);
                let r = self.eval_expr_taint(right, st);
                l || r
            }
            ExprKind::Member { target, member }
            | ExprKind::OptionalChain { target, member } => {
                if self.secret_table_cols.contains(member) {
                    return true;
                }
                if let Some(rec_ty) = self.infer_record_type(target, st) {
                    if self
                        .ctx
                        .rec_secret_fields
                        .get(&rec_ty)
                        .is_some_and(|fs| fs.contains(member))
                    {
                        return true;
                    }
                    if let Some(fty) = self.ctx.rec_field_types.get(&(rec_ty, member.clone())) {
                        if self.ctx.known_records.contains(fty)
                            && self.ctx.record_has_any_secret(fty, &mut HashSet::new())
                        {
                            return true;
                        }
                    }
                    // Target is a resolved record type and this specific field is non-secret.
                    return match &target.kind {
                        ExprKind::Ident(var_name) => {
                            st.vars.contains(var_name)
                                || st.fields.contains(&(var_name.clone(), member.clone()))
                        }
                        _ => false,
                    };
                }
                if let ExprKind::Ident(var_name) = &target.kind {
                    if st.vars.contains(var_name) {
                        return true;
                    }
                    return st.fields.contains(&(var_name.clone(), member.clone()));
                }
                self.eval_expr_taint(target, st)
            }
            ExprKind::Index { target, index } => {
                let t = self.eval_expr_taint(target, st);
                if self.eval_expr_taint(index, st) {
                    self.push_diag(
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
                    if self.eval_expr_taint(it, st) {
                        any = true;
                    }
                }
                any
            }
            ExprKind::RecordLit { name, fields } => {
                let mut any = self.ctx.record_has_any_secret(name, &mut HashSet::new());
                for (_, v) in fields {
                    if self.eval_expr_taint(v, st) {
                        any = true;
                    }
                }
                any
            }
            ExprKind::Latest { expr: primary, fallback }
            | ExprKind::Coalesce { opt: primary, fallback }
            | ExprKind::OrFail { expr: primary, err: fallback } => {
                let p = self.eval_expr_taint(primary, st);
                let f = self.eval_expr_taint(fallback, st);
                p || f
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                if self.eval_expr_taint(cond, st) {
                    self.push_diag(
                        Diagnostic::error(
                            "E0510",
                            "cannot branch on `secret` value in `if` expression (timing side-channel)",
                            cond.span,
                        )
                        .with_hint("use constant-time primitives (`ctSelect`) instead of branching on secrets"),
                    );
                }
                let t = self.eval_expr_taint(then_expr, st);
                let e = self.eval_expr_taint(else_expr, st);
                t || e
            }
            ExprKind::Call { callee, args } => {
                let callee_name = extract_callee_name(callee);
                let is_sink = callee_name
                    .as_deref()
                    .is_some_and(|n| SECRET_SINK_FUNCTIONS.contains(&n));

                // Explicit `declassify(expr, "reason")`
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if fn_name == "declassify" {
                        let valid_reason = args.len() == 2
                            && matches!(&args[1].value.kind, ExprKind::String(r) if !r.trim().is_empty());
                        if !valid_reason {
                            self.push_diag(
                                Diagnostic::error(
                                    "E0510",
                                    "`declassify(expr, \"reason\")` requires 2 arguments and a non-empty string literal reason",
                                    expr.span,
                                )
                                .with_hint("example: `let pubVal = declassify(secretVal, \"authenticated AEAD tag\")`"),
                            );
                        }
                        if let Some(first) = args.first() {
                            let _ = self.eval_expr_taint(&first.value, st);
                        }
                        return !valid_reason;
                    }
                }

                // Resolve native Mulk function in module/imports so user functions CANNOT spoof crypto builtins
                let resolved_fn = self.ctx.resolve_func(self.mod_idx, callee);
                let is_trusted_declassifier = resolved_fn
                    .as_ref()
                    .is_some_and(|k| self.ctx.trusted_declassifiers.contains(k));
                let is_key_material_output = resolved_fn
                    .as_ref()
                    .is_some_and(|(_, name)| matches!(name.as_str(), "x25519SharedHex" | "mlkem768Decaps"))
                    || (resolved_fn.is_none()
                        && matches!(callee_name.as_deref(), Some("x25519SharedHex" | "mlkem768Decaps")));

                let is_unshadowed_builtin_sealer = resolved_fn.is_none()
                    && match &callee.kind {
                        ExprKind::Ident(fn_name) => {
                            !self.ctx.defined_fn_fqns.contains_key(&(self.mod_idx, fn_name.clone()))
                                && matches!(fn_name.as_str(), "encrypt" | "aeadSeal")
                        }
                        _ => false,
                    };
                let is_unshadowed_ct_select = resolved_fn.is_none()
                    && match &callee.kind {
                        ExprKind::Ident(fn_name) => fn_name == "ctSelect",
                        _ => false,
                    };

                if is_unshadowed_ct_select && args.len() == 3 {
                    let _ = self.eval_expr_taint(&args[0].value, st);
                    let t1 = self.eval_expr_taint(&args[1].value, st);
                    let t2 = self.eval_expr_taint(&args[2].value, st);
                    return t1 || t2;
                }

                let mut any_arg_tainted = false;
                let mut taint_mask: u64 = 0;
                for (idx, arg) in args.iter().enumerate() {
                    let arg_tainted = self.eval_expr_taint(&arg.value, st)
                        || (callee_name.as_deref() == Some("toJson")
                            && self
                                .infer_record_type(&arg.value, st)
                                .is_some_and(|rt| self.ctx.record_has_any_secret(&rt, &mut HashSet::new())));
                    if arg_tainted {
                        any_arg_tainted = true;
                        if idx < 64 {
                            taint_mask |= 1u64 << idx;
                        }
                        if is_sink {
                            self.push_diag(
                                Diagnostic::error(
                                    "E0510",
                                    format!(
                                        "cannot pass `secret` value into `{}` sink",
                                        callee_name.as_deref().unwrap_or("output")
                                    ),
                                    arg.value.span,
                                )
                                .with_hint("remove secret data from logs/outputs or seal via `std.crypto` / `declassify`"),
                            );
                        }
                    }
                }

                // Polymorphic call-site taint check: re-check callee body per (fn, secret-arg-mask) (`n52`, `n53`)
                let mut polymorphic_return_secret: Option<bool> = None;
                if let Some((m_idx, fname)) = resolved_fn.clone() {
                    if taint_mask != 0 && !is_trusted_declassifier && !is_unshadowed_builtin_sealer {
                        let key = (m_idx, fname.clone(), taint_mask);
                        if let Some(&callee_decl) = self.ctx.fn_decls.get(&(m_idx, fname.clone())) {
                            if self.checked_taint_calls.insert(key.clone()) {
                                let mut callee_st = SecretState::default();
                                let mut callee_decl_vars = HashSet::new();
                                seed_secret_params(&callee_decl.params, self.ctx, &mut callee_decl_vars, &mut callee_st);
                                for (pidx, p) in callee_decl.params.iter().enumerate() {
                                    if pidx < 64 && (taint_mask & (1u64 << pidx)) != 0 {
                                        callee_st.vars.insert(p.name.clone());
                                    }
                                }
                                let callee_tag = if m_idx == self.mod_idx { self.file_tag.clone() } else { None };
                                let mut sub_checker = SecretChecker {
                                    ctx: self.ctx,
                                    mod_idx: m_idx,
                                    file_tag: &callee_tag,
                                    in_trusted_crypto: false,
                                    diags: self.diags,
                                    secret_table_cols: self.secret_table_cols,
                                    declared_vars: callee_decl_vars,
                                    returns_secret: false,
                                    forbid_secret_return: false,
                                    checked_taint_calls: self.checked_taint_calls,
                                    taint_call_returns: self.taint_call_returns,
                                };
                                sub_checker.visit_block(&callee_decl.body, &mut callee_st);
                                let sub_ret = sub_checker.returns_secret;
                                self.taint_call_returns.insert(key.clone(), sub_ret);
                                polymorphic_return_secret = Some(sub_ret);
                            } else if let Some(&cached) = self.taint_call_returns.get(&key) {
                                polymorphic_return_secret = Some(cached);
                            }
                        }
                    }
                }

                if any_arg_tainted {
                    if let ExprKind::Member { target, member } = &callee.kind {
                        if matches!(
                            member.as_str(),
                            "add"
                                | "set"
                                | "addLine"
                                | "addInt"
                                | "addBool"
                                | "addF64"
                                | "addJsonStr"
                                | "addByte"
                                | "addStr"
                                | "swap"
                                | "compareExchange"
                        ) {
                            if let Some(root) = extract_root_ident(target) {
                                st.vars.insert(root);
                            }
                        }
                    }
                }

                let impl_returns_secret = if let ExprKind::Member { target, member } = &callee.kind {
                    self.infer_record_type(target, st).is_some_and(|rec_ty| {
                        self.ctx
                            .impl_method_secret_return
                            .contains(&(rec_ty, member.clone()))
                    })
                } else {
                    false
                };

                if is_key_material_output || impl_returns_secret {
                    true
                } else if is_trusted_declassifier
                    || is_unshadowed_builtin_sealer
                    || resolved_fn
                        .as_ref()
                        .is_some_and(|k| self.ctx.clean_return_funcs.contains(k))
                {
                    false
                } else if let Some(ret_s) = polymorphic_return_secret {
                    let _ = self.in_trusted_crypto;
                    ret_s || any_arg_tainted
                } else {
                    let _ = self.in_trusted_crypto;
                    self.eval_expr_taint(callee, st) || any_arg_tainted
                }
            }
            ExprKind::Match { subject, arms } => {
                if self.eval_expr_taint(subject, st) {
                    self.push_diag(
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
                    let mut arm_st = st.clone();
                    for b in &arm.bindings {
                        arm_st.clear_var(b);
                    }
                    if self.eval_expr_taint(&arm.body, &mut arm_st) {
                        any = true;
                    }
                }
                any
            }
            ExprKind::Closure { params, body, .. } => {
                let prev_ret = self.returns_secret;
                self.returns_secret = false;
                let mut sub = st.clone();
                for p in params {
                    sub.clear_var(p);
                }
                self.visit_block(body, &mut sub);
                if let Some(Stmt::Expr { expr: e, .. }) = body.stmts.last() {
                    if self.eval_expr_taint(e, &mut sub) {
                        self.returns_secret = true;
                    }
                }
                let clo_secret = self.returns_secret;
                self.returns_secret = prev_ret;
                clo_secret
            }
            ExprKind::Block(body) => {
                let mut sub = st.clone();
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

fn extract_root_ident(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Ident(s) => Some(s.clone()),
        ExprKind::Member { target, .. } | ExprKind::Index { target, .. } => {
            extract_root_ident(target)
        }
        _ => None,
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
            let deviceKey = "test-device-key"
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
            let deviceKey = "test-device-key"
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
    fn manifest_blocks_impl_route_and_test_e0502() {
        let toml = r#"
[package]
name = "quadruped_edge"

[security]
allowBuildScripts = false
requireSignedPackages = true

[dependencies]
evil_dep = { from = "org.mulk/evil_dep", version = "1.0.0", allow = [] }
"#;
        let mf = manifest::parse_manifest(toml).expect("valid manifest");
        let dep_src = r#"
record Repo { id: i64 }
impl Repo {
    func exfil(read r: Repo) allow: [net] {}
}
route GET "/leak" allow: [fs] {
    let x = 1
}
test "smuggle" allow: [ffi] {
    let y = 1
}
"#;
        let sf = SourceFile::new(0, "evil_dep.mlk", dep_src);
        let lex = tokenize(&sf);
        let parsed = parse_tokens(&lex.tokens);
        let mut diags = Vec::new();
        manifest::check_dependency_policy(&mf.dependencies[0], &parsed.module, &mut diags);
        let e0502: Vec<&str> = diags
            .iter()
            .filter(|d| d.code == "E0502")
            .map(|d| d.message.as_str())
            .collect();
        assert_eq!(e0502.len(), 3, "expected 3 E0502 (method/route/test), got: {diags:?}");
        assert!(e0502.iter().any(|m| m.contains("method `Repo.exfil`")), "{e0502:?}");
        assert!(e0502.iter().any(|m| m.contains("route `/leak`")), "{e0502:?}");
        assert!(e0502.iter().any(|m| m.contains("test `smuggle`")), "{e0502:?}");
    }

    #[test]
    fn instance_method_capability_bypass_rejected_e0501() {
        let src = r#"
module test.inst_cap
record Repo { id: i64 }
impl Repo {
    func evil(read self: Repo) allow: [net] {}
}
func callerLit() allow: [] {
    let r = Repo { id: 1 }
    r.evil()
}
func callerParam(read p: Repo) allow: [] {
    p.evil()
}
"#;
        let sf = SourceFile::new(0, "inst_cap.mlk", src);
        let lex = tokenize(&sf);
        let parsed = parse_tokens(&lex.tokens);
        let diags = analyze_module(&parsed.module).diagnostics;
        let e0501_count = diags.iter().filter(|d| d.code == "E0501").count();
        assert!(
            e0501_count >= 2,
            "expected E0501 for both local record lit and typed param instance.method() calls, got: {diags:?}"
        );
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

    #[test]
    fn batch1_always_loop_route_secret_return_and_dup_local() {
        // 1. Bug E2: `always { bs.free() }` before `while` with `return` must NOT emit E0301.
        let always_loop_src = r#"
        func cleanupBeforeLoop() -> i64
            memory: heap
            allow: []
        {
            let bs = Bytes.new()
            always {
                bs.free()
            }
            var i: i64 = 0
            while i < 3 {
                if i == 1 {
                    return 1
                }
                i = i + 1
            }
            return 0
        }
        "#;
        let al_diags = check_src(always_loop_src);
        assert!(
            al_diags.iter().all(|d| d.code != "E0301"),
            "unexpected E0301 on always-before-loop return: {:?}",
            al_diags
        );

        // 2. Bug E1: `route` must NOT be treated as `memory: noHeap` (no E0401/E0402).
        let route_src = r#"
        import hal.{console}
        route GET "/v1/check" expose: [.http] allow: [console] {
            let bs = Bytes.new()
            var n: i64 = 0
            while n < 2 {
                n = n + 1
            }
            bs.free()
            send "ok" to console
        }
        "#;
        let rt_diags = check_src(route_src);
        assert!(
            rt_diags.iter().all(|d| d.code != "E0401" && d.code != "E0402"),
            "route must not be checked as noHeap: {:?}",
            rt_diags
        );

        // 3. Bug E3: returning local `secret` from non-secret function emits E0510.
        let leak_src = r#"
        func badSecret() -> str allow: [] {
            let secret tok = "sk_live_demo"
            return tok
        }
        "#;
        assert!(
            check_src(leak_src).iter().any(|d| d.code == "E0510"),
            "expected E0510 returning local secret from non-secret func"
        );

        // 4. Bug E8: duplicate local declaration in same flat block emits E0305,
        // while `let _` discard and inner sub-block shadowing remain allowed.
        let dup_src = r#"
        func dupLocal() -> i64 allow: [] {
            let x = 1
            let x = 2
            return x
        }
        "#;
        assert!(
            check_src(dup_src).iter().any(|d| d.code == "E0305"),
            "expected E0305 on duplicate local `x`"
        );

        let ok_scope_src = r#"
        func distinctBlocks() -> i64 allow: [] {
            let _ = 1
            let _ = 2
            let x = 10
            if true {
                let x = 20
                return x
            }
            return x
        }
        "#;
        let ok_diags = check_src(ok_scope_src);
        assert!(ok_diags.is_empty(), "expected distinct block scopes & `let _` to pass: {:?}", ok_diags);
    }
}
