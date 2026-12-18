use std::collections::{HashMap, HashSet};

use mulk_ast::{BinaryOp, Block, ConcurrencyKind, Expr, ExprKind, FuncDecl, Item, Module, Stmt, TypeExpr, UnaryOp};

use crate::ir::verify_backend_ir;
use crate::ssa::{
    lower_and_verify_ssa, SsaBinOp, SsaFunction, SsaInstr, SsaModule, SsaReg, SsaTerm, SsaType,
    SsaUnaryOp,
};

#[derive(Debug, Default, Clone, Copy)]
struct WasiImports {
    fd_write: bool,
    clock: bool,
    random: bool,
    args: bool,
    environ: bool,
    environ_get: bool,
    http: bool,
    sockets: bool,
}

impl WasiImports {
    fn count(self) -> usize {
        usize::from(self.fd_write)
            + usize::from(self.clock)
            + usize::from(self.random)
            + usize::from(self.args)
            + usize::from(self.environ)
            + usize::from(self.environ_get)
            + usize::from(self.http)
            + usize::from(self.sockets)
    }
}

struct WasiImportSlots {
    fd_write: Option<u64>,
    clock: Option<u64>,
    random: Option<u64>,
    args: Option<u64>,
    environ: Option<u64>,
    environ_get: Option<u64>,
    http: Option<u64>,
    sockets: Option<u64>,
}

fn collect_wasi_uses_expr(expr: &Expr, uses: &mut WasiImports) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            if let ExprKind::Ident(n) = &callee.kind {
                match n.as_str() {
                    "monotonicNs" => uses.clock = true,
                    "csprngU64" | "randomU64" => uses.random = true,
                    "osArgsCount" | "osArgCount" | "argsCount" => uses.args = true,
                    "osEnvCount" | "envCount" => uses.environ = true,
                    "httpGetStatus" | "httpPostJson" => uses.http = true,
                    "tcpConnect" => uses.sockets = true,
                    _ => {}
                }
            }
            for a in args {
                collect_wasi_uses_expr(&a.value, uses);
            }
        }
        ExprKind::Binary { left, right, .. } => {
            collect_wasi_uses_expr(left, uses);
            collect_wasi_uses_expr(right, uses);
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Paren(inner)
        | ExprKind::Ownership { expr: inner, .. }
        | ExprKind::Secret(inner) => collect_wasi_uses_expr(inner, uses),
        _ => {}
    }
}

fn collect_wasi_uses_block(block: &Block, uses: &mut WasiImports) {
    for st in &block.stmts {
        match st {
            Stmt::Let { value, .. }
            | Stmt::Assign { value, .. }
            | Stmt::Expr { expr: value, .. }
            | Stmt::Return { value: Some(value), .. } => collect_wasi_uses_expr(value, uses),
            Stmt::Send { target, value, .. } => {
                if matches!(&target.kind, ExprKind::Ident(id) if id == "console" || id == "stdout") {
                    uses.fd_write = true;
                }
                collect_wasi_uses_expr(value, uses);
            }
            Stmt::If { cond, then_block, else_block, .. }
            | Stmt::IfLet { expr: cond, then_block, else_block, .. } => {
                collect_wasi_uses_expr(cond, uses);
                collect_wasi_uses_block(then_block, uses);
                if let Some(eb) = else_block {
                    collect_wasi_uses_block(eb, uses);
                }
            }
            Stmt::For { start, end, body, .. } => {
                collect_wasi_uses_expr(start, uses);
                collect_wasi_uses_expr(end, uses);
                collect_wasi_uses_block(body, uses);
            }
            Stmt::While { cond, body, .. } => {
                collect_wasi_uses_expr(cond, uses);
                collect_wasi_uses_block(body, uses);
            }
            Stmt::ForEach { body, .. }
            | Stmt::Block(body)
            | Stmt::Structured { body, .. }
            | Stmt::Cleanup { body, .. } => collect_wasi_uses_block(body, uses),
            _ => {}
        }
    }
}

fn collect_wasi_uses(module: &Module, has_wasi_io: bool) -> WasiImports {
    let mut uses = WasiImports {
        fd_write: has_wasi_io,
        ..WasiImports::default()
    };
    let mut has_explicit_start = false;
    for it in &module.items {
        match it {
            Item::Func(f) => {
                if f.name == "_start" {
                    has_explicit_start = true;
                }
                collect_wasi_uses_block(&f.body, &mut uses);
            }
            Item::Task(t) => {
                if t.name == "_start" {
                    has_explicit_start = true;
                }
                collect_wasi_uses_block(&t.body, &mut uses);
            }
            _ => {}
        }
    }
    if !has_explicit_start {
        if let Some((_, _, _, true)) = select_wasm_start_target(module) {
            uses.environ = true;
            uses.environ_get = true;
        }
    }
    uses
}

fn assign_wasi_slots(uses: WasiImports) -> (WasiImportSlots, usize) {
    let mut next = 0u64;
    let mut alloc = |flag: bool| -> Option<u64> {
        if flag {
            let idx = next;
            next += 1;
            Some(idx)
        } else {
            None
        }
    };
    let slots = WasiImportSlots {
        fd_write: alloc(uses.fd_write),
        clock: alloc(uses.clock),
        random: alloc(uses.random),
        args: alloc(uses.args),
        environ: alloc(uses.environ),
        environ_get: alloc(uses.environ_get),
        http: alloc(uses.http),
        sockets: alloc(uses.sockets),
    };
    (slots, next as usize)
}

fn select_wasm_start_target(module: &Module) -> Option<(String, usize, bool, bool)> {
    let mut unit_idx = 0usize;
    let mut main_target: Option<(String, usize, bool, bool)> = None;
    let mut first_task: Option<(String, usize, bool, bool)> = None;
    let mut first_zero_arg_fn: Option<(String, usize, bool, bool)> = None;

    for item in &module.items {
        match item {
            Item::Func(f) => {
                if f.params.is_empty() {
                    let entry = (f.name.clone(), unit_idx, f.return_type.is_some(), false);
                    if f.name == "main" && main_target.is_none() {
                        main_target = Some(entry.clone());
                    }
                    if first_zero_arg_fn.is_none() {
                        first_zero_arg_fn = Some(entry);
                    }
                }
                unit_idx += 1;
            }
            Item::Task(t) => {
                let entry = (t.name.clone(), unit_idx, false, t.every.is_some());
                if t.name == "main" && main_target.is_none() {
                    main_target = Some(entry.clone());
                }
                if first_task.is_none() {
                    first_task = Some(entry);
                }
                unit_idx += 1;
            }
            _ => {}
        }
    }

    main_target.or(first_task).or(first_zero_arg_fn)
}

type CollectedWasmEnums = (HashMap<String, Vec<String>>, HashMap<String, usize>, Vec<String>);

fn collect_wasm_enums(module: &Module) -> CollectedWasmEnums {
    let mut enums = HashMap::new();
    let mut flat_variants = HashMap::new();
    let mut errs = Vec::new();
    for item in &module.items {
        if let Item::Enum(e) = item {
            if !e.type_params.is_empty() || e.variants.iter().any(|v| !v.fields.is_empty()) {
                continue;
            }
            let mut names = Vec::with_capacity(e.variants.len());
            for (idx, v) in e.variants.iter().enumerate() {
                names.push(v.name.clone());
                flat_variants.insert(format!("{}.{}", e.name, v.name), idx);
                flat_variants.entry(v.name.clone()).or_insert(idx);
            }
            enums.insert(e.name.clone(), names);
        }
    }
    let _ = &mut errs;
    (enums, flat_variants, errs)
}

fn is_wasm_scalar_type(ty: &TypeExpr, enums: &HashMap<String, Vec<String>>) -> bool {
    if ty.optional {
        return false;
    }
    match ty.name.as_str() {
        "i64" | "i32" | "i16" | "i8" | "u64" | "u32" | "u16" | "u8" | "bool" | "str" | "Text"
        | "Void" | "void" | "()" => true,
        n => enums.contains_key(n),
    }
}

fn is_bool_type(ty: Option<&TypeExpr>) -> bool {
    ty.is_some_and(|t| !t.optional && t.name == "bool")
}

fn is_str_type(ty: Option<&TypeExpr>) -> bool {
    ty.is_some_and(|t| !t.optional && (t.name == "str" || t.name == "Text"))
}

fn is_bool_expr(expr: &Expr, bool_vars: &HashSet<String>, bool_fns: &HashSet<String>) -> bool {
    match &expr.kind {
        ExprKind::Bool(_) => true,
        ExprKind::Unary { op: UnaryOp::Not, .. } => true,
        ExprKind::Binary { op, .. } => matches!(
            op,
            BinaryOp::Eq
                | BinaryOp::Ne
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge
                | BinaryOp::And
                | BinaryOp::Or
        ),
        ExprKind::Ident(n) => bool_vars.contains(n),
        ExprKind::Paren(inner) | ExprKind::Ownership { expr: inner, .. } | ExprKind::Secret(inner) => {
            is_bool_expr(inner, bool_vars, bool_fns)
        }
        ExprKind::Call { callee, .. } => {
            matches!(&callee.kind, ExprKind::Ident(n) if bool_fns.contains(n) || n == "withinOk")
        }
        _ => false,
    }
}

fn is_str_expr(expr: &Expr, str_vars: &HashSet<String>, str_fns: &HashSet<String>) -> bool {
    match &expr.kind {
        ExprKind::String(_) => true,
        ExprKind::Ident(n) => str_vars.contains(n),
        ExprKind::Paren(inner) | ExprKind::Ownership { expr: inner, .. } | ExprKind::Secret(inner) => {
            is_str_expr(inner, str_vars, str_fns)
        }
        ExprKind::Call { callee, .. } => {
            matches!(&callee.kind, ExprKind::Ident(n) if str_fns.contains(n))
        }
        _ => false,
    }
}

fn validate_wasm_ast_sig(
    f: &FuncDecl,
    enums: &HashMap<String, Vec<String>>,
    errors: &mut Vec<String>,
) {
    if !f.type_params.is_empty() {
        errors.push(format!(
            "error[E0801]: WASM backend does not support generic function `{}` (line {})",
            f.name, f.span.line
        ));
        return;
    }
    for p in &f.params {
        if !is_wasm_scalar_type(&p.ty, enums) {
            errors.push(format!(
                "error[E0801]: WASM backend does not support parameter type `{}` in `{}` (line {})",
                p.ty.name, f.name, f.span.line
            ));
        }
    }
    if let Some(rt) = &f.return_type {
        if !is_wasm_scalar_type(rt, enums) {
            errors.push(format!(
                "error[E0801]: WASM backend does not support return type `{}` in `{}` (line {})",
                rt.name, f.name, f.span.line
            ));
        }
    }
}

fn ssa_collect_wasi_needs(
    ssa: &SsaModule,
    data: &mut Vec<u8>,
    map: &mut HashMap<String, (u32, u32)>,
    uses: &mut WasiImports,
    needs_alloc: &mut bool,
    needs_f64_print: &mut bool,
) {
    let mut scan_fn = |sf: &SsaFunction| {
        for bb in &sf.blocks {
            for ins in &bb.instrs {
                match ins {
                    SsaInstr::ConstStr { val, .. } => {
                        if let std::collections::hash_map::Entry::Vacant(e) = map.entry(val.clone())
                        {
                            let off = 64u32 + (data.len() as u32);
                            data.extend_from_slice(val.as_bytes());
                            data.push(b'\n');
                            let len = (val.len() + 1) as u32;
                            e.insert((off, len));
                        }
                    }
                    SsaInstr::SendConsole { ty, .. } => {
                        uses.fd_write = true;
                        if *ty == SsaType::F64 {
                            *needs_f64_print = true;
                        }
                    }
                    SsaInstr::RecordLit { .. }
                    | SsaInstr::FieldSet { .. }
                    | SsaInstr::EnumConstruct { .. }
                    | SsaInstr::ArrayLit { .. }
                    | SsaInstr::ListNew { .. }
                    | SsaInstr::ListPush { .. }
                    | SsaInstr::ClosureMake { .. }
                    | SsaInstr::OptNone { .. }
                    | SsaInstr::OptSome { .. }
                    | SsaInstr::BytesNew { .. }
                    | SsaInstr::BytesPush { .. }
                    | SsaInstr::AtomicNew { .. } => {
                        *needs_alloc = true;
                    }
                    _ => {}
                }
            }
        }
    };
    for sf in ssa.funcs.values() {
        scan_fn(sf);
    }
    for sf in ssa.tasks.values() {
        scan_fn(sf);
    }
}

/// Emits human-readable WAT (`wasm32-wasip3`) text representation for inspection/debugging.
pub fn try_emit_wat_wasip3(module: &Module) -> Result<String, Vec<String>> {
    let ir = verify_backend_ir(module, &[], Some("wasm32-wasip3"));
    let ssa = lower_and_verify_ssa(module, &[], &ir)?;
    let mod_name = if !ir.name.is_empty() {
        ir.name.clone()
    } else {
        "mulk_wasm".to_string()
    };

    let mut out = format!(
        ";; Generated by mulkc stage0 ({} target)\n(module ;; {}\n",
        ir.target_triple, mod_name
    );

    let mut exports = Vec::new();
    let (mut str_data, mut str_map) = collect_wasi_strings(module);
    let mut uses = collect_wasi_uses(module, !str_map.is_empty());
    let mut needs_alloc = false;
    let mut needs_f64_print = false;
    ssa_collect_wasi_needs(
        &ssa,
        &mut str_data,
        &mut str_map,
        &mut uses,
        &mut needs_alloc,
        &mut needs_f64_print,
    );
    let fn_indices = collect_fn_indices(module, uses.count());
    let closure_helpers: HashSet<String> = ssa
        .funcs
        .iter()
        .filter(|(_, sf)| sf.is_closure)
        .map(|(nm, _)| nm.clone())
        .collect();
    let mut ssa_closure_fns: Vec<&SsaFunction> = ssa
        .funcs
        .values()
        .filter(|sf| sf.is_closure && is_wasm_ssa_eligible(sf, &fn_indices, &closure_helpers))
        .collect();
    ssa_closure_fns.sort_by(|a, b| a.name.cmp(&b.name));
    let mut closure_table: HashMap<String, usize> = HashMap::new();
    for (ti, sf) in ssa_closure_fns.iter().enumerate() {
        closure_table.insert(sf.name.clone(), ti);
    }
    let (wasm_enums, wasm_enum_variants, mut errors) = collect_wasm_enums(module);
    let bool_fns: HashSet<String> = module
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Func(f) if is_bool_type(f.return_type.as_ref()) => Some(f.name.clone()),
            _ => None,
        })
        .collect();
    let str_fns: HashSet<String> = module
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Func(f) if is_str_type(f.return_type.as_ref()) => Some(f.name.clone()),
            _ => None,
        })
        .collect();
    if uses.fd_write {
        for bs in ["[console] true", "[console] false"] {
            if !str_map.contains_key(bs) {
                let off = 64u32 + (str_data.len() as u32);
                str_data.extend_from_slice(bs.as_bytes());
                str_data.push(b'\n');
                str_map.insert(bs.to_string(), (off, (bs.len() + 1) as u32));
            }
        }
    }
    for (cid, cs) in ssa.closures.iter().enumerate() {
        let mut pstr = String::from("(param i64)");
        for _ in &cs.params {
            pstr.push_str(" (param i64)");
        }
        let rstr = if cs.ret_ty == SsaType::Void {
            ""
        } else {
            " (result i64)"
        };
        out.push_str(&format!("  (type $ssa_cls_sig_{cid} (func {pstr}{rstr}))\n"));
    }
    if uses.fd_write {
        out.push_str("  (import \"wasi_snapshot_preview1\" \"fd_write\" (func $wasi_fd_write (param i32 i32 i32 i32) (result i32)))\n");
    }
    if uses.clock {
        out.push_str("  (import \"wasi_snapshot_preview1\" \"clock_time_get\" (func $wasi_clock_time_get (param i32 i64 i32) (result i32)))\n");
    }
    if uses.random {
        out.push_str("  (import \"wasi_snapshot_preview1\" \"random_get\" (func $wasi_random_get (param i32 i32) (result i32)))\n");
    }
    if uses.args {
        out.push_str("  (import \"wasi_snapshot_preview1\" \"args_sizes_get\" (func $wasi_args_sizes_get (param i32 i32) (result i32)))\n");
    }
    if uses.environ {
        out.push_str("  (import \"wasi_snapshot_preview1\" \"environ_sizes_get\" (func $wasi_environ_sizes_get (param i32 i32) (result i32)))\n");
    }
    if uses.environ_get {
        out.push_str("  (import \"wasi_snapshot_preview1\" \"environ_get\" (func $wasi_environ_get (param i32 i32) (result i32)))\n");
    }
    if uses.http {
        out.push_str("  (import \"wasi:http/outgoing-handler@0.2.0\" \"handle\" (func $wasi_http_handle (param i32 i32) (result i32)))\n");
    }
    if uses.sockets {
        out.push_str("  (import \"wasi:sockets/tcp@0.2.0\" \"start-connect\" (func $wasi_tcp_connect (param i32 i32 i32) (result i32)))\n");
    }
    if !ssa_closure_fns.is_empty() {
        out.push_str(&format!("  (table {} funcref)\n", ssa_closure_fns.len()));
        let elems: Vec<String> = ssa_closure_fns
            .iter()
            .map(|sf| format!("${}", sf.name))
            .collect();
        out.push_str(&format!("  (elem (i32.const 0) {})\n", elems.join(" ")));
    }
    out.push_str("  (memory (export \"memory\") 1)\n");
    out.push_str("  (global $__mulk_rt_ticks (mut i64) (i64.const 0))\n");
    out.push_str("  (global $__mulk_heap_ptr (mut i32) (i32.const 65536))\n");
    for item in &module.items {
        match item {
            Item::Func(f) => {
                exports.push(f.name.clone());
                let params: Vec<String> = f
                    .params
                    .iter()
                    .map(|p| format!("(param ${} i64)", p.name))
                    .collect();
                let res = if f.return_type.is_some() {
                    "(result i64)"
                } else {
                    ""
                };
                if let Some(ssa_fn) = ssa
                    .func(&f.name)
                    .filter(|sf| is_wasm_ssa_eligible(sf, &fn_indices, &closure_helpers))
                {
                    out.push_str("  ;; MulkIR-SSA v0.3 lowered\n");
                    out.push_str(&format!(
                        "  (func ${} (export \"{}\") {} {}\n",
                        f.name,
                        f.name,
                        params.join(" "),
                        res
                    ));
                    emit_ssa_wat_body(&ssa, ssa_fn, &str_map, &closure_table, &mut out);
                    out.push_str("  )\n");
                    continue;
                }
                validate_wasm_ast_sig(f, &wasm_enums, &mut errors);
                let mut wat_fn = Vec::new();
                let mut wat_ctx = WatEmitCtx {
                    fns: &fn_indices,
                    wasi_strs: &str_map,
                    enums: &wasm_enums,
                    enum_variants: &wasm_enum_variants,
                    bool_fns: &bool_fns,
                    str_fns: &str_fns,
                    str_vars: HashMap::new(),
                    dyn_str_vars: HashSet::new(),
                    bool_vars: HashSet::new(),
                    locals: HashMap::new(),
                    extra: Vec::new(),
                    out: &mut wat_fn,
                    errors: &mut errors,
                };
                for p in &f.params {
                    wat_ctx.locals.insert(p.name.clone(), wat_ctx.locals.len());
                    if is_bool_type(Some(&p.ty)) {
                        wat_ctx.bool_vars.insert(p.name.clone());
                    }
                    if is_str_type(Some(&p.ty)) {
                        wat_ctx.dyn_str_vars.insert(p.name.clone());
                    }
                }
                emit_wat_block(&f.body, &mut wat_ctx, 4);
                let ldecls: Vec<String> = wat_ctx
                    .extra
                    .iter()
                    .map(|n| format!("(local ${} i64)", n))
                    .collect();
                out.push_str(&format!(
                    "  (func ${} (export \"{}\") {} {}\n",
                    f.name,
                    f.name,
                    params.join(" "),
                    res
                ));
                if !ldecls.is_empty() {
                    out.push_str(&format!("    {}\n", ldecls.join(" ")));
                }
                for line in wat_fn {
                    out.push_str(&line);
                    out.push('\n');
                }
                if f.return_type.is_some() {
                    out.push_str("    i64.const 0\n");
                }
                out.push_str("  )\n");
            }
            Item::Task(t) => {
                exports.push(t.name.clone());
                if let Some(ssa_fn) = ssa
                    .task(&t.name)
                    .filter(|sf| is_wasm_ssa_eligible(sf, &fn_indices, &closure_helpers))
                {
                    out.push_str("  ;; MulkIR-SSA v0.3 lowered\n");
                    out.push_str(&format!("  (func ${} (export \"{}\")\n", t.name, t.name));
                    emit_ssa_wat_body(&ssa, ssa_fn, &str_map, &closure_table, &mut out);
                    out.push_str("  )\n");
                    continue;
                }
                let mut wat_fn = Vec::new();
                let mut wat_ctx = WatEmitCtx {
                    fns: &fn_indices,
                    wasi_strs: &str_map,
                    enums: &wasm_enums,
                    enum_variants: &wasm_enum_variants,
                    bool_fns: &bool_fns,
                    str_fns: &str_fns,
                    str_vars: HashMap::new(),
                    dyn_str_vars: HashSet::new(),
                    bool_vars: HashSet::new(),
                    locals: HashMap::new(),
                    extra: Vec::new(),
                    out: &mut wat_fn,
                    errors: &mut errors,
                };
                emit_wat_block(&t.body, &mut wat_ctx, 4);
                let ldecls: Vec<String> = wat_ctx
                    .extra
                    .iter()
                    .map(|n| format!("(local ${} i64)", n))
                    .collect();
                out.push_str(&format!("  (func ${} (export \"{}\")\n", t.name, t.name));
                if !ldecls.is_empty() {
                    out.push_str(&format!("    {}\n", ldecls.join(" ")));
                }
                for line in wat_fn {
                    out.push_str(&line);
                    out.push('\n');
                }
                out.push_str("  )\n");
            }
            Item::Impl(im) => {
                errors.push(format!(
                    "error[E0801]: WASM backend does not support `impl {}` methods (line {})",
                    im.target.name, im.span.line
                ));
            }
            _ => {}
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    for sf in &ssa_closure_fns {
        let mut pstr = String::from("(param $__env i64)");
        for (pn, _) in &sf.params {
            pstr.push_str(&format!(" (param ${pn} i64)"));
        }
        let rstr = if sf.ret_ty == SsaType::Void {
            ""
        } else {
            " (result i64)"
        };
        out.push_str(&format!("  ;; MulkIR-SSA v0.3 closure helper\n  (func ${} {pstr}{rstr}\n", sf.name));
        emit_ssa_wat_body(&ssa, sf, &str_map, &closure_table, &mut out);
        out.push_str("  )\n");
    }

    if needs_alloc {
        out.push_str(
            "  (func $__mulk_alloc (param $sz i32) (result i32)\n\
             \x20   (local $aligned i32) (local $ptr i32) (local $next i32) (local $cur_bytes i32) (local $need_pages i32)\n\
             \x20   (if (i32.lt_s (local.get $sz) (i32.const 8))\n\
             \x20     (then (local.set $aligned (i32.const 8)))\n\
             \x20     (else (local.set $aligned (i32.and (i32.add (local.get $sz) (i32.const 7)) (i32.const -8)))))\n\
             \x20   (local.set $ptr (global.get $__mulk_heap_ptr))\n\
             \x20   (local.set $next (i32.add (local.get $ptr) (local.get $aligned)))\n\
             \x20   (local.set $cur_bytes (i32.shl (memory.size) (i32.const 16)))\n\
             \x20   (if (i32.gt_u (local.get $next) (local.get $cur_bytes))\n\
             \x20     (then\n\
             \x20       (local.set $need_pages (i32.shr_u (i32.add (i32.sub (local.get $next) (local.get $cur_bytes)) (i32.const 65535)) (i32.const 16)))\n\
             \x20       (if (i32.eq (memory.grow (local.get $need_pages)) (i32.const -1))\n\
             \x20         (then (unreachable)))))\n\
             \x20   (global.set $__mulk_heap_ptr (local.get $next))\n\
             \x20   (local.get $ptr)\n\
             \x20 )\n",
        );
    }

    if uses.fd_write && needs_f64_print {
        out.push_str(
            "  (func $wasi_print_f64 (param $bits i64)\n\
             \x20   (local $neg i32) (local $pos i32) (local $whole i64) (local $frac i64) (local $scaled i64) (local $x f64)\n\
             \x20   (local.set $x (f64.reinterpret_i64 (local.get $bits)))\n\
             \x20   (if (f64.lt (local.get $x) (f64.const 0.0))\n\
             \x20     (then (local.set $neg (i32.const 1)) (local.set $x (f64.neg (local.get $x)))))\n\
             \x20   (local.set $scaled (i64.trunc_f64_s (f64.nearest (f64.mul (local.get $x) (f64.const 1000.0)))))\n\
             \x20   (local.set $frac (i64.rem_u (local.get $scaled) (i64.const 1000)))\n\
             \x20   (local.set $whole (i64.div_u (local.get $scaled) (i64.const 1000)))\n\
             \x20   (local.set $pos (i32.const 4128))\n\
             \x20   (i32.store8 (i32.const 4128) (i32.const 10))\n\
             \x20   (local.set $pos (i32.sub (local.get $pos) (i32.const 1)))\n\
             \x20   (i32.store8 (local.get $pos) (i32.add (i32.wrap_i64 (i64.rem_u (local.get $frac) (i64.const 10))) (i32.const 48)))\n\
             \x20   (local.set $pos (i32.sub (local.get $pos) (i32.const 1)))\n\
             \x20   (i32.store8 (local.get $pos) (i32.add (i32.wrap_i64 (i64.rem_u (i64.div_u (local.get $frac) (i64.const 10)) (i64.const 10))) (i32.const 48)))\n\
             \x20   (local.set $pos (i32.sub (local.get $pos) (i32.const 1)))\n\
             \x20   (i32.store8 (local.get $pos) (i32.add (i32.wrap_i64 (i64.div_u (local.get $frac) (i64.const 100))) (i32.const 48)))\n\
             \x20   (local.set $pos (i32.sub (local.get $pos) (i32.const 1)))\n\
             \x20   (i32.store8 (local.get $pos) (i32.const 46))\n\
             \x20   (block $done (loop $lp\n\
             \x20     (local.set $pos (i32.sub (local.get $pos) (i32.const 1)))\n\
             \x20     (i32.store8 (local.get $pos) (i32.add (i32.wrap_i64 (i64.rem_u (local.get $whole) (i64.const 10))) (i32.const 48)))\n\
             \x20     (local.set $whole (i64.div_u (local.get $whole) (i64.const 10)))\n\
             \x20     (br_if $done (i64.eqz (local.get $whole)))\n\
             \x20     (br $lp)))\n\
             \x20   (if (local.get $neg)\n\
             \x20     (then (local.set $pos (i32.sub (local.get $pos) (i32.const 1))) (i32.store8 (local.get $pos) (i32.const 45))))\n\
             \x20   (local.set $pos (i32.sub (local.get $pos) (i32.const 10)))\n\
             \x20   (i32.store8 offset=0 (local.get $pos) (i32.const 91))\n\
             \x20   (i32.store8 offset=1 (local.get $pos) (i32.const 99))\n\
             \x20   (i32.store8 offset=2 (local.get $pos) (i32.const 111))\n\
             \x20   (i32.store8 offset=3 (local.get $pos) (i32.const 110))\n\
             \x20   (i32.store8 offset=4 (local.get $pos) (i32.const 115))\n\
             \x20   (i32.store8 offset=5 (local.get $pos) (i32.const 111))\n\
             \x20   (i32.store8 offset=6 (local.get $pos) (i32.const 108))\n\
             \x20   (i32.store8 offset=7 (local.get $pos) (i32.const 101))\n\
             \x20   (i32.store8 offset=8 (local.get $pos) (i32.const 93))\n\
             \x20   (i32.store8 offset=9 (local.get $pos) (i32.const 32))\n\
             \x20   (i32.store (i32.const 0) (local.get $pos))\n\
             \x20   (i32.store (i32.const 4) (i32.sub (i32.const 4129) (local.get $pos)))\n\
             \x20   (drop (call $wasi_fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8)))\n\
             \x20 )\n",
        );
    }

    if uses.fd_write {
        let (t_off, t_len) = str_map.get("[console] true").copied().unwrap_or((64, 15));
        let (f_off, f_len) = str_map.get("[console] false").copied().unwrap_or((64, 16));
        out.push_str(&format!(
            "  (func $wasi_print_bool (param $val i64)\n\
             \x20   (if (i64.ne (local.get $val) (i64.const 0))\n\
             \x20     (then (i32.store (i32.const 0) (i32.const {t_off})) (i32.store (i32.const 4) (i32.const {t_len})))\n\
             \x20     (else (i32.store (i32.const 0) (i32.const {f_off})) (i32.store (i32.const 4) (i32.const {f_len}))))\n\
             \x20   (drop (call $wasi_fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8)))\n\
             \x20 )\n"
        ));
    }

    if uses.fd_write {
        out.push_str(
            "  (func $wasi_print_i64 (param $val i64)\n\
             \x20   (local $pos i32) (local $neg i32) (local $n i64) (local $d i32) (local $len i32)\n\
             \x20   (local.set $pos (i32.const 4128))\n\
             \x20   (i32.store8 (i32.const 4128) (i32.const 10))\n\
             \x20   (local.set $n (local.get $val))\n\
             \x20   (if (i64.lt_s (local.get $n) (i64.const 0))\n\
             \x20     (then (local.set $neg (i32.const 1)) (local.set $n (i64.sub (i64.const 0) (local.get $n)))))\n\
             \x20   (if (i64.eqz (local.get $n))\n\
             \x20     (then (local.set $pos (i32.sub (local.get $pos) (i32.const 1)))\n\
             \x20           (i32.store8 (local.get $pos) (i32.const 48)))\n\
             \x20     (else (block $done (loop $lp\n\
             \x20       (br_if $done (i64.eqz (local.get $n)))\n\
             \x20       (local.set $d (i32.wrap_i64 (i64.rem_u (local.get $n) (i64.const 10))))\n\
             \x20       (local.set $n (i64.div_u (local.get $n) (i64.const 10)))\n\
             \x20       (local.set $pos (i32.sub (local.get $pos) (i32.const 1)))\n\
             \x20       (i32.store8 (local.get $pos) (i32.add (local.get $d) (i32.const 48)))\n\
             \x20       (br $lp)))))\n\
             \x20   (if (local.get $neg)\n\
             \x20     (then (local.set $pos (i32.sub (local.get $pos) (i32.const 1)))\n\
             \x20           (i32.store8 (local.get $pos) (i32.const 45))))\n\
             \x20   (local.set $pos (i32.sub (local.get $pos) (i32.const 10)))\n\
             \x20   (i32.store8 offset=0 (local.get $pos) (i32.const 91))\n\
             \x20   (i32.store8 offset=1 (local.get $pos) (i32.const 99))\n\
             \x20   (i32.store8 offset=2 (local.get $pos) (i32.const 111))\n\
             \x20   (i32.store8 offset=3 (local.get $pos) (i32.const 110))\n\
             \x20   (i32.store8 offset=4 (local.get $pos) (i32.const 115))\n\
             \x20   (i32.store8 offset=5 (local.get $pos) (i32.const 111))\n\
             \x20   (i32.store8 offset=6 (local.get $pos) (i32.const 108))\n\
             \x20   (i32.store8 offset=7 (local.get $pos) (i32.const 101))\n\
             \x20   (i32.store8 offset=8 (local.get $pos) (i32.const 93))\n\
             \x20   (i32.store8 offset=9 (local.get $pos) (i32.const 32))\n\
             \x20   (local.set $len (i32.sub (i32.const 4129) (local.get $pos)))\n\
             \x20   (i32.store (i32.const 0) (local.get $pos))\n\
             \x20   (i32.store (i32.const 4) (local.get $len))\n\
             \x20   (drop (call $wasi_fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8)))\n\
             \x20 )\n",
        );
    }

    if !exports.iter().any(|n| n == "_start") {
        let start_target = select_wasm_start_target(module);
        out.push_str("  (func $_start (export \"_start\")\n");
        if let Some((entry, _, has_ret, is_periodic)) = start_target {
            if is_periodic {
                out.push_str(
                    "    (local $ticks i64) (local $count i32) (local $bufsz i32) (local $idx i32) (local $p i32) (local $ch i32) (local $parsed i64) (local $ti i64)\n\
                     \x20   (local.set $ticks (i64.const 1))\n\
                     \x20   (if (i32.eqz (call $wasi_environ_sizes_get (i32.const 40) (i32.const 44)))\n\
                     \x20     (then\n\
                     \x20       (local.set $count (i32.load (i32.const 40)))\n\
                     \x20       (local.set $bufsz (i32.load (i32.const 44)))\n\
                     \x20       (if (i32.and (i32.and (i32.gt_s (local.get $count) (i32.const 0)) (i32.le_s (local.get $count) (i32.const 1024))) (i32.and (i32.ge_s (local.get $bufsz) (i32.const 0)) (i32.le_s (i32.add (i32.add (i32.const 16384) (i32.mul (local.get $count) (i32.const 4))) (local.get $bufsz)) (i32.const 65536))))\n\
                     \x20         (then\n\
                     \x20           (if (i32.eqz (call $wasi_environ_get (i32.const 16384) (i32.add (i32.const 16384) (i32.mul (local.get $count) (i32.const 4)))))\n\
                     \x20             (then\n\
                     \x20               (local.set $idx (i32.const 0))\n\
                     \x20               (block $env_done (loop $env_lp\n\
                     \x20                 (br_if $env_done (i32.ge_s (local.get $idx) (local.get $count)))\n\
                     \x20                 (local.set $p (i32.load (i32.add (i32.const 16384) (i32.mul (local.get $idx) (i32.const 4)))))\n\
                     \x20                 (block $next_env\n\
                     \x20                   (br_if $next_env (i32.ne (i32.load8_u offset=0 (local.get $p)) (i32.const 77)))\n\
                     \x20                   (br_if $next_env (i32.ne (i32.load8_u offset=1 (local.get $p)) (i32.const 85)))\n\
                     \x20                   (br_if $next_env (i32.ne (i32.load8_u offset=2 (local.get $p)) (i32.const 76)))\n\
                     \x20                   (br_if $next_env (i32.ne (i32.load8_u offset=3 (local.get $p)) (i32.const 75)))\n\
                     \x20                   (br_if $next_env (i32.ne (i32.load8_u offset=4 (local.get $p)) (i32.const 95)))\n\
                     \x20                   (br_if $next_env (i32.ne (i32.load8_u offset=5 (local.get $p)) (i32.const 84)))\n\
                     \x20                   (br_if $next_env (i32.ne (i32.load8_u offset=6 (local.get $p)) (i32.const 73)))\n\
                     \x20                   (br_if $next_env (i32.ne (i32.load8_u offset=7 (local.get $p)) (i32.const 67)))\n\
                     \x20                   (br_if $next_env (i32.ne (i32.load8_u offset=8 (local.get $p)) (i32.const 75)))\n\
                     \x20                   (br_if $next_env (i32.ne (i32.load8_u offset=9 (local.get $p)) (i32.const 83)))\n\
                     \x20                   (br_if $next_env (i32.ne (i32.load8_u offset=10 (local.get $p)) (i32.const 61)))\n\
                     \x20                   (local.set $p (i32.add (local.get $p) (i32.const 11)))\n\
                     \x20                   (local.set $parsed (i64.const 0))\n\
                     \x20                   (block $dig_done (loop $dig_lp\n\
                     \x20                     (local.set $ch (i32.load8_u (local.get $p)))\n\
                     \x20                     (br_if $dig_done (i32.or (i32.lt_s (local.get $ch) (i32.const 48)) (i32.gt_s (local.get $ch) (i32.const 57))))\n\
                     \x20                     (local.set $parsed (i64.add (i64.mul (local.get $parsed) (i64.const 10)) (i64.extend_i32_u (i32.sub (local.get $ch) (i32.const 48)))))\n\
                     \x20                     (local.set $p (i32.add (local.get $p) (i32.const 1)))\n\
                     \x20                     (br $dig_lp)))\n\
                     \x20                   (if (i64.gt_s (local.get $parsed) (i64.const 0))\n\
                     \x20                     (then (local.set $ticks (local.get $parsed)) (br $env_done))))\n\
                     \x20                 (local.set $idx (i32.add (local.get $idx) (i32.const 1)))\n\
                     \x20                 (br $env_lp))))))))\n\
                     \x20   (local.set $ti (i64.const 0))\n\
                     \x20   (block $run_done (loop $run_lp\n\
                     \x20     (br_if $run_done (i64.ge_s (local.get $ti) (local.get $ticks)))\n\
                     \x20     (global.set $__mulk_rt_ticks (i64.add (global.get $__mulk_rt_ticks) (i64.const 1)))\n",
                );
                if has_ret {
                    out.push_str(&format!("      (drop (call ${}))\n", entry));
                } else {
                    out.push_str(&format!("      (call ${})\n", entry));
                }
                out.push_str(
                    "      (local.set $ti (i64.add (local.get $ti) (i64.const 1)))\n\
                     \x20     (br $run_lp)))\n",
                );
            } else if has_ret {
                out.push_str(&format!("    (drop (call ${}))\n", entry));
            } else {
                out.push_str(&format!("    (call ${})\n", entry));
            }
        }
        out.push_str("  )\n");
    }

    if !str_data.is_empty() {
        let escaped: String = str_data
            .iter()
            .map(|&b| {
                if (0x20..=0x7e).contains(&b) && b != b'"' && b != b'\\' {
                    (b as char).to_string()
                } else {
                    format!("\\{:02x}", b)
                }
            })
            .collect();
        out.push_str(&format!("  (data (i32.const 64) \"{}\")\n", escaped));
    }

    out.push_str(")\n");
    Ok(out)
}

pub fn emit_wat_wasip3(module: &Module) -> String {
    try_emit_wat_wasip3(module)
        .unwrap_or_else(|errs| panic!("WAT backend error:\n{}", errs.join("\n")))
}

fn collect_fn_indices(module: &Module, base_idx: usize) -> HashMap<String, (usize, bool)> {
    let mut map = HashMap::new();
    let mut idx = base_idx;
    for item in &module.items {
        match item {
            Item::Func(f) => {
                map.insert(f.name.clone(), (idx, f.return_type.is_some()));
                idx += 1;
            }
            Item::Task(t) => {
                map.insert(t.name.clone(), (idx, false));
                idx += 1;
            }
            _ => {}
        }
    }
    map
}

fn collect_wasi_strings_in_block(
    block: &Block,
    data: &mut Vec<u8>,
    map: &mut HashMap<String, (u32, u32)>,
    str_vars: &mut HashMap<String, String>,
) {
    for stmt in &block.stmts {
        match stmt {
            Stmt::Let { name, value, .. } => {
                if let ExprKind::String(s) = &value.kind {
                    str_vars.insert(name.clone(), s.clone());
                }
            }
            Stmt::Send { target, value, .. } => {
                if matches!(&target.kind, ExprKind::Ident(id) if id == "console" || id == "stdout") {
                    let resolved = match &value.kind {
                        ExprKind::String(s) => Some(s.clone()),
                        ExprKind::Ident(v) => str_vars.get(v).cloned(),
                        _ => None,
                    };
                    if let Some(s) = resolved {
                        if let std::collections::hash_map::Entry::Vacant(e) = map.entry(s.clone()) {
                            let off = 64u32 + (data.len() as u32);
                            data.extend_from_slice(s.as_bytes());
                            data.push(b'\n');
                            let len = (s.len() + 1) as u32;
                            e.insert((off, len));
                        }
                    }
                }
            }
            Stmt::If { then_block, else_block, .. } => {
                collect_wasi_strings_in_block(then_block, data, map, str_vars);
                if let Some(eb) = else_block {
                    collect_wasi_strings_in_block(eb, data, map, str_vars);
                }
            }
            Stmt::While { body, .. }
            | Stmt::For { body, .. }
            | Stmt::ForEach { body, .. }
            | Stmt::Block(body)
            | Stmt::Structured { body, .. }
            | Stmt::Cleanup { body, .. } => {
                collect_wasi_strings_in_block(body, data, map, str_vars);
            }
            _ => {}
        }
    }
}

fn collect_wasi_strings(module: &Module) -> (Vec<u8>, HashMap<String, (u32, u32)>) {
    let mut data = Vec::new();
    let mut map = HashMap::new();
    let mut str_vars = HashMap::new();
    for item in &module.items {
        match item {
            Item::Func(f) => collect_wasi_strings_in_block(&f.body, &mut data, &mut map, &mut str_vars),
            Item::Task(t) => collect_wasi_strings_in_block(&t.body, &mut data, &mut map, &mut str_vars),
            _ => {}
        }
    }
    (data, map)
}

struct WatEmitCtx<'a> {
    fns: &'a HashMap<String, (usize, bool)>,
    wasi_strs: &'a HashMap<String, (u32, u32)>,
    enums: &'a HashMap<String, Vec<String>>,
    enum_variants: &'a HashMap<String, usize>,
    bool_fns: &'a HashSet<String>,
    str_fns: &'a HashSet<String>,
    str_vars: HashMap<String, String>,
    dyn_str_vars: HashSet<String>,
    bool_vars: HashSet<String>,
    locals: HashMap<String, usize>,
    extra: Vec<String>,
    out: &'a mut Vec<String>,
    errors: &'a mut Vec<String>,
}

impl<'a> WatEmitCtx<'a> {
    fn ensure_local(&mut self, name: &str) {
        if !self.locals.contains_key(name) {
            let id = self.locals.len();
            self.locals.insert(name.to_string(), id);
            self.extra.push(name.to_string());
        }
    }

    fn err(&mut self, line: usize, what: &str) {
        self.errors.push(format!(
            "error[E0801]: WASM backend does not support {} (line {})",
            what, line
        ));
    }
}

fn emit_wat_block(block: &Block, ctx: &mut WatEmitCtx<'_>, indent: usize) {
    let pad = " ".repeat(indent);
    for st in &block.stmts {
        match st {
            Stmt::Let { name, ty, value, .. } => {
                match &value.kind {
                    ExprKind::String(s) => {
                        ctx.str_vars.insert(name.clone(), s.clone());
                        ctx.dyn_str_vars.remove(name);
                    }
                    ExprKind::Ident(v) if ctx.str_vars.contains_key(v) => {
                        if let Some(s) = ctx.str_vars.get(v).cloned() {
                            ctx.str_vars.insert(name.clone(), s);
                        }
                        ctx.dyn_str_vars.remove(name);
                    }
                    _ => {
                        ctx.str_vars.remove(name);
                        if is_str_type(ty.as_ref()) || is_str_expr(value, &ctx.dyn_str_vars, ctx.str_fns) {
                            ctx.dyn_str_vars.insert(name.clone());
                        } else {
                            ctx.dyn_str_vars.remove(name);
                        }
                    }
                }
                if is_bool_type(ty.as_ref()) || is_bool_expr(value, &ctx.bool_vars, ctx.bool_fns) {
                    ctx.bool_vars.insert(name.clone());
                } else {
                    ctx.bool_vars.remove(name);
                }
                ctx.ensure_local(name);
                if matches!(&value.kind, ExprKind::String(_)) {
                    ctx.out.push(format!("{}i64.const 0", pad));
                } else {
                    emit_wat_expr(value, ctx, indent);
                }
                ctx.out.push(format!("{}local.set ${}", pad, name));
            }
            Stmt::Assign { target, value, span } => {
                if let ExprKind::Ident(n) = &target.kind {
                    ctx.ensure_local(n);
                    emit_wat_expr(value, ctx, indent);
                    ctx.out.push(format!("{}local.set ${}", pad, n));
                } else {
                    ctx.err(span.line, "non-variable assignment target");
                }
            }
            Stmt::Return { value: Some(v), .. } => {
                emit_wat_expr(v, ctx, indent);
                ctx.out.push(format!("{}return", pad));
            }
            Stmt::Return { value: None, .. } => ctx.out.push(format!("{}return", pad)),
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                emit_wat_expr(cond, ctx, indent);
                ctx.out.push(format!("{}i64.eqz", pad));
                ctx.out.push(format!("{}i32.eqz", pad));
                ctx.out.push(format!("{}if", pad));
                emit_wat_block(then_block, ctx, indent + 2);
                if let Some(eb) = else_block {
                    ctx.out.push(format!("{}else", pad));
                    emit_wat_block(eb, ctx, indent + 2);
                }
                ctx.out.push(format!("{}end", pad));
            }
            Stmt::While { cond, body, .. } => {
                ctx.out.push(format!("{}block $brk", pad));
                ctx.out.push(format!("{}  loop $cont", pad));
                emit_wat_expr(cond, ctx, indent + 4);
                ctx.out.push(format!("{}    i64.eqz", pad));
                ctx.out.push(format!("{}    br_if $brk", pad));
                emit_wat_block(body, ctx, indent + 4);
                ctx.out.push(format!("{}    br $cont", pad));
                ctx.out.push(format!("{}  end", pad));
                ctx.out.push(format!("{}end", pad));
            }
            Stmt::ForEach { span, .. } => {
                ctx.err(span.line, "`for .. in` iteration");
            }
            Stmt::For {
                var,
                start,
                end,
                inclusive,
                body,
                ..
            } => {
                ctx.ensure_local(var);
                emit_wat_expr(start, ctx, indent);
                ctx.out.push(format!("{}local.set ${}", pad, var));
                ctx.out.push(format!("{}block $brk", pad));
                ctx.out.push(format!("{}  loop $cont", pad));
                ctx.out.push(format!("{}    local.get ${}", pad, var));
                emit_wat_expr(end, ctx, indent + 4);
                ctx.out.push(format!(
                    "{}    {}",
                    pad,
                    if *inclusive { "i64.gt_s" } else { "i64.ge_s" }
                ));
                ctx.out.push(format!("{}    br_if $brk", pad));
                emit_wat_block(body, ctx, indent + 4);
                ctx.out.push(format!("{}    local.get ${}", pad, var));
                ctx.out.push(format!("{}    i64.const 1", pad));
                ctx.out.push(format!("{}    i64.add", pad));
                ctx.out.push(format!("{}    local.set ${}", pad, var));
                ctx.out.push(format!("{}    br $cont", pad));
                ctx.out.push(format!("{}  end", pad));
                ctx.out.push(format!("{}end", pad));
            }
            Stmt::Break { .. } => ctx.out.push(format!("{}br $brk", pad)),
            Stmt::Continue { .. } => ctx.out.push(format!("{}br $cont", pad)),
            Stmt::Block(b) => emit_wat_block(b, ctx, indent),
            Stmt::Structured { kind, body, span, .. } => {
                if *kind == ConcurrencyKind::Within {
                    emit_wat_block(body, ctx, indent);
                } else {
                    ctx.err(span.line, &format!("structured concurrency `{:?}`", kind));
                }
            }
            Stmt::Cleanup { span, .. } => {
                ctx.err(span.line, "`defer`/`cleanup` blocks");
            }
            Stmt::IfLet { span, .. } => {
                ctx.err(span.line, "`if let` optional binding");
            }
            Stmt::Expr { expr, .. } => {
                if let ExprKind::Call { callee, .. } = &expr.kind {
                    if let ExprKind::Ident(n) = &callee.kind {
                        if let Some((_, has_ret)) = ctx.fns.get(n) {
                            emit_wat_expr(expr, ctx, indent);
                            if *has_ret {
                                ctx.out.push(format!("{}drop", pad));
                            }
                            continue;
                        }
                    }
                }
                emit_wat_expr(expr, ctx, indent);
                ctx.out.push(format!("{}drop", pad));
            }
            Stmt::Send { target, value, span } => {
                if let ExprKind::Ident(id) = &target.kind {
                    if id == "console" || id == "stdout" {
                        let resolved = match &value.kind {
                            ExprKind::String(s) => Some(s.as_str()),
                            ExprKind::Ident(v) => ctx.str_vars.get(v).map(|s| s.as_str()),
                            _ => None,
                        };
                        if let Some(s) = resolved {
                            if let Some(&(off, len)) = ctx.wasi_strs.get(s) {
                                ctx.out.push(format!("{}i32.const 0", pad));
                                ctx.out.push(format!("{}i32.const {}", pad, off));
                                ctx.out.push(format!("{}i32.store", pad));
                                ctx.out.push(format!("{}i32.const 4", pad));
                                ctx.out.push(format!("{}i32.const {}", pad, len));
                                ctx.out.push(format!("{}i32.store", pad));
                                ctx.out.push(format!("{}i32.const 1", pad));
                                ctx.out.push(format!("{}i32.const 0", pad));
                                ctx.out.push(format!("{}i32.const 1", pad));
                                ctx.out.push(format!("{}i32.const 8", pad));
                                ctx.out.push(format!("{}call $wasi_fd_write", pad));
                                ctx.out.push(format!("{}drop", pad));
                            } else {
                                ctx.err(span.line, "unregistered console string literal");
                            }
                        } else if is_str_expr(value, &ctx.dyn_str_vars, ctx.str_fns) {
                            ctx.err(span.line, "printing non-literal runtime `str` in WASM");
                        } else if is_bool_expr(value, &ctx.bool_vars, ctx.bool_fns) {
                            emit_wat_expr(value, ctx, indent);
                            ctx.out.push(format!("{}call $wasi_print_bool", pad));
                        } else {
                            emit_wat_expr(value, ctx, indent);
                            ctx.out.push(format!("{}call $wasi_print_i64", pad));
                        }
                    } else {
                        ctx.err(span.line, &format!("`send ... to {}`", id));
                    }
                } else {
                    ctx.err(span.line, "`send` to non-console target");
                }
            }
        }
    }
}

fn emit_wat_expr(expr: &Expr, ctx: &mut WatEmitCtx<'_>, indent: usize) {
    let pad = " ".repeat(indent);
    match &expr.kind {
        ExprKind::Int { raw, unit } => {
            if let Some(u) = unit {
                ctx.err(expr.span.line, &format!("SI unit literal `{}`", u));
                ctx.out.push(format!("{}i64.const 0", pad));
                return;
            }
            if let Ok(v) = raw.replace('_', "").parse::<i64>() {
                ctx.out.push(format!("{}i64.const {}", pad, v));
            } else {
                ctx.err(expr.span.line, &format!("integer literal `{}` outside i64 range", raw));
                ctx.out.push(format!("{}i64.const 0", pad));
            }
        }
        ExprKind::Bool(b) => ctx.out.push(format!("{}i64.const {}", pad, if *b { 1 } else { 0 })),
        ExprKind::Ident(s) => {
            if ctx.locals.contains_key(s) {
                ctx.out.push(format!("{}local.get ${}", pad, s));
            } else if let Some(&vidx) = ctx.enum_variants.get(s) {
                ctx.out.push(format!("{}i64.const {}", pad, vidx));
            } else {
                ctx.err(expr.span.line, &format!("undefined identifier `{}`", s));
                ctx.out.push(format!("{}i64.const 0", pad));
            }
        }
        ExprKind::LeadingDot(vname) => {
            if let Some(&vidx) = ctx.enum_variants.get(vname) {
                ctx.out.push(format!("{}i64.const {}", pad, vidx));
            } else {
                ctx.err(expr.span.line, &format!("unresolved enum variant `.{}`", vname));
                ctx.out.push(format!("{}i64.const 0", pad));
            }
        }
        ExprKind::Member { target, member } => {
            if let ExprKind::Ident(en) = &target.kind {
                if let Some(vs) = ctx.enums.get(en) {
                    if let Some(vidx) = vs.iter().position(|v| v == member) {
                        ctx.out.push(format!("{}i64.const {}", pad, vidx));
                        return;
                    }
                }
            }
            ctx.err(expr.span.line, &format!("member access `.{}`", member));
            ctx.out.push(format!("{}i64.const 0", pad));
        }
        ExprKind::Match { subject, arms } => {
            ctx.ensure_local("__match_sub");
            emit_wat_expr(subject, ctx, indent);
            ctx.out.push(format!("{}local.set $__match_sub", pad));
            let mut opened = 0usize;
            let mut has_default = false;
            for (i, arm) in arms.iter().enumerate() {
                if arm.pattern == "_" {
                    has_default = true;
                    if opened > 0 {
                        emit_wat_expr(&arm.body, ctx, indent + opened * 2);
                    } else {
                        emit_wat_expr(&arm.body, ctx, indent);
                    }
                    break;
                }
                let leaf = arm.pattern.rsplit('.').next().unwrap_or(arm.pattern.as_str());
                let vidx = if let Some(&idx) = ctx
                    .enum_variants
                    .get(&arm.pattern)
                    .or_else(|| ctx.enum_variants.get(leaf))
                {
                    idx as i64
                } else if let Ok(n) = arm.pattern.parse::<i64>() {
                    n
                } else {
                    ctx.err(expr.span.line, &format!("match pattern `{}`", arm.pattern));
                    ctx.out.push(format!("{}i64.const 0", pad));
                    return;
                };
                if !arm.bindings.is_empty() {
                    ctx.err(expr.span.line, "payload bindings in WASM `match`");
                }
                let p = " ".repeat(indent + i * 2);
                ctx.out.push(format!("{}local.get $__match_sub", p));
                ctx.out.push(format!("{}i64.const {}", p, vidx));
                ctx.out.push(format!("{}i64.eq", p));
                ctx.out.push(format!("{}if (result i64)", p));
                emit_wat_expr(&arm.body, ctx, indent + (i + 1) * 2);
                ctx.out.push(format!("{}else", p));
                opened += 1;
            }
            if !has_default && opened > 0 {
                let p = " ".repeat(indent + opened * 2);
                ctx.out.push(format!("{}unreachable", p));
                ctx.out.push(format!("{}i64.const 0", p));
            }
            for k in (0..opened).rev() {
                let p = " ".repeat(indent + k * 2);
                ctx.out.push(format!("{}end", p));
            }
        }
        ExprKind::IfExpr {
            cond,
            then_expr,
            else_expr,
        } => {
            emit_wat_expr(cond, ctx, indent);
            ctx.out.push(format!("{}i64.eqz", pad));
            ctx.out.push(format!("{}i32.eqz", pad));
            ctx.out.push(format!("{}if (result i64)", pad));
            emit_wat_expr(then_expr, ctx, indent + 2);
            ctx.out.push(format!("{}else", pad));
            emit_wat_expr(else_expr, ctx, indent + 2);
            ctx.out.push(format!("{}end", pad));
        }
        ExprKind::Paren(inner) | ExprKind::Ownership { expr: inner, .. } | ExprKind::Secret(inner) => {
            emit_wat_expr(inner, ctx, indent);
        }
        ExprKind::Unary { op, expr: inner } => match op {
            UnaryOp::Neg => {
                ctx.ensure_local("__ovf_b");
                emit_wat_expr(inner, ctx, indent);
                ctx.out.push(format!("{}local.set $__ovf_b", pad));
                ctx.out.push(format!("{}local.get $__ovf_b", pad));
                ctx.out.push(format!("{}i64.const -9223372036854775808", pad));
                ctx.out.push(format!("{}i64.eq", pad));
                ctx.out.push(format!("{}if\n{}  unreachable\n{}end", pad, pad, pad));
                ctx.out.push(format!("{}i64.const 0", pad));
                ctx.out.push(format!("{}local.get $__ovf_b", pad));
                ctx.out.push(format!("{}i64.sub", pad));
            }
            UnaryOp::Not => {
                emit_wat_expr(inner, ctx, indent);
                ctx.out.push(format!("{}i64.eqz", pad));
                ctx.out.push(format!("{}i64.extend_i32_u", pad));
            }
        },
        ExprKind::Binary { op, left, right } => {
            emit_wat_expr(left, ctx, indent);
            emit_wat_expr(right, ctx, indent);
            match op {
                BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul => {
                    ctx.ensure_local("__ovf_a");
                    ctx.ensure_local("__ovf_b");
                    ctx.ensure_local("__ovf_r");
                    ctx.out.push(format!("{}local.set $__ovf_b", pad));
                    ctx.out.push(format!("{}local.set $__ovf_a", pad));
                    match op {
                        BinaryOp::Add => {
                            ctx.out.push(format!(
                                "{pad}local.get $__ovf_a\n{pad}local.get $__ovf_b\n{pad}i64.add\n{pad}local.set $__ovf_r\n\
                                 {pad}local.get $__ovf_r\n{pad}local.get $__ovf_a\n{pad}i64.xor\n\
                                 {pad}local.get $__ovf_r\n{pad}local.get $__ovf_b\n{pad}i64.xor\n\
                                 {pad}i64.and\n{pad}i64.const 0\n{pad}i64.lt_s\n\
                                 {pad}if\n{pad}  unreachable\n{pad}end\n{pad}local.get $__ovf_r"
                            ));
                        }
                        BinaryOp::Sub => {
                            ctx.out.push(format!(
                                "{pad}local.get $__ovf_a\n{pad}local.get $__ovf_b\n{pad}i64.sub\n{pad}local.set $__ovf_r\n\
                                 {pad}local.get $__ovf_a\n{pad}local.get $__ovf_b\n{pad}i64.xor\n\
                                 {pad}local.get $__ovf_a\n{pad}local.get $__ovf_r\n{pad}i64.xor\n\
                                 {pad}i64.and\n{pad}i64.const 0\n{pad}i64.lt_s\n\
                                 {pad}if\n{pad}  unreachable\n{pad}end\n{pad}local.get $__ovf_r"
                            ));
                        }
                        BinaryOp::Mul => {
                            ctx.out.push(format!(
                                "{pad}local.get $__ovf_a\n{pad}local.get $__ovf_b\n{pad}i64.mul\n{pad}local.set $__ovf_r\n\
                                 {pad}local.get $__ovf_b\n{pad}i64.const 0\n{pad}i64.ne\n{pad}if\n\
                                 {pad}  local.get $__ovf_b\n{pad}  i64.const -1\n{pad}  i64.eq\n{pad}  if\n\
                                 {pad}    local.get $__ovf_a\n{pad}    i64.const -9223372036854775808\n{pad}    i64.eq\n{pad}    if\n{pad}      unreachable\n{pad}    end\n\
                                 {pad}  else\n\
                                 {pad}    local.get $__ovf_r\n{pad}    local.get $__ovf_b\n{pad}    i64.div_s\n{pad}    local.get $__ovf_a\n{pad}    i64.ne\n{pad}    if\n{pad}      unreachable\n{pad}    end\n\
                                 {pad}  end\n{pad}end\n{pad}local.get $__ovf_r"
                            ));
                        }
                        _ => {}
                    }
                }
                BinaryOp::Div => ctx.out.push(format!("{}i64.div_s", pad)),
                BinaryOp::Mod => ctx.out.push(format!("{}i64.rem_s", pad)),
                BinaryOp::Eq => ctx.out.push(format!("{}i64.eq\n{}i64.extend_i32_u", pad, pad)),
                BinaryOp::Ne => ctx.out.push(format!("{}i64.ne\n{}i64.extend_i32_u", pad, pad)),
                BinaryOp::Lt => ctx.out.push(format!("{}i64.lt_s\n{}i64.extend_i32_u", pad, pad)),
                BinaryOp::Le => ctx.out.push(format!("{}i64.le_s\n{}i64.extend_i32_u", pad, pad)),
                BinaryOp::Gt => ctx.out.push(format!("{}i64.gt_s\n{}i64.extend_i32_u", pad, pad)),
                BinaryOp::Ge => ctx.out.push(format!("{}i64.ge_s\n{}i64.extend_i32_u", pad, pad)),
                BinaryOp::And | BinaryOp::Or => {
                    ctx.ensure_local("__ovf_a");
                    ctx.ensure_local("__ovf_b");
                    ctx.out.push(format!(
                        "{pad}i64.const 0\n{pad}i64.ne\n{pad}local.set $__ovf_b\n\
                         {pad}i64.const 0\n{pad}i64.ne\n{pad}local.get $__ovf_b\n\
                         {pad}{}\n{pad}i64.extend_i32_u",
                        if *op == BinaryOp::And { "i32.and" } else { "i32.or" }
                    ));
                }
            }
        }
        ExprKind::Call { callee, args } => {
            if let ExprKind::Ident(n) = &callee.kind {
                if n == "monotonicNs" && args.is_empty() {
                    ctx.out.push(format!("{}i32.const 1", pad));
                    ctx.out.push(format!("{}i64.const 0", pad));
                    ctx.out.push(format!("{}i32.const 16", pad));
                    ctx.out.push(format!("{}call $wasi_clock_time_get", pad));
                    ctx.out.push(format!("{}drop", pad));
                    ctx.out.push(format!("{}i32.const 16", pad));
                    ctx.out.push(format!("{}i64.load", pad));
                    return;
                }
                if (n == "csprngU64" || n == "randomU64") && args.is_empty() {
                    ctx.out.push(format!("{}i32.const 24", pad));
                    ctx.out.push(format!("{}i32.const 8", pad));
                    ctx.out.push(format!("{}call $wasi_random_get", pad));
                    ctx.out.push(format!("{}drop", pad));
                    ctx.out.push(format!("{}i32.const 24", pad));
                    ctx.out.push(format!("{}i64.load", pad));
                    return;
                }
                if (n == "osArgsCount" || n == "osArgCount" || n == "argsCount") && args.is_empty() {
                    ctx.out.push(format!("{}i32.const 32", pad));
                    ctx.out.push(format!("{}i32.const 36", pad));
                    ctx.out.push(format!("{}call $wasi_args_sizes_get", pad));
                    ctx.out.push(format!("{}drop", pad));
                    ctx.out.push(format!("{}i32.const 32", pad));
                    ctx.out.push(format!("{}i64.load32_u", pad));
                    return;
                }
                if (n == "osEnvCount" || n == "envCount") && args.is_empty() {
                    ctx.out.push(format!("{}i32.const 40", pad));
                    ctx.out.push(format!("{}i32.const 44", pad));
                    ctx.out.push(format!("{}call $wasi_environ_sizes_get", pad));
                    ctx.out.push(format!("{}drop", pad));
                    ctx.out.push(format!("{}i32.const 40", pad));
                    ctx.out.push(format!("{}i64.load32_u", pad));
                    return;
                }
                if n == "rtTicks" && args.is_empty() {
                    ctx.out.push(format!("{}global.get $__mulk_rt_ticks", pad));
                    return;
                }
                if n == "httpGetStatus" || n == "httpPostJson" {
                    ctx.out.push(format!("{}i32.const 48", pad));
                    ctx.out.push(format!("{}i32.const 0", pad));
                    ctx.out.push(format!("{}call $wasi_http_handle", pad));
                    ctx.out.push(format!("{}i64.extend_i32_s", pad));
                    return;
                }
                if n == "tcpConnect" {
                    ctx.out.push(format!("{}i32.const 48", pad));
                    if args.len() >= 2 {
                        emit_wat_expr(&args[1].value, ctx, indent);
                        ctx.out.push(format!("{}i32.wrap_i64", pad));
                    } else {
                        ctx.out.push(format!("{}i32.const 80", pad));
                    }
                    ctx.out.push(format!("{}i32.const 56", pad));
                    ctx.out.push(format!("{}call $wasi_tcp_connect", pad));
                    ctx.out.push(format!("{}i64.extend_i32_s", pad));
                    return;
                }
                if ctx.fns.contains_key(n) {
                    for a in args {
                        emit_wat_expr(&a.value, ctx, indent);
                    }
                    ctx.out.push(format!("{}call ${}", pad, n));
                    return;
                }
                ctx.err(expr.span.line, &format!("call to `{}`", n));
            } else {
                ctx.err(expr.span.line, "method/indirect call");
            }
            ctx.out.push(format!("{}i64.const 0", pad));
        }
        other => {
            let desc = match other {
                ExprKind::Float { .. } => "floating-point arithmetic",
                ExprKind::String(_) => "dynamic string values outside static `console` output",
                ExprKind::List(_) => "list/array literals",
                ExprKind::RecordLit { .. } => "record literals",
                ExprKind::Index { .. } => "indexing expressions",
                ExprKind::Closure { .. } => "closures",
                ExprKind::Block(_) => "block expressions",
                ExprKind::OptionalChain { .. } | ExprKind::Coalesce { .. } | ExprKind::OrFail { .. } => {
                    "optional/error operators"
                }
                ExprKind::Latest { .. } => "`latest ... or` expressions",
                _ => "expression kind",
            };
            ctx.err(expr.span.line, desc);
            ctx.out.push(format!("{}i64.const 0", pad));
        }
    }
}

/// Emits a valid WebAssembly v1 binary module (`\0asm\x01\0\0\0`) targeting `wasm32-wasip3`.
/// Compiles functions/tasks (`params`, locals, arithmetic, `if`/`else`, `for`/`while`, `return`, `call`) plus WASI `_start`.
pub fn try_emit_wasm_wasip3(module: &Module) -> Result<Vec<u8>, Vec<String>> {
    let ir = verify_backend_ir(module, &[], Some("wasm32-wasip3"));
    let ssa = lower_and_verify_ssa(module, &[], &ir)?;
    let _ = &ir.tasks;

    let mut wasm = vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
    let (mut wasi_data, mut wasi_strs) = collect_wasi_strings(module);
    let mut uses = collect_wasi_uses(module, !wasi_strs.is_empty());
    let mut needs_alloc = false;
    let mut needs_f64_print = false;
    ssa_collect_wasi_needs(
        &ssa,
        &mut wasi_data,
        &mut wasi_strs,
        &mut uses,
        &mut needs_alloc,
        &mut needs_f64_print,
    );
    let (slots, import_offset) = assign_wasi_slots(uses);
    let fn_indices = collect_fn_indices(module, import_offset);
    let closure_helpers: HashSet<String> = ssa
        .funcs
        .iter()
        .filter(|(_, sf)| sf.is_closure)
        .map(|(nm, _)| nm.clone())
        .collect();
    let mut ssa_closure_fns: Vec<&SsaFunction> = ssa
        .funcs
        .values()
        .filter(|sf| sf.is_closure && is_wasm_ssa_eligible(sf, &fn_indices, &closure_helpers))
        .collect();
    ssa_closure_fns.sort_by(|a, b| a.name.cmp(&b.name));
    let mut closure_table: HashMap<String, usize> = HashMap::new();
    for (ti, sf) in ssa_closure_fns.iter().enumerate() {
        closure_table.insert(sf.name.clone(), ti);
    }
    let (wasm_enums, wasm_enum_variants, mut errors) = collect_wasm_enums(module);
    let bool_fns: HashSet<String> = module
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Func(f) if is_bool_type(f.return_type.as_ref()) => Some(f.name.clone()),
            _ => None,
        })
        .collect();
    let str_fns: HashSet<String> = module
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Func(f) if is_str_type(f.return_type.as_ref()) => Some(f.name.clone()),
            _ => None,
        })
        .collect();
    if uses.fd_write {
        for bs in ["[console] true", "[console] false"] {
            if !wasi_strs.contains_key(bs) {
                let off = 64u32 + (wasi_data.len() as u32);
                wasi_data.extend_from_slice(bs.as_bytes());
                wasi_data.push(b'\n');
                wasi_strs.insert(bs.to_string(), (off, (bs.len() + 1) as u32));
            }
        }
    }
    let has_wasi_io = !wasi_data.is_empty();

    enum WasmUnit<'a> {
        Func(&'a FuncDecl),
        Task(&'a mulk_ast::TaskDecl),
        EmptyStart,
    }

    let mut units: Vec<WasmUnit> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for item in &module.items {
        match item {
            Item::Func(f) => {
                names.push(f.name.clone());
                units.push(WasmUnit::Func(f));
            }
            Item::Task(t) => {
                names.push(t.name.clone());
                units.push(WasmUnit::Task(t));
            }
            Item::Impl(im) => {
                errors.push(format!(
                    "error[E0801]: WASM backend does not support `impl {}` methods (line {})",
                    im.target.name, im.span.line
                ));
            }
            _ => {}
        }
    }
    if units.is_empty() {
        names.push("_start".to_string());
        units.push(WasmUnit::EmptyStart);
    }

    // Build deduplicated Type table `(params, results)`
    let mut type_sigs: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut type_map: HashMap<(Vec<u8>, Vec<u8>), u64> = HashMap::new();
    let mut intern_raw_sig = |params: Vec<u8>, results: Vec<u8>| -> u64 {
        let key = (params, results);
        if let Some(&idx) = type_map.get(&key) {
            return idx;
        }
        let idx = type_sigs.len() as u64;
        type_sigs.push(key.clone());
        type_map.insert(key, idx);
        idx
    };

    let void_sig = intern_raw_sig(vec![], vec![]);
    let mut fn_type_ids = Vec::with_capacity(units.len());
    for u in &units {
        match u {
            WasmUnit::Func(f) => fn_type_ids.push(intern_raw_sig(
                vec![0x7e; f.params.len()],
                if f.return_type.is_some() { vec![0x7e] } else { vec![] },
            )),
            WasmUnit::Task(_) | WasmUnit::EmptyStart => fn_type_ids.push(void_sig),
        }
    }

    let has_print_i64 = uses.fd_write;
    let has_print_bool = uses.fd_write;
    let has_print_f64 = uses.fd_write && needs_f64_print;
    let sig_i64_to_void = if has_print_i64 {
        Some(intern_raw_sig(vec![0x7e], vec![]))
    } else {
        None
    };
    let sig_alloc = if needs_alloc {
        Some(intern_raw_sig(vec![0x7f], vec![0x7f]))
    } else {
        None
    };
    let mut closure_helper_type_ids = Vec::with_capacity(ssa_closure_fns.len());
    for sf in &ssa_closure_fns {
        closure_helper_type_ids.push(intern_raw_sig(
            vec![0x7e; 1 + sf.params.len()],
            if sf.ret_ty != SsaType::Void { vec![0x7e] } else { vec![] },
        ));
    }
    let mut closure_type_ids = Vec::with_capacity(ssa.closures.len());
    for cs in &ssa.closures {
        closure_type_ids.push(intern_raw_sig(
            vec![0x7e; 1 + cs.params.len()],
            if cs.ret_ty != SsaType::Void { vec![0x7e] } else { vec![] },
        ));
    }
    let sig_fd_write = if uses.fd_write {
        Some(intern_raw_sig(vec![0x7f, 0x7f, 0x7f, 0x7f], vec![0x7f]))
    } else {
        None
    };
    let sig_clock = if uses.clock {
        Some(intern_raw_sig(vec![0x7f, 0x7e, 0x7f], vec![0x7f]))
    } else {
        None
    };
    let sig_i32_i32_to_i32 =
        if uses.random || uses.args || uses.environ || uses.environ_get || uses.http {
            Some(intern_raw_sig(vec![0x7f, 0x7f], vec![0x7f]))
        } else {
            None
        };
    let sig_i32_3_to_i32 = if uses.sockets {
        Some(intern_raw_sig(vec![0x7f, 0x7f, 0x7f], vec![0x7f]))
    } else {
        None
    };

    // Section 1: Type
    let mut type_sec = Vec::new();
    push_uleb(&mut type_sec, type_sigs.len() as u64);
    for (ps, rs) in &type_sigs {
        type_sec.push(0x60);
        push_uleb(&mut type_sec, ps.len() as u64);
        type_sec.extend_from_slice(ps);
        push_uleb(&mut type_sec, rs.len() as u64);
        type_sec.extend_from_slice(rs);
    }
    emit_wasm_section(&mut wasm, 1, &type_sec);

    // Section 2: Import (`wasi_snapshot_preview1` + WASI Preview 2/3 WIT `wasi:http`/`wasi:sockets`)
    let imp_count = uses.count();
    if imp_count > 0 {
        let mut imp_sec = Vec::new();
        push_uleb(&mut imp_sec, imp_count as u64);
        if let Some(sig) = sig_fd_write {
            push_wasm_str(&mut imp_sec, "wasi_snapshot_preview1");
            push_wasm_str(&mut imp_sec, "fd_write");
            imp_sec.push(0x00);
            push_uleb(&mut imp_sec, sig);
        }
        if let Some(sig) = sig_clock {
            push_wasm_str(&mut imp_sec, "wasi_snapshot_preview1");
            push_wasm_str(&mut imp_sec, "clock_time_get");
            imp_sec.push(0x00);
            push_uleb(&mut imp_sec, sig);
        }
        if uses.random {
            let sig = sig_i32_i32_to_i32.unwrap();
            push_wasm_str(&mut imp_sec, "wasi_snapshot_preview1");
            push_wasm_str(&mut imp_sec, "random_get");
            imp_sec.push(0x00);
            push_uleb(&mut imp_sec, sig);
        }
        if uses.args {
            let sig = sig_i32_i32_to_i32.unwrap();
            push_wasm_str(&mut imp_sec, "wasi_snapshot_preview1");
            push_wasm_str(&mut imp_sec, "args_sizes_get");
            imp_sec.push(0x00);
            push_uleb(&mut imp_sec, sig);
        }
        if uses.environ {
            let sig = sig_i32_i32_to_i32.unwrap();
            push_wasm_str(&mut imp_sec, "wasi_snapshot_preview1");
            push_wasm_str(&mut imp_sec, "environ_sizes_get");
            imp_sec.push(0x00);
            push_uleb(&mut imp_sec, sig);
        }
        if uses.environ_get {
            let sig = sig_i32_i32_to_i32.unwrap();
            push_wasm_str(&mut imp_sec, "wasi_snapshot_preview1");
            push_wasm_str(&mut imp_sec, "environ_get");
            imp_sec.push(0x00);
            push_uleb(&mut imp_sec, sig);
        }
        if uses.http {
            let sig = sig_i32_i32_to_i32.unwrap();
            push_wasm_str(&mut imp_sec, "wasi:http/outgoing-handler@0.2.0");
            push_wasm_str(&mut imp_sec, "handle");
            imp_sec.push(0x00);
            push_uleb(&mut imp_sec, sig);
        }
        if uses.sockets {
            let sig = sig_i32_3_to_i32.unwrap();
            push_wasm_str(&mut imp_sec, "wasi:sockets/tcp@0.2.0");
            push_wasm_str(&mut imp_sec, "start-connect");
            imp_sec.push(0x00);
            push_uleb(&mut imp_sec, sig);
        }
        emit_wasm_section(&mut wasm, 2, &imp_sec);
    }

    // Section 3: Function
    let has_explicit_start = names.iter().any(|n| n == "_start");
    let closure_base = import_offset + units.len();
    let user_and_cls_fns = units.len() + ssa_closure_fns.len();
    let start_fn_idx = closure_base + ssa_closure_fns.len();
    let user_and_start_fns = user_and_cls_fns + usize::from(!has_explicit_start);
    let mut next_internal_idx = import_offset + user_and_start_fns;
    let print_i64_fn_idx = if has_print_i64 {
        let i = next_internal_idx as u64;
        next_internal_idx += 1;
        Some(i)
    } else {
        None
    };
    let print_bool_fn_idx = if has_print_bool {
        let i = next_internal_idx as u64;
        next_internal_idx += 1;
        Some(i)
    } else {
        None
    };
    let print_f64_fn_idx = if has_print_f64 {
        let i = next_internal_idx as u64;
        next_internal_idx += 1;
        Some(i)
    } else {
        None
    };
    let alloc_fn_idx = if needs_alloc {
        let i = next_internal_idx as u64;
        next_internal_idx += 1;
        Some(i)
    } else {
        None
    };
    let total_fns = next_internal_idx - import_offset;
    let mut func_sec = Vec::new();
    push_uleb(&mut func_sec, total_fns as u64);
    for tid in &fn_type_ids {
        push_uleb(&mut func_sec, *tid);
    }
    for tid in &closure_helper_type_ids {
        push_uleb(&mut func_sec, *tid);
    }
    if !has_explicit_start {
        push_uleb(&mut func_sec, void_sig);
    }
    if let Some(psig) = sig_i64_to_void {
        push_uleb(&mut func_sec, psig);
        if has_print_bool {
            push_uleb(&mut func_sec, psig);
        }
        if has_print_f64 {
            push_uleb(&mut func_sec, psig);
        }
    }
    if let Some(asig) = sig_alloc {
        push_uleb(&mut func_sec, asig);
    }
    emit_wasm_section(&mut wasm, 3, &func_sec);

    // Section 4: Table (`funcref` for closure indirect calls)
    if !ssa_closure_fns.is_empty() {
        let mut tbl_sec = vec![0x01, 0x70, 0x00];
        push_uleb(&mut tbl_sec, ssa_closure_fns.len() as u64);
        emit_wasm_section(&mut wasm, 4, &tbl_sec);
    }

    // Section 5: Memory (1 x 64 KiB page for WASI linear I/O & scratchpad — grows dynamically on heap alloc)
    let has_mem = true;
    emit_wasm_section(&mut wasm, 5, &[0x01, 0x00, 0x01]);

    // Section 6: Global ($__mulk_rt_ticks: mut i64 = 0, $__mulk_heap_ptr: mut i32 = 65536)
    let mut glob_sec = vec![0x02, 0x7e, 0x01, 0x42, 0x00, 0x0b, 0x7f, 0x01, 0x41];
    push_sleb(&mut glob_sec, 65536);
    glob_sec.push(0x0b);
    emit_wasm_section(&mut wasm, 6, &glob_sec);

    // Section 7: Export
    let mut exp_sec = Vec::new();
    let exp_count = names.len() + usize::from(!has_explicit_start) + usize::from(has_mem);
    push_uleb(&mut exp_sec, exp_count as u64);
    for (idx, name) in names.iter().enumerate() {
        push_wasm_str(&mut exp_sec, name);
        exp_sec.push(0x00);
        push_uleb(&mut exp_sec, (idx + import_offset) as u64);
    }
    if !has_explicit_start {
        push_wasm_str(&mut exp_sec, "_start");
        exp_sec.push(0x00);
        push_uleb(&mut exp_sec, start_fn_idx as u64);
    }
    push_wasm_str(&mut exp_sec, "memory");
    exp_sec.extend_from_slice(&[0x02, 0x00]);
    emit_wasm_section(&mut wasm, 7, &exp_sec);

    // Section 9: Element (closure helper function indices in table 0)
    if !ssa_closure_fns.is_empty() {
        let mut elem_sec = vec![0x01, 0x00, 0x41, 0x00, 0x0b];
        push_uleb(&mut elem_sec, ssa_closure_fns.len() as u64);
        for i in 0..ssa_closure_fns.len() {
            push_uleb(&mut elem_sec, (closure_base + i) as u64);
        }
        emit_wasm_section(&mut wasm, 9, &elem_sec);
    }

    // Section 10: Code
    let ssa_ctx = SsaWasmCtx {
        ssa: &ssa,
        fns: &fn_indices,
        wasi_strs: &wasi_strs,
        closure_table: &closure_table,
        closure_type_ids: &closure_type_ids,
        print_i64_idx: print_i64_fn_idx,
        print_bool_idx: print_bool_fn_idx,
        print_f64_idx: print_f64_fn_idx,
        alloc_idx: alloc_fn_idx,
        fd_write_slot: slots.fd_write,
    };
    let mut code_sec = Vec::new();
    push_uleb(&mut code_sec, total_fns as u64);
    for u in &units {
        let body = match u {
            WasmUnit::Func(f) => {
                if let Some(ssa_fn) = ssa
                    .func(&f.name)
                    .filter(|sf| is_wasm_ssa_eligible(sf, &fn_indices, &closure_helpers))
                {
                    compile_ssa_wasm_body(ssa_fn, &ssa_ctx)
                } else {
                    validate_wasm_ast_sig(f, &wasm_enums, &mut errors);
                    let param_names: Vec<String> = f.params.iter().map(|p| p.name.clone()).collect();
                    let bool_p: Vec<String> = f
                        .params
                        .iter()
                        .filter(|p| is_bool_type(Some(&p.ty)))
                        .map(|p| p.name.clone())
                        .collect();
                    let str_p: Vec<String> = f
                        .params
                        .iter()
                        .filter(|p| is_str_type(Some(&p.ty)))
                        .map(|p| p.name.clone())
                        .collect();
                    compile_wasm_body(
                        &param_names,
                        &bool_p,
                        &str_p,
                        &f.body,
                        f.return_type.is_some(),
                        &fn_indices,
                        &wasi_strs,
                        &wasm_enums,
                        &wasm_enum_variants,
                        &bool_fns,
                        &str_fns,
                        &slots,
                        print_i64_fn_idx,
                        print_bool_fn_idx,
                        &mut errors,
                    )
                }
            }
            WasmUnit::Task(t) => {
                if let Some(ssa_fn) = ssa
                    .task(&t.name)
                    .filter(|sf| is_wasm_ssa_eligible(sf, &fn_indices, &closure_helpers))
                {
                    compile_ssa_wasm_body(ssa_fn, &ssa_ctx)
                } else {
                    compile_wasm_body(
                        &[],
                        &[],
                        &[],
                        &t.body,
                        false,
                        &fn_indices,
                        &wasi_strs,
                        &wasm_enums,
                        &wasm_enum_variants,
                        &bool_fns,
                        &str_fns,
                        &slots,
                        print_i64_fn_idx,
                        print_bool_fn_idx,
                        &mut errors,
                    )
                }
            }
            WasmUnit::EmptyStart => vec![0x00, 0x0b],
        };
        push_uleb(&mut code_sec, body.len() as u64);
        code_sec.extend_from_slice(&body);
    }
    for sf in &ssa_closure_fns {
        let body = compile_ssa_wasm_body(sf, &ssa_ctx);
        push_uleb(&mut code_sec, body.len() as u64);
        code_sec.extend_from_slice(&body);
    }
    if !has_explicit_start {
        let start_body = match select_wasm_start_target(module) {
            Some((_, start_unit_idx, has_ret, true)) => {
                let call_idx = (start_unit_idx + import_offset) as u64;
                compile_wasi_periodic_start_body(
                    call_idx,
                    has_ret,
                    slots.environ.expect("environ_sizes_get slot required for periodic task"),
                    slots.environ_get.expect("environ_get slot required for periodic task"),
                )
            }
            Some((_, start_unit_idx, has_ret, false)) => {
                let mut sb = vec![0x00];
                let call_idx = (start_unit_idx + import_offset) as u64;
                sb.push(0x10);
                push_uleb(&mut sb, call_idx);
                if has_ret {
                    sb.push(0x1a); // drop
                }
                sb.push(0x0b);
                sb
            }
            None => vec![0x00, 0x0b],
        };
        push_uleb(&mut code_sec, start_body.len() as u64);
        code_sec.extend_from_slice(&start_body);
    }
    if let Some(fw_slot) = slots.fd_write {
        let pbody = compile_wasi_print_i64_body(fw_slot);
        push_uleb(&mut code_sec, pbody.len() as u64);
        code_sec.extend_from_slice(&pbody);
        if has_print_bool {
            let (t_off, _) = wasi_strs.get("[console] true").copied().unwrap_or((64, 15));
            let (f_off, _) = wasi_strs.get("[console] false").copied().unwrap_or((64, 16));
            let bbody = compile_wasi_print_bool_body(fw_slot, t_off, f_off);
            push_uleb(&mut code_sec, bbody.len() as u64);
            code_sec.extend_from_slice(&bbody);
        }
        if has_print_f64 {
            let fbody = compile_wasi_print_f64_body(fw_slot);
            push_uleb(&mut code_sec, fbody.len() as u64);
            code_sec.extend_from_slice(&fbody);
        }
    }
    if needs_alloc {
        let abody = compile_wasi_alloc_body();
        push_uleb(&mut code_sec, abody.len() as u64);
        code_sec.extend_from_slice(&abody);
    }
    emit_wasm_section(&mut wasm, 10, &code_sec);

    // Section 11: Data (static WASI strings at linear memory offset 64)
    if has_wasi_io {
        let mut data_sec = Vec::new();
        push_uleb(&mut data_sec, 1); // 1 active segment
        data_sec.push(0x00); // mem 0 active
        data_sec.push(0x41); // i32.const 64
        push_sleb(&mut data_sec, 64);
        data_sec.push(0x0b); // end offset expr
        push_uleb(&mut data_sec, wasi_data.len() as u64);
        data_sec.extend_from_slice(&wasi_data);
        emit_wasm_section(&mut wasm, 11, &data_sec);
    }

    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(wasm)
}

pub fn emit_wasm_wasip3(module: &Module) -> Vec<u8> {
    try_emit_wasm_wasip3(module)
        .unwrap_or_else(|errs| panic!("WASM backend error:\n{}", errs.join("\n")))
}

struct WasmCodegen<'a> {
    fns: &'a HashMap<String, (usize, bool)>,
    wasi_strs: &'a HashMap<String, (u32, u32)>,
    enums: &'a HashMap<String, Vec<String>>,
    enum_variants: &'a HashMap<String, usize>,
    bool_fns: &'a HashSet<String>,
    str_fns: &'a HashSet<String>,
    wasi_slots: &'a WasiImportSlots,
    print_i64_idx: Option<u64>,
    print_bool_idx: Option<u64>,
    str_vars: HashMap<String, String>,
    dyn_str_vars: HashSet<String>,
    bool_vars: HashSet<String>,
    locals: HashMap<String, u32>,
    extra_locals: u32,
    code: Vec<u8>,
    temp_seq: usize,
    ovf_locals: Option<(u32, u32, u32)>,
    loop_depths: Vec<(usize, usize)>, // (continue_depth_from_top, break_depth_from_top) tracked via block nesting
    nest_depth: usize,
    errors: &'a mut Vec<String>,
}

impl<'a> WasmCodegen<'a> {
    fn err(&mut self, line: usize, what: &str) {
        self.errors.push(format!(
            "error[E0801]: WASM backend does not support {} (line {})",
            what, line
        ));
    }

    fn alloc_local(&mut self, name: &str) -> u32 {
        if let Some(&id) = self.locals.get(name) {
            return id;
        }
        let id = self.locals.len() as u32;
        self.locals.insert(name.to_string(), id);
        self.extra_locals += 1;
        id
    }

    fn alloc_temp(&mut self) -> u32 {
        self.temp_seq += 1;
        self.alloc_local(&format!("__tmp_{}", self.temp_seq))
    }

    fn ensure_ovf_locals(&mut self) -> (u32, u32, u32) {
        if let Some(t) = self.ovf_locals {
            return t;
        }
        let a = self.alloc_local("__ovf_a");
        let b = self.alloc_local("__ovf_b");
        let r = self.alloc_local("__ovf_r");
        self.ovf_locals = Some((a, b, r));
        (a, b, r)
    }

    fn emit_block(&mut self, block: &Block) {
        for st in &block.stmts {
            self.emit_stmt(st);
        }
    }

    fn emit_stmt(&mut self, st: &Stmt) {
        match st {
            Stmt::Let { name, ty, value, .. } => {
                match &value.kind {
                    ExprKind::String(s) => {
                        self.str_vars.insert(name.clone(), s.clone());
                        self.dyn_str_vars.remove(name);
                    }
                    ExprKind::Ident(v) if self.str_vars.contains_key(v) => {
                        if let Some(s) = self.str_vars.get(v).cloned() {
                            self.str_vars.insert(name.clone(), s);
                        }
                        self.dyn_str_vars.remove(name);
                    }
                    _ => {
                        self.str_vars.remove(name);
                        if is_str_type(ty.as_ref()) || is_str_expr(value, &self.dyn_str_vars, self.str_fns) {
                            self.dyn_str_vars.insert(name.clone());
                        } else {
                            self.dyn_str_vars.remove(name);
                        }
                    }
                }
                if is_bool_type(ty.as_ref()) || is_bool_expr(value, &self.bool_vars, self.bool_fns) {
                    self.bool_vars.insert(name.clone());
                } else {
                    self.bool_vars.remove(name);
                }
                let id = self.alloc_local(name);
                if matches!(&value.kind, ExprKind::String(_)) {
                    self.code.extend_from_slice(&[0x42, 0x00]);
                } else {
                    self.emit_expr(value);
                }
                self.code.push(0x21); // local.set
                push_uleb(&mut self.code, id as u64);
            }
            Stmt::Assign { target, value, span } => {
                if let ExprKind::Ident(n) = &target.kind {
                    let id = self.alloc_local(n);
                    self.emit_expr(value);
                    self.code.push(0x21);
                    push_uleb(&mut self.code, id as u64);
                } else {
                    self.err(span.line, "non-variable assignment target");
                }
            }
            Stmt::Return { value: Some(v), .. } => {
                self.emit_expr(v);
                self.code.push(0x0f); // return
            }
            Stmt::Return { value: None, .. } => self.code.push(0x0f),
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                self.emit_expr(cond);
                self.code.push(0x50); // i64.eqz
                self.code.push(0x45); // i32.eqz -> non-zero iff cond != 0
                self.code.push(0x04); // if
                self.code.push(0x40); // void blocktype
                self.nest_depth += 1;
                self.emit_block(then_block);
                if let Some(eb) = else_block {
                    self.code.push(0x05); // else
                    self.emit_block(eb);
                }
                self.nest_depth -= 1;
                self.code.push(0x0b); // end
            }
            Stmt::While { cond, body, .. } => {
                self.code.extend_from_slice(&[0x02, 0x40]); // block $brk
                self.code.extend_from_slice(&[0x03, 0x40]); // loop $cont
                self.nest_depth += 2;
                let cont_d = self.nest_depth - 1;
                let brk_d = self.nest_depth;
                self.loop_depths.push((cont_d, brk_d));

                self.emit_expr(cond);
                self.code.push(0x50); // i64.eqz
                self.code.push(0x0d); // br_if $brk (rel_depth = 1 from loop)
                push_uleb(&mut self.code, 1);

                self.emit_block(body);
                self.code.push(0x0c); // br $cont (rel_depth = 0)
                push_uleb(&mut self.code, 0);

                self.loop_depths.pop();
                self.nest_depth -= 2;
                self.code.extend_from_slice(&[0x0b, 0x0b]); // end loop, end block
            }
            Stmt::ForEach { span, .. } => self.err(span.line, "`for .. in` iteration"),
            Stmt::For {
                var,
                start,
                end,
                inclusive,
                body,
                ..
            } => {
                let idx_l = self.alloc_local(var);
                let end_l = self.alloc_temp();
                self.emit_expr(start);
                self.code.push(0x21);
                push_uleb(&mut self.code, idx_l as u64);
                self.emit_expr(end);
                self.code.push(0x21);
                push_uleb(&mut self.code, end_l as u64);

                self.code.extend_from_slice(&[0x02, 0x40]); // block $brk
                self.code.extend_from_slice(&[0x03, 0x40]); // loop $cont
                self.nest_depth += 2;
                self.loop_depths.push((self.nest_depth - 1, self.nest_depth));

                self.code.push(0x20);
                push_uleb(&mut self.code, idx_l as u64);
                self.code.push(0x20);
                push_uleb(&mut self.code, end_l as u64);
                self.code.push(if *inclusive { 0x55 } else { 0x59 }); // i64.gt_s / i64.ge_s
                self.code.push(0x0d); // br_if 1 ($brk)
                push_uleb(&mut self.code, 1);

                self.emit_block(body);

                self.code.push(0x20);
                push_uleb(&mut self.code, idx_l as u64);
                self.code.extend_from_slice(&[0x42, 0x01, 0x7c]); // i64.const 1; i64.add
                self.code.push(0x21);
                push_uleb(&mut self.code, idx_l as u64);
                self.code.push(0x0c); // br 0 ($cont)
                push_uleb(&mut self.code, 0);

                self.loop_depths.pop();
                self.nest_depth -= 2;
                self.code.extend_from_slice(&[0x0b, 0x0b]);
            }
            Stmt::Break { .. } => {
                if let Some(&(_, brk_d)) = self.loop_depths.last() {
                    let rel = (self.nest_depth - brk_d + 1) as u64;
                    self.code.push(0x0c);
                    push_uleb(&mut self.code, rel);
                }
            }
            Stmt::Continue { .. } => {
                if let Some(&(cont_d, _)) = self.loop_depths.last() {
                    let rel = (self.nest_depth - cont_d) as u64;
                    self.code.push(0x0c);
                    push_uleb(&mut self.code, rel);
                }
            }
            Stmt::Block(b) => self.emit_block(b),
            Stmt::Structured { kind, body, span, .. } => {
                if *kind == ConcurrencyKind::Within {
                    self.emit_block(body);
                } else {
                    self.err(span.line, &format!("structured concurrency `{:?}`", kind));
                }
            }
            Stmt::Cleanup { span, .. } => self.err(span.line, "`defer`/`cleanup` blocks"),
            Stmt::Expr { expr, .. } => {
                if let ExprKind::Call { callee, .. } = &expr.kind {
                    if let ExprKind::Ident(n) = &callee.kind {
                        if let Some(&(_, has_ret)) = self.fns.get(n) {
                            self.emit_expr(expr);
                            if has_ret {
                                self.code.push(0x1a);
                            }
                            return;
                        }
                    }
                }
                self.emit_expr(expr);
                self.code.push(0x1a); // drop
            }
            Stmt::Send { target, value, span } => {
                if let ExprKind::Ident(id) = &target.kind {
                    if id == "console" || id == "stdout" {
                        let resolved = match &value.kind {
                            ExprKind::String(s) => Some(s.as_str()),
                            ExprKind::Ident(v) => self.str_vars.get(v).map(|s| s.as_str()),
                            _ => None,
                        };
                        if let Some(s) = resolved {
                            if let Some(&(off, len)) = self.wasi_strs.get(s) {
                                // iov[0].buf = off
                                self.code.extend_from_slice(&[0x41, 0x00, 0x41]);
                                push_sleb(&mut self.code, off as i64);
                                self.code.extend_from_slice(&[0x36, 0x02, 0x00]); // i32.store align=2 offset=0
                                // iov[0].buf_len = len
                                self.code.extend_from_slice(&[0x41, 0x04, 0x41]);
                                push_sleb(&mut self.code, len as i64);
                                self.code.extend_from_slice(&[0x36, 0x02, 0x00]);
                                // fd_write(1, 0, 1, 8); drop
                                if let Some(fw_idx) = self.wasi_slots.fd_write {
                                    self.code.extend_from_slice(&[0x41, 0x01, 0x41, 0x00, 0x41, 0x01, 0x41, 0x08, 0x10]);
                                    push_uleb(&mut self.code, fw_idx);
                                    self.code.push(0x1a);
                                }
                            } else {
                                self.err(span.line, "unregistered console string literal");
                            }
                        } else if is_str_expr(value, &self.dyn_str_vars, self.str_fns) {
                            self.err(span.line, "printing non-literal runtime `str` in WASM");
                        } else if is_bool_expr(value, &self.bool_vars, self.bool_fns) {
                            if let Some(bidx) = self.print_bool_idx {
                                self.emit_expr(value);
                                self.code.push(0x10);
                                push_uleb(&mut self.code, bidx);
                            }
                        } else if let Some(pidx) = self.print_i64_idx {
                            self.emit_expr(value);
                            self.code.push(0x10);
                            push_uleb(&mut self.code, pidx);
                        }
                    } else {
                        self.err(span.line, &format!("`send ... to {}`", id));
                    }
                } else {
                    self.err(span.line, "`send` to non-console target");
                }
            }
            Stmt::IfLet { span, .. } => self.err(span.line, "`if let` optional binding"),
        }
    }

    fn emit_expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Int { raw, unit } => {
                if let Some(u) = unit {
                    self.err(expr.span.line, &format!("SI unit literal `{}`", u));
                    self.code.extend_from_slice(&[0x42, 0x00]);
                    return;
                }
                if let Ok(v) = raw.replace('_', "").parse::<i64>() {
                    self.code.push(0x42);
                    push_sleb(&mut self.code, v);
                } else {
                    self.err(expr.span.line, &format!("integer literal `{}` outside i64 range", raw));
                    self.code.extend_from_slice(&[0x42, 0x00]);
                }
            }
            ExprKind::Bool(b) => {
                self.code.push(0x42);
                push_sleb(&mut self.code, i64::from(*b));
            }
            ExprKind::Ident(s) => {
                if let Some(&id) = self.locals.get(s) {
                    self.code.push(0x20); // local.get
                    push_uleb(&mut self.code, id as u64);
                } else if let Some(&vidx) = self.enum_variants.get(s) {
                    self.code.push(0x42);
                    push_sleb(&mut self.code, vidx as i64);
                } else {
                    self.err(expr.span.line, &format!("undefined identifier `{}`", s));
                    self.code.extend_from_slice(&[0x42, 0x00]);
                }
            }
            ExprKind::LeadingDot(vname) => {
                if let Some(&vidx) = self.enum_variants.get(vname) {
                    self.code.push(0x42);
                    push_sleb(&mut self.code, vidx as i64);
                } else {
                    self.err(expr.span.line, &format!("unresolved enum variant `.{}`", vname));
                    self.code.extend_from_slice(&[0x42, 0x00]);
                }
            }
            ExprKind::Member { target, member } => {
                if let ExprKind::Ident(en) = &target.kind {
                    if let Some(vs) = self.enums.get(en) {
                        if let Some(vidx) = vs.iter().position(|v| v == member) {
                            self.code.push(0x42);
                            push_sleb(&mut self.code, vidx as i64);
                            return;
                        }
                    }
                }
                self.err(expr.span.line, &format!("member access `.{}`", member));
                self.code.extend_from_slice(&[0x42, 0x00]);
            }
            ExprKind::Match { subject, arms } => {
                let sub_l = self.alloc_local("__match_sub");
                self.emit_expr(subject);
                self.code.push(0x21);
                push_uleb(&mut self.code, sub_l as u64);
                let mut opened = 0usize;
                let mut has_default = false;
                for arm in arms {
                    if arm.pattern == "_" {
                        has_default = true;
                        self.emit_expr(&arm.body);
                        break;
                    }
                    let leaf = arm.pattern.rsplit('.').next().unwrap_or(arm.pattern.as_str());
                    let vidx = if let Some(&idx) = self
                        .enum_variants
                        .get(&arm.pattern)
                        .or_else(|| self.enum_variants.get(leaf))
                    {
                        idx as i64
                    } else if let Ok(n) = arm.pattern.parse::<i64>() {
                        n
                    } else {
                        self.err(expr.span.line, &format!("match pattern `{}`", arm.pattern));
                        self.code.extend_from_slice(&[0x42, 0x00]);
                        return;
                    };
                    if !arm.bindings.is_empty() {
                        self.err(expr.span.line, "payload bindings in WASM `match`");
                    }
                    self.code.push(0x20);
                    push_uleb(&mut self.code, sub_l as u64);
                    self.code.push(0x42);
                    push_sleb(&mut self.code, vidx);
                    self.code.extend_from_slice(&[0x51, 0x04, 0x7e]); // i64.eq; if (result i64)
                    self.emit_expr(&arm.body);
                    self.code.push(0x05); // else
                    opened += 1;
                }
                if !has_default && opened > 0 {
                    self.code.extend_from_slice(&[0x00, 0x42, 0x00]); // unreachable; i64.const 0
                }
                for _ in 0..opened {
                    self.code.push(0x0b);
                }
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                self.emit_expr(cond);
                self.code.extend_from_slice(&[0x50, 0x45, 0x04, 0x7e]); // i64.eqz; i32.eqz; if (result i64)
                self.emit_expr(then_expr);
                self.code.push(0x05); // else
                self.emit_expr(else_expr);
                self.code.push(0x0b); // end
            }
            ExprKind::Paren(inner)
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner) => self.emit_expr(inner),
            ExprKind::Unary { op, expr: inner } => match op {
                UnaryOp::Neg => {
                    let (_, loc_b, _) = self.ensure_ovf_locals();
                    self.emit_expr(inner);
                    self.code.push(0x21);
                    push_uleb(&mut self.code, loc_b as u64);
                    self.code.push(0x20);
                    push_uleb(&mut self.code, loc_b as u64);
                    self.code.push(0x42);
                    push_sleb(&mut self.code, i64::MIN);
                    self.code.extend_from_slice(&[0x51, 0x04, 0x40, 0x00, 0x0b]); // eq MIN -> trap
                    self.code.extend_from_slice(&[0x42, 0x00, 0x20]);
                    push_uleb(&mut self.code, loc_b as u64);
                    self.code.push(0x7d); // i64.sub
                }
                UnaryOp::Not => {
                    self.emit_expr(inner);
                    self.code.push(0x50); // i64.eqz
                    self.code.push(0xad); // i64.extend_i32_u
                }
            },
            ExprKind::Binary { op, left, right } => {
                self.emit_expr(left);
                self.emit_expr(right);
                match op {
                    BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul => {
                        let (loc_a, loc_b, loc_r) = self.ensure_ovf_locals();
                        self.code.push(0x21);
                        push_uleb(&mut self.code, loc_b as u64);
                        self.code.push(0x21);
                        push_uleb(&mut self.code, loc_a as u64);
                        self.code.push(0x20);
                        push_uleb(&mut self.code, loc_a as u64);
                        self.code.push(0x20);
                        push_uleb(&mut self.code, loc_b as u64);
                        self.code.push(match op {
                            BinaryOp::Add => 0x7c,
                            BinaryOp::Sub => 0x7d,
                            BinaryOp::Mul => 0x7e,
                            _ => unreachable!(),
                        });
                        self.code.push(0x21);
                        push_uleb(&mut self.code, loc_r as u64);
                        match op {
                            BinaryOp::Add => {
                                // ((r ^ a) & (r ^ b)) < 0 -> trap
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_r as u64);
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_a as u64);
                                self.code.push(0x85);
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_r as u64);
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_b as u64);
                                self.code.extend_from_slice(&[0x85, 0x83, 0x42, 0x00, 0x53, 0x04, 0x40, 0x00, 0x0b]);
                            }
                            BinaryOp::Sub => {
                                // ((a ^ b) & (a ^ r)) < 0 -> trap
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_a as u64);
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_b as u64);
                                self.code.push(0x85);
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_a as u64);
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_r as u64);
                                self.code.extend_from_slice(&[0x85, 0x83, 0x42, 0x00, 0x53, 0x04, 0x40, 0x00, 0x0b]);
                            }
                            BinaryOp::Mul => {
                                // if b != 0 { if b == -1 { if a == MIN { unreachable } } else { if r / b != a { unreachable } } }
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_b as u64);
                                self.code.extend_from_slice(&[0x42, 0x00, 0x52, 0x04, 0x40]);
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_b as u64);
                                self.code.extend_from_slice(&[0x42, 0x7f, 0x51, 0x04, 0x40]);
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_a as u64);
                                self.code.push(0x42);
                                push_sleb(&mut self.code, i64::MIN);
                                self.code.extend_from_slice(&[0x51, 0x04, 0x40, 0x00, 0x0b, 0x05]);
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_r as u64);
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_b as u64);
                                self.code.push(0x7f);
                                self.code.push(0x20);
                                push_uleb(&mut self.code, loc_a as u64);
                                self.code.extend_from_slice(&[0x52, 0x04, 0x40, 0x00, 0x0b, 0x0b, 0x0b]);
                            }
                            _ => {}
                        }
                        self.code.push(0x20);
                        push_uleb(&mut self.code, loc_r as u64);
                    }
                    BinaryOp::Div => self.code.push(0x7f),
                    BinaryOp::Mod => self.code.push(0x81),
                    BinaryOp::Eq => self.code.extend_from_slice(&[0x51, 0xad]),
                    BinaryOp::Ne => self.code.extend_from_slice(&[0x52, 0xad]),
                    BinaryOp::Lt => self.code.extend_from_slice(&[0x53, 0xad]),
                    BinaryOp::Gt => self.code.extend_from_slice(&[0x55, 0xad]),
                    BinaryOp::Le => self.code.extend_from_slice(&[0x57, 0xad]),
                    BinaryOp::Ge => self.code.extend_from_slice(&[0x59, 0xad]),
                    BinaryOp::And | BinaryOp::Or => {
                        let (_, loc_b, _) = self.ensure_ovf_locals();
                        self.code.extend_from_slice(&[0x42, 0x00, 0x52, 0x21]);
                        push_uleb(&mut self.code, loc_b as u64);
                        self.code.extend_from_slice(&[0x42, 0x00, 0x52, 0x20]);
                        push_uleb(&mut self.code, loc_b as u64);
                        self.code.extend_from_slice(&[
                            if *op == BinaryOp::And { 0x71 } else { 0x72 },
                            0xac, // wait: i32 -> i64
                        ]);
                        // replace 0xac (extend_i32_s on 0/1) cleanly with 0xad
                        self.code.pop();
                        self.code.push(0xad);
                    }
                }
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(n) = &callee.kind {
                    if n == "monotonicNs" && args.is_empty() {
                        if let Some(cidx) = self.wasi_slots.clock {
                            self.code.extend_from_slice(&[0x41, 0x01, 0x42, 0x00, 0x41, 0x10, 0x10]);
                            push_uleb(&mut self.code, cidx);
                            self.code.extend_from_slice(&[0x1a, 0x41, 0x10, 0x29, 0x03, 0x00]);
                            return;
                        }
                    }
                    if (n == "csprngU64" || n == "randomU64") && args.is_empty() {
                        if let Some(ridx) = self.wasi_slots.random {
                            self.code.extend_from_slice(&[0x41, 0x18, 0x41, 0x08, 0x10]);
                            push_uleb(&mut self.code, ridx);
                            self.code.extend_from_slice(&[0x1a, 0x41, 0x18, 0x29, 0x03, 0x00]);
                            return;
                        }
                    }
                    if (n == "osArgsCount" || n == "osArgCount" || n == "argsCount") && args.is_empty() {
                        if let Some(aidx) = self.wasi_slots.args {
                            self.code.extend_from_slice(&[0x41, 0x20, 0x41, 0x24, 0x10]);
                            push_uleb(&mut self.code, aidx);
                            self.code.extend_from_slice(&[0x1a, 0x41, 0x20, 0x35, 0x02, 0x00]); // i64.load32_u
                            return;
                        }
                    }
                    if (n == "osEnvCount" || n == "envCount") && args.is_empty() {
                        if let Some(eidx) = self.wasi_slots.environ {
                            self.code.extend_from_slice(&[0x41, 0x28, 0x41, 0x2c, 0x10]);
                            push_uleb(&mut self.code, eidx);
                            self.code.extend_from_slice(&[0x1a, 0x41, 0x28, 0x35, 0x02, 0x00]); // i64.load32_u
                            return;
                        }
                    }
                    if n == "rtTicks" && args.is_empty() {
                        self.code.extend_from_slice(&[0x23, 0x00]); // global.get $__mulk_rt_ticks
                        return;
                    }
                    if n == "httpGetStatus" || n == "httpPostJson" {
                        if let Some(hidx) = self.wasi_slots.http {
                            self.code.extend_from_slice(&[0x41, 0x30, 0x41, 0x00, 0x10]);
                            push_uleb(&mut self.code, hidx);
                            self.code.push(0xac); // i64.extend_i32_s
                            return;
                        }
                    }
                    if n == "tcpConnect" {
                        if let Some(sidx) = self.wasi_slots.sockets {
                            self.code.extend_from_slice(&[0x41, 0x30]);
                            if args.len() >= 2 {
                                self.emit_expr(&args[1].value);
                                self.code.push(0xa7); // i32.wrap_i64
                            } else {
                                self.code.extend_from_slice(&[0x41, 0xd0, 0x00]); // i32.const 80
                            }
                            self.code.extend_from_slice(&[0x41, 0x38, 0x10]);
                            push_uleb(&mut self.code, sidx);
                            self.code.push(0xac); // i64.extend_i32_s
                            return;
                        }
                    }
                    if let Some(&(idx, has_ret)) = self.fns.get(n) {
                        for a in args {
                            self.emit_expr(&a.value);
                        }
                        self.code.push(0x10);
                        push_uleb(&mut self.code, idx as u64);
                        if !has_ret {
                            self.code.extend_from_slice(&[0x42, 0x00]);
                        }
                        return;
                    }
                    self.err(expr.span.line, &format!("call to `{}`", n));
                } else {
                    self.err(expr.span.line, "method/indirect call");
                }
                self.code.extend_from_slice(&[0x42, 0x00]);
            }
            other => {
                let desc = match other {
                    ExprKind::Float { .. } => "floating-point arithmetic",
                    ExprKind::String(_) => "dynamic string values outside static `console` output",
                    ExprKind::List(_) => "list/array literals",
                    ExprKind::RecordLit { .. } => "record literals",
                    ExprKind::Index { .. } => "indexing expressions",
                    ExprKind::Closure { .. } => "closures",
                    ExprKind::Block(_) => "block expressions",
                    ExprKind::OptionalChain { .. }
                    | ExprKind::Coalesce { .. }
                    | ExprKind::OrFail { .. } => "optional/error operators",
                    ExprKind::Latest { .. } => "`latest ... or` expressions",
                    _ => "expression kind",
                };
                self.err(expr.span.line, desc);
                self.code.extend_from_slice(&[0x42, 0x00]);
            }
        }
    }
}

fn compile_wasi_periodic_start_body(
    call_idx: u64,
    has_ret: bool,
    env_sizes_slot: u64,
    env_get_slot: u64,
) -> Vec<u8> {
    // locals: 0=count(i32), 1=buf_size(i32), 2=idx(i32), 3=p(i32), 4=ch(i32),
    //         5=ticks(i64), 6=parsed(i64), 7=tick_i(i64)
    let mut b = vec![0x02, 0x05, 0x7f, 0x03, 0x7e];
    // ticks = 1
    b.extend_from_slice(&[0x42, 0x01, 0x21, 0x05]);
    // if environ_sizes_get(40, 44) == 0
    b.extend_from_slice(&[0x41, 0x28, 0x41, 0x2c, 0x10]);
    push_uleb(&mut b, env_sizes_slot);
    b.extend_from_slice(&[0x45, 0x04, 0x40]);
    // count = i32.load(40); buf_size = i32.load(44)
    b.extend_from_slice(&[0x41, 0x28, 0x28, 0x02, 0x00, 0x21, 0x00]);
    b.extend_from_slice(&[0x41, 0x2c, 0x28, 0x02, 0x00, 0x21, 0x01]);
    // count > 0 && count <= 1024 && buf_size >= 0 && 16384 + count * 4 + buf_size <= 65536
    b.extend_from_slice(&[0x20, 0x00, 0x41, 0x00, 0x4a]);
    b.extend_from_slice(&[0x20, 0x00, 0x41]);
    push_sleb(&mut b, 1024);
    b.extend_from_slice(&[0x4c, 0x71]);
    b.extend_from_slice(&[0x20, 0x01, 0x41, 0x00, 0x4e]);
    b.push(0x41);
    push_sleb(&mut b, 16384);
    b.extend_from_slice(&[0x20, 0x00, 0x41, 0x04, 0x6c, 0x6a, 0x20, 0x01, 0x6a, 0x41]);
    push_sleb(&mut b, 65536);
    b.extend_from_slice(&[0x4c, 0x71, 0x71, 0x04, 0x40]);
    // if environ_get(16384, 16384 + count * 4) == 0
    b.push(0x41);
    push_sleb(&mut b, 16384);
    b.push(0x41);
    push_sleb(&mut b, 16384);
    b.extend_from_slice(&[0x20, 0x00, 0x41, 0x04, 0x6c, 0x6a, 0x10]);
    push_uleb(&mut b, env_get_slot);
    b.extend_from_slice(&[0x45, 0x04, 0x40]);
    // idx = 0; block $env_done { loop $env_lp { ... } }
    b.extend_from_slice(&[0x41, 0x00, 0x21, 0x02, 0x02, 0x40, 0x03, 0x40]);
    // br_if 1 if idx >= count
    b.extend_from_slice(&[0x20, 0x02, 0x20, 0x00, 0x4e, 0x0d, 0x01]);
    // p = i32.load(16384 + idx * 4)
    b.push(0x41);
    push_sleb(&mut b, 16384);
    b.extend_from_slice(&[0x20, 0x02, 0x41, 0x04, 0x6c, 0x6a, 0x28, 0x02, 0x00, 0x21, 0x03]);
    // block $next_env
    b.extend_from_slice(&[0x02, 0x40]);
    for (k, &ch) in b"MULK_TICKS=".iter().enumerate() {
        b.extend_from_slice(&[0x20, 0x03, 0x2d, 0x00]);
        push_uleb(&mut b, k as u64);
        b.push(0x41);
        push_sleb(&mut b, ch as i64);
        b.extend_from_slice(&[0x47, 0x0d, 0x00]);
    }
    // p += 11; parsed = 0; block $dig_done { loop $dig_lp { ... } }
    b.extend_from_slice(&[0x20, 0x03, 0x41, 0x0b, 0x6a, 0x21, 0x03]);
    b.extend_from_slice(&[0x42, 0x00, 0x21, 0x06, 0x02, 0x40, 0x03, 0x40]);
    b.extend_from_slice(&[0x20, 0x03, 0x2d, 0x00, 0x00, 0x21, 0x04]);
    b.extend_from_slice(&[0x20, 0x04, 0x41, 0x30, 0x48, 0x20, 0x04, 0x41, 0x39, 0x4a, 0x72, 0x0d, 0x01]);
    b.extend_from_slice(&[0x20, 0x06, 0x42, 0x0a, 0x7e, 0x20, 0x04, 0x41, 0x30, 0x6b, 0xad, 0x7c, 0x21, 0x06]);
    b.extend_from_slice(&[0x20, 0x03, 0x41, 0x01, 0x6a, 0x21, 0x03, 0x0c, 0x00, 0x0b, 0x0b]);
    // if parsed > 0 { ticks = parsed; br 3 ($env_done) }
    b.extend_from_slice(&[0x20, 0x06, 0x42, 0x00, 0x55, 0x04, 0x40, 0x20, 0x06, 0x21, 0x05, 0x0c, 0x03, 0x0b]);
    // end $next_env; idx += 1; br $env_lp
    b.extend_from_slice(&[0x0b, 0x20, 0x02, 0x41, 0x01, 0x6a, 0x21, 0x02, 0x0c, 0x00, 0x0b, 0x0b]);
    // end environ_get / bounds / environ_sizes_get
    b.extend_from_slice(&[0x0b, 0x0b, 0x0b]);
    // tick_i = 0; block $run_done { loop $run_lp { ... } }
    b.extend_from_slice(&[0x42, 0x00, 0x21, 0x07, 0x02, 0x40, 0x03, 0x40]);
    b.extend_from_slice(&[0x20, 0x07, 0x20, 0x05, 0x59, 0x0d, 0x01]);
    // __mulk_rt_ticks += 1 before tick invocation
    b.extend_from_slice(&[0x23, 0x00, 0x42, 0x01, 0x7c, 0x24, 0x00]);
    b.push(0x10);
    push_uleb(&mut b, call_idx);
    if has_ret {
        b.push(0x1a);
    }
    b.extend_from_slice(&[0x20, 0x07, 0x42, 0x01, 0x7c, 0x21, 0x07, 0x0c, 0x00, 0x0b, 0x0b, 0x0b]);
    b
}

fn compile_wasi_print_i64_body(fd_write_slot: u64) -> Vec<u8> {
    // param 0: n (i64); locals: 1=is_neg (i32), 2=pos (i32), 3=mag (i64)
    let mut b = vec![
        0x02, // 2 local groups
        0x02, 0x7f, // 2 x i32 (local 1=is_neg, local 2=pos)
        0x01, 0x7e, // 1 x i64 (local 3=mag)
    ];
    // if n < 0 { is_neg = 1; mag = 0 - n } else { is_neg = 0; mag = n }
    b.extend_from_slice(&[
        0x20, 0x00, 0x42, 0x00, 0x53, // local.get 0; i64.const 0; i64.lt_s
        0x04, 0x40, // if
        0x41, 0x01, 0x21, 0x01, // is_neg = 1
        0x42, 0x00, 0x20, 0x00, 0x7d, 0x21, 0x03, // mag = 0 - n
        0x05, // else
        0x41, 0x00, 0x21, 0x01, // is_neg = 0
        0x20, 0x00, 0x21, 0x03, // mag = n
        0x0b, // end
    ]);
    // pos = 4128; mem[4128] = 10 ('\n')
    b.extend_from_slice(&[0x41]);
    push_sleb(&mut b, 4128);
    b.extend_from_slice(&[0x21, 0x02]); // local.set 2 (pos)
    b.extend_from_slice(&[0x41]);
    push_sleb(&mut b, 4128);
    b.extend_from_slice(&[0x41, 0x0a, 0x3a, 0x00, 0x00]); // i32.const 10; i32.store8
    // loop: pos -= 1; mem[pos] = (mag % 10) + 48; mag /= 10; br_if 0 (mag != 0)
    b.extend_from_slice(&[0x03, 0x40]); // loop
    b.extend_from_slice(&[0x20, 0x02, 0x41, 0x01, 0x6b, 0x21, 0x02]); // pos = pos - 1
    b.extend_from_slice(&[0x20, 0x02]); // addr = pos
    b.extend_from_slice(&[0x20, 0x03, 0x42, 0x0a, 0x82, 0xa7, 0x41, 0x30, 0x6a]); // ((mag rem_u 10) wrap_i64) + '0'
    b.extend_from_slice(&[0x3a, 0x00, 0x00]); // i32.store8
    b.extend_from_slice(&[0x20, 0x03, 0x42, 0x0a, 0x80, 0x21, 0x03]); // mag = mag div_u 10
    b.extend_from_slice(&[0x20, 0x03, 0x50, 0x45, 0x0d, 0x00]); // br_if 0 if mag != 0
    b.push(0x0b); // end loop
    // if is_neg { pos -= 1; mem[pos] = 45 ('-') }
    b.extend_from_slice(&[0x20, 0x01, 0x04, 0x40]); // local.get 1; if
    b.extend_from_slice(&[0x20, 0x02, 0x41, 0x01, 0x6b, 0x21, 0x02]); // pos -= 1
    b.extend_from_slice(&[0x20, 0x02, 0x41, 0x2d, 0x3a, 0x00, 0x00]); // mem[pos] = '-'
    b.push(0x0b); // end if
    // Prepend "[console] " (10 bytes) at pos - 10 .. pos
    b.extend_from_slice(&[0x20, 0x02, 0x41, 0x0a, 0x6b, 0x21, 0x02]); // pos -= 10
    for (off, &ch) in b"[console] ".iter().enumerate() {
        b.extend_from_slice(&[0x20, 0x02, 0x41]);
        push_sleb(&mut b, ch as i64);
        b.extend_from_slice(&[0x3a, 0x00]); // i32.store8 align=0
        push_uleb(&mut b, off as u64);
    }
    // iov[0].buf (mem[0]) = pos; iov[0].len (mem[4]) = 4129 - pos
    b.extend_from_slice(&[0x41, 0x00, 0x20, 0x02, 0x36, 0x02, 0x00]);
    b.extend_from_slice(&[0x41, 0x04, 0x41]);
    push_sleb(&mut b, 4129);
    b.extend_from_slice(&[0x20, 0x02, 0x6b, 0x36, 0x02, 0x00]);
    // fd_write(1, 0, 1, 8); drop; end
    b.extend_from_slice(&[0x41, 0x01, 0x41, 0x00, 0x41, 0x01, 0x41, 0x08, 0x10]);
    push_uleb(&mut b, fd_write_slot);
    b.extend_from_slice(&[0x1a, 0x0b]);
    b
}

fn compile_wasi_print_bool_body(fd_write_slot: u64, true_off: u32, false_off: u32) -> Vec<u8> {
    let mut b = vec![0x00];
    b.extend_from_slice(&[0x20, 0x00, 0x42, 0x00, 0x52, 0x04, 0x40]); // if param0 != 0
    b.extend_from_slice(&[0x41, 0x00, 0x41]);
    push_sleb(&mut b, true_off as i64);
    b.extend_from_slice(&[0x36, 0x02, 0x00, 0x41, 0x04, 0x41, 0x0f, 0x36, 0x02, 0x00]);
    b.push(0x05); // else
    b.extend_from_slice(&[0x41, 0x00, 0x41]);
    push_sleb(&mut b, false_off as i64);
    b.extend_from_slice(&[0x36, 0x02, 0x00, 0x41, 0x04, 0x41, 0x10, 0x36, 0x02, 0x00]);
    b.push(0x0b); // end if
    b.extend_from_slice(&[0x41, 0x01, 0x41, 0x00, 0x41, 0x01, 0x41, 0x08, 0x10]);
    push_uleb(&mut b, fd_write_slot);
    b.extend_from_slice(&[0x1a, 0x0b]);
    b
}

fn compile_wasi_alloc_body() -> Vec<u8> {
    // param 0: sz (i32); locals: 1=aligned(i32), 2=ptr(i32), 3=next(i32), 4=cur_bytes(i32), 5=need_pages(i32)
    let mut b = vec![0x01, 0x05, 0x7f];
    b.extend_from_slice(&[
        0x20, 0x00, 0x41, 0x08, 0x48, // sz < 8
        0x04, 0x40, // if
        0x41, 0x08, 0x21, 0x01, // aligned = 8
        0x05, // else
        0x20, 0x00, 0x41, 0x07, 0x6a, 0x41, 0x78, 0x71, 0x21, 0x01, // (sz + 7) & -8
        0x0b, // end
        0x23, 0x01, 0x21, 0x02, // ptr = global.get 1
        0x20, 0x02, 0x20, 0x01, 0x6a, 0x21, 0x03, // next = ptr + aligned
        0x3f, 0x00, 0x41, 0x10, 0x74, 0x21, 0x04, // cur_bytes = memory.size << 16
        0x20, 0x03, 0x20, 0x04, 0x4b, // next >_u cur_bytes
        0x04, 0x40, // if
        0x20, 0x03, 0x20, 0x04, 0x6b, // next - cur_bytes
        0x41,
    ]);
    push_sleb(&mut b, 65535);
    b.extend_from_slice(&[
        0x6a, 0x41, 0x10, 0x76, 0x21, 0x05, // need_pages = ((diff + 65535) >>_u 16)
        0x20, 0x05, 0x40, 0x00, 0x41, 0x7f, 0x46, // memory.grow == -1
        0x04, 0x40, 0x00, 0x0b, // if unreachable end
        0x0b, // end grow
        0x20, 0x03, 0x24, 0x01, // global.set 1 = next
        0x20, 0x02, 0x0b, // return ptr
    ]);
    b
}

fn compile_wasi_print_f64_body(fd_write_slot: u64) -> Vec<u8> {
    // param 0: bits (i64); locals: 1=neg(i32), 2=pos(i32), 3=whole(i64), 4=frac(i64), 5=scaled(i64), 6=x(f64)
    let mut b = vec![0x03, 0x02, 0x7f, 0x03, 0x7e, 0x01, 0x7c];
    // x = f64.reinterpret_i64(bits); if x < 0.0 { neg = 1; x = -x } else { neg = 0 }
    b.extend_from_slice(&[0x20, 0x00, 0xbf, 0x21, 0x06, 0x20, 0x06, 0x44]);
    b.extend_from_slice(&0.0f64.to_le_bytes());
    b.extend_from_slice(&[0x63, 0x04, 0x40, 0x41, 0x01, 0x21, 0x01, 0x20, 0x06, 0x9a, 0x21, 0x06, 0x05, 0x41, 0x00, 0x21, 0x01, 0x0b]);
    // scaled = i64.trunc_f64_s(f64.nearest(x * 1000.0))
    b.extend_from_slice(&[0x20, 0x06, 0x44]);
    b.extend_from_slice(&1000.0f64.to_le_bytes());
    b.extend_from_slice(&[0xa2, 0x9e, 0xb0, 0x21, 0x05]);
    // frac = scaled % 1000; whole = scaled / 1000
    b.extend_from_slice(&[0x20, 0x05, 0x42]);
    push_sleb(&mut b, 1000);
    b.extend_from_slice(&[0x82, 0x21, 0x04, 0x20, 0x05, 0x42]);
    push_sleb(&mut b, 1000);
    b.extend_from_slice(&[0x80, 0x21, 0x03]);
    // pos = 4128; mem[4128] = '\n'
    b.push(0x41);
    push_sleb(&mut b, 4128);
    b.extend_from_slice(&[0x21, 0x02, 0x41]);
    push_sleb(&mut b, 4128);
    b.extend_from_slice(&[0x41, 0x0a, 0x3a, 0x00, 0x00]);
    // Write 3 fractional digits + '.'
    for div in [1i64, 10, 100] {
        b.extend_from_slice(&[0x20, 0x02, 0x41, 0x01, 0x6b, 0x21, 0x02, 0x20, 0x02, 0x20, 0x04]);
        if div > 1 {
            b.push(0x42);
            push_sleb(&mut b, div);
            b.push(0x80);
        }
        b.extend_from_slice(&[0x42, 0x0a, 0x82, 0xa7, 0x41, 0x30, 0x6a, 0x3a, 0x00, 0x00]);
    }
    b.extend_from_slice(&[0x20, 0x02, 0x41, 0x01, 0x6b, 0x21, 0x02, 0x20, 0x02, 0x41, 0x2e, 0x3a, 0x00, 0x00]);
    // Whole digits loop
    b.extend_from_slice(&[
        0x03, 0x40,
        0x20, 0x02, 0x41, 0x01, 0x6b, 0x21, 0x02,
        0x20, 0x02, 0x20, 0x03, 0x42, 0x0a, 0x82, 0xa7, 0x41, 0x30, 0x6a, 0x3a, 0x00, 0x00,
        0x20, 0x03, 0x42, 0x0a, 0x80, 0x21, 0x03,
        0x20, 0x03, 0x50, 0x45, 0x0d, 0x00,
        0x0b,
    ]);
    b.extend_from_slice(&[0x20, 0x01, 0x04, 0x40, 0x20, 0x02, 0x41, 0x01, 0x6b, 0x21, 0x02, 0x20, 0x02, 0x41, 0x2d, 0x3a, 0x00, 0x00, 0x0b]);
    b.extend_from_slice(&[0x20, 0x02, 0x41, 0x0a, 0x6b, 0x21, 0x02]);
    for (off, &ch) in b"[console] ".iter().enumerate() {
        b.extend_from_slice(&[0x20, 0x02, 0x41]);
        push_sleb(&mut b, ch as i64);
        b.extend_from_slice(&[0x3a, 0x00]);
        push_uleb(&mut b, off as u64);
    }
    b.extend_from_slice(&[0x41, 0x00, 0x20, 0x02, 0x36, 0x02, 0x00, 0x41, 0x04, 0x41]);
    push_sleb(&mut b, 4129);
    b.extend_from_slice(&[0x20, 0x02, 0x6b, 0x36, 0x02, 0x00]);
    b.extend_from_slice(&[0x41, 0x01, 0x41, 0x00, 0x41, 0x01, 0x41, 0x08, 0x10]);
    push_uleb(&mut b, fd_write_slot);
    b.extend_from_slice(&[0x1a, 0x0b]);
    b
}

#[allow(clippy::too_many_arguments)]
fn compile_wasm_body(
    param_names: &[String],
    bool_params: &[String],
    str_params: &[String],
    block: &Block,
    returns_i64: bool,
    fns: &HashMap<String, (usize, bool)>,
    wasi_strs: &HashMap<String, (u32, u32)>,
    enums: &HashMap<String, Vec<String>>,
    enum_variants: &HashMap<String, usize>,
    bool_fns: &HashSet<String>,
    str_fns: &HashSet<String>,
    wasi_slots: &WasiImportSlots,
    print_i64_idx: Option<u64>,
    print_bool_idx: Option<u64>,
    errors: &mut Vec<String>,
) -> Vec<u8> {
    let mut locals = HashMap::new();
    for (i, n) in param_names.iter().enumerate() {
        locals.insert(n.clone(), i as u32);
    }
    let bool_vars: HashSet<String> = bool_params.iter().cloned().collect();
    let dyn_str_vars: HashSet<String> = str_params.iter().cloned().collect();
    let mut cg = WasmCodegen {
        fns,
        wasi_strs,
        enums,
        enum_variants,
        bool_fns,
        str_fns,
        wasi_slots,
        print_i64_idx,
        print_bool_idx,
        str_vars: HashMap::new(),
        dyn_str_vars,
        bool_vars,
        locals,
        extra_locals: 0,
        code: Vec::new(),
        temp_seq: 0,
        ovf_locals: None,
        loop_depths: Vec::new(),
        nest_depth: 0,
        errors,
    };
    cg.emit_block(block);
    if returns_i64 {
        cg.code.extend_from_slice(&[0x42, 0x00]);
    }
    cg.code.push(0x0b); // end

    let mut out = Vec::new();
    if cg.extra_locals == 0 {
        out.push(0x00);
    } else {
        out.push(0x01);
        push_uleb(&mut out, cg.extra_locals as u64);
        out.push(0x7e); // i64
    }
    out.extend_from_slice(&cg.code);
    out
}

fn emit_wasm_section(wasm: &mut Vec<u8>, id: u8, payload: &[u8]) {
    wasm.push(id);
    push_uleb(wasm, payload.len() as u64);
    wasm.extend_from_slice(payload);
}

fn push_wasm_str(out: &mut Vec<u8>, s: &str) {
    push_uleb(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

fn push_uleb(out: &mut Vec<u8>, mut val: u64) {
    loop {
        let mut byte = (val & 0x7f) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if val == 0 {
            break;
        }
    }
}

fn push_sleb(out: &mut Vec<u8>, mut val: i64) {
    loop {
        let byte = (val & 0x7f) as u8;
        val >>= 7;
        let done = (val == 0 && (byte & 0x40) == 0) || (val == -1 && (byte & 0x40) != 0);
        if done {
            out.push(byte);
            break;
        } else {
            out.push(byte | 0x80);
        }
    }
}

/// Validates structural integrity of an emitted WebAssembly binary module.
pub fn validate_wasm_module(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 8 {
        return Err(format!("wasm binary too short ({} bytes)", bytes.len()));
    }
    if &bytes[0..4] != b"\0asm" || bytes[4..8] != [0x01, 0x00, 0x00, 0x00] {
        return Err("invalid wasm magic/version header".to_string());
    }
    let read_uleb = |pos: &mut usize| -> Result<u64, String> {
        let mut val = 0u64;
        let mut shift = 0u32;
        loop {
            if *pos >= bytes.len() {
                return Err("unexpected EOF while decoding LEB128".to_string());
            }
            let b = bytes[*pos];
            *pos += 1;
            if shift >= 64 {
                return Err("LEB128 integer overflow".to_string());
            }
            val |= u64::from(b & 0x7f) << shift;
            if (b & 0x80) == 0 {
                return Ok(val);
            }
            shift += 7;
        }
    };

    let mut pos = 8usize;
    let mut prev_sec: u8 = 0;
    let mut imported_funcs = 0u64;
    let mut defined_funcs = 0u64;
    let mut code_bodies = 0u64;
    let mut exported_fn_indices = Vec::new();
    let mut exported_names = HashSet::new();

    while pos < bytes.len() {
        let sec_id = bytes[pos];
        pos += 1;
        if sec_id > 12 {
            return Err(format!("invalid wasm section id {}", sec_id));
        }
        if sec_id != 0 {
            if sec_id <= prev_sec {
                return Err(format!("out-of-order wasm section id {}", sec_id));
            }
            prev_sec = sec_id;
        }
        let sec_len = read_uleb(&mut pos)? as usize;
        let sec_end = pos
            .checked_add(sec_len)
            .filter(|&end| end <= bytes.len())
            .ok_or_else(|| format!("wasm section {} overflows binary bounds", sec_id))?;

        let mut sp = pos;
        let read_sub_uleb = |p: &mut usize| -> Result<u64, String> {
            let mut val = 0u64;
            let mut shift = 0u32;
            loop {
                if *p >= sec_end {
                    return Err("unexpected EOF inside wasm section".to_string());
                }
                let b = bytes[*p];
                *p += 1;
                val |= u64::from(b & 0x7f) << shift;
                if (b & 0x80) == 0 {
                    return Ok(val);
                }
                shift += 7;
                if shift >= 64 {
                    return Err("LEB128 integer overflow in section".to_string());
                }
            }
        };

        match sec_id {
            2 => {
                // Import section: count imports of kind 0x00 (func)
                let cnt = read_sub_uleb(&mut sp)?;
                for _ in 0..cnt {
                    let mod_len = read_sub_uleb(&mut sp)? as usize;
                    sp = sp.checked_add(mod_len).filter(|&p| p <= sec_end).ok_or("import module OOB")?;
                    let nm_len = read_sub_uleb(&mut sp)? as usize;
                    sp = sp.checked_add(nm_len).filter(|&p| p <= sec_end).ok_or("import name OOB")?;
                    if sp >= sec_end {
                        return Err("import kind OOB".to_string());
                    }
                    let kind = bytes[sp];
                    sp += 1;
                    if kind == 0x00 {
                        imported_funcs += 1;
                        let _ = read_sub_uleb(&mut sp)?;
                    } else {
                        break;
                    }
                }
            }
            3 => {
                defined_funcs = read_sub_uleb(&mut sp)?;
            }
            7 => {
                let cnt = read_sub_uleb(&mut sp)?;
                for _ in 0..cnt {
                    let nm_len = read_sub_uleb(&mut sp)? as usize;
                    if sp + nm_len > sec_end {
                        return Err("export name OOB".to_string());
                    }
                    let nm = String::from_utf8_lossy(&bytes[sp..sp + nm_len]).to_string();
                    sp += nm_len;
                    if !exported_names.insert(nm.clone()) {
                        return Err(format!("duplicate wasm export `{}`", nm));
                    }
                    if sp >= sec_end {
                        return Err("export kind OOB".to_string());
                    }
                    let kind = bytes[sp];
                    sp += 1;
                    let idx = read_sub_uleb(&mut sp)?;
                    if kind == 0x00 {
                        exported_fn_indices.push((nm, idx));
                    }
                }
            }
            10 => {
                code_bodies = read_sub_uleb(&mut sp)?;
                for _ in 0..code_bodies {
                    let body_len = read_sub_uleb(&mut sp)? as usize;
                    let body_end = sp
                        .checked_add(body_len)
                        .filter(|&e| e <= sec_end)
                        .ok_or("wasm code body overflows section")?;
                    if body_len == 0 || bytes[body_end - 1] != 0x0b {
                        return Err("wasm function body missing trailing 0x0b end opcode".to_string());
                    }
                    sp = body_end;
                }
            }
            _ => {}
        }
        pos = sec_end;
    }

    if defined_funcs != code_bodies {
        return Err(format!(
            "wasm function section ({}) and code section ({}) count mismatch",
            defined_funcs, code_bodies
        ));
    }
    let total_funcs = imported_funcs + defined_funcs;
    for (nm, idx) in exported_fn_indices {
        if idx >= total_funcs {
            return Err(format!(
                "wasm export `{}` references out-of-range func {} (total {})",
                nm, idx, total_funcs
            ));
        }
    }
    Ok(())
}

struct SsaWasmCtx<'a> {
    ssa: &'a SsaModule,
    fns: &'a HashMap<String, (usize, bool)>,
    wasi_strs: &'a HashMap<String, (u32, u32)>,
    closure_table: &'a HashMap<String, usize>,
    closure_type_ids: &'a [u64],
    print_i64_idx: Option<u64>,
    print_bool_idx: Option<u64>,
    print_f64_idx: Option<u64>,
    alloc_idx: Option<u64>,
    fd_write_slot: Option<u64>,
}

fn is_wasm_ssa_eligible(
    func: &SsaFunction,
    fns: &HashMap<String, (usize, bool)>,
    closure_helpers: &HashSet<String>,
) -> bool {
    !func.blocks.iter().any(|bb| {
        bb.instrs.iter().any(|ins| match ins {
            SsaInstr::BinOp { op, ty, .. } => {
                *ty == SsaType::Str
                    || (*ty == SsaType::F64
                        && matches!(op, SsaBinOp::Mod | SsaBinOp::And | SsaBinOp::Or))
            }
            SsaInstr::UnaryOp { op, ty, .. } => {
                *ty == SsaType::Str || (*ty == SsaType::F64 && *op == SsaUnaryOp::Not)
            }
            SsaInstr::Call { callee, .. } => !fns.contains_key(callee),
            SsaInstr::ClosureMake { helper_fn, .. } => !closure_helpers.contains(helper_fn),
            SsaInstr::SendConsole { ty, .. } => {
                !matches!(ty, SsaType::I64 | SsaType::F64 | SsaType::Bool | SsaType::Str)
            }
            _ => false,
        })
    })
}

fn ssa_reg_count(func: &SsaFunction) -> u32 {
    let mut max_reg: Option<u32> = None;
    let mut bump = |r: u32| {
        max_reg = Some(max_reg.map_or(r, |m| m.max(r)));
    };
    for bb in &func.blocks {
        for ins in &bb.instrs {
            match ins {
                SsaInstr::ConstInt { dst, .. }
                | SsaInstr::ConstFloat { dst, .. }
                | SsaInstr::ConstBool { dst, .. }
                | SsaInstr::ConstStr { dst, .. }
                | SsaInstr::LoadLocal { dst, .. } => bump(*dst),
                SsaInstr::IntToFloat { dst, src }
                | SsaInstr::UnaryOp { dst, src, .. } => {
                    bump(*dst);
                    bump(*src);
                }
                SsaInstr::StoreLocal { val, .. } | SsaInstr::SendConsole { val, .. } => bump(*val),
                SsaInstr::BinOp { dst, lhs, rhs, .. } => {
                    bump(*dst);
                    bump(*lhs);
                    bump(*rhs);
                }
                SsaInstr::Call { dst, args, .. } => {
                    if let Some(d) = dst {
                        bump(*d);
                    }
                    for a in args {
                        bump(*a);
                    }
                }
                SsaInstr::ClosureCall {
                    dst, callee, args, ..
                } => {
                    if let Some(d) = dst {
                        bump(*d);
                    }
                    bump(*callee);
                    for a in args {
                        bump(*a);
                    }
                }
                SsaInstr::RecordLit { dst, fields, .. }
                | SsaInstr::EnumConstruct { dst, fields, .. } => {
                    bump(*dst);
                    for f in fields {
                        bump(*f);
                    }
                }
                SsaInstr::FieldGet { dst, obj, .. }
                | SsaInstr::EnumTag { dst, obj, .. }
                | SsaInstr::EnumFieldGet { dst, obj, .. } => {
                    bump(*dst);
                    bump(*obj);
                }
                SsaInstr::FieldSet { dst, obj, val, .. } => {
                    bump(*dst);
                    bump(*obj);
                    bump(*val);
                }
                SsaInstr::ArrayLit { dst, elems, .. } => {
                    bump(*dst);
                    for e in elems {
                        bump(*e);
                    }
                }
                SsaInstr::ListNew { dst, .. } => bump(*dst),
                SsaInstr::ArrayLen { dst, arr, .. } => {
                    bump(*dst);
                    bump(*arr);
                }
                SsaInstr::ArrayGet { dst, arr, idx, .. } => {
                    bump(*dst);
                    bump(*arr);
                    bump(*idx);
                }
                SsaInstr::ArraySet { arr, idx, val, .. } => {
                    bump(*arr);
                    bump(*idx);
                    bump(*val);
                }
                SsaInstr::ListPush { arr, val, .. } => {
                    bump(*arr);
                    bump(*val);
                }
                SsaInstr::ClosureMake { dst, captures, .. } => {
                    bump(*dst);
                    for c in captures {
                        bump(*c);
                    }
                }
                SsaInstr::OptNone { dst, .. }
                | SsaInstr::BytesNew { dst } => bump(*dst),
                SsaInstr::OptSome { dst, val, .. }
                | SsaInstr::OptIsSome { dst, opt: val, .. }
                | SsaInstr::OptUnwrap { dst, opt: val, .. }
                | SsaInstr::BytesLen { dst, buf: val }
                | SsaInstr::AtomicNew { dst, init: val }
                | SsaInstr::AtomicLoad { dst, atom: val } => {
                    bump(*dst);
                    bump(*val);
                }
                SsaInstr::BytesPush { buf, val, .. }
                | SsaInstr::AtomicStore { atom: buf, val } => {
                    bump(*buf);
                    bump(*val);
                }
                SsaInstr::BytesGet { dst, buf, idx, .. }
                | SsaInstr::AtomicAdd {
                    dst,
                    atom: buf,
                    delta: idx,
                    ..
                } => {
                    bump(*dst);
                    bump(*buf);
                    bump(*idx);
                }
                SsaInstr::BytesSet { buf, idx, val, .. } => {
                    bump(*buf);
                    bump(*idx);
                    bump(*val);
                }
            }
        }
        match &bb.term {
            SsaTerm::Branch { cond, .. } => bump(*cond),
            SsaTerm::Switch { scrutinee, .. } => bump(*scrutinee),
            SsaTerm::Return { val: Some(v) } => bump(*v),
            _ => {}
        }
    }
    max_reg.map_or(0, |m| m + 1)
}

fn emit_ssa_wat_body(
    ssa: &SsaModule,
    func: &SsaFunction,
    wasi_strs: &HashMap<String, (u32, u32)>,
    closure_table: &HashMap<String, usize>,
    out: &mut String,
) {
    use std::fmt::Write as _;
    let cap_cnt = if func.is_closure {
        func.capture_tys.len()
    } else {
        0
    };
    for (idx, (nm, _)) in func.locals.iter().enumerate() {
        if func.is_closure {
            if idx < cap_cnt || idx >= cap_cnt + func.params.len() {
                let _ = writeln!(out, "    (local $slot_{idx}_{nm} i64)");
            }
        } else if idx >= func.params.len() {
            let _ = writeln!(out, "    (local $slot_{idx}_{nm} i64)");
        }
    }
    let reg_cnt = ssa_reg_count(func);
    for r in 0..reg_cnt {
        let _ = writeln!(out, "    (local $r{r} i64)");
    }
    out.push_str("    (local $__pc i64) (local $__tmp_v i64) (local $__tp i32) (local $__tb i32) (local $__tc i32) (local $__td i32)\n");
    if func.is_closure && cap_cnt > 0 {
        for (ci, (nm, _)) in func.locals.iter().enumerate().take(cap_cnt) {
            let _ = writeln!(
                out,
                "    (local.set $slot_{ci}_{nm} (i64.load offset={} (i32.wrap_i64 (local.get $__env))))",
                ci * 8
            );
        }
    }
    out.push_str("    i64.const 0\n    local.set $__pc\n");
    out.push_str("    (loop $cont\n");

    let slot_ref = |slot: u32| -> String {
        let su = slot as usize;
        if func.is_closure {
            if su >= cap_cnt && su < cap_cnt + func.params.len() {
                format!("${}", func.params[su - cap_cnt].0)
            } else {
                format!("$slot_{slot}_{}", func.locals[su].0)
            }
        } else if su < func.params.len() {
            format!("${}", func.params[su].0)
        } else {
            format!("$slot_{slot}_{}", func.locals[su].0)
        }
    };

    for bb in &func.blocks {
        let _ = writeln!(out, "      local.get $__pc");
        let _ = writeln!(out, "      i64.const {}", bb.id);
        out.push_str("      i64.eq\n      if\n");
        for instr in &bb.instrs {
            match instr {
                SsaInstr::ConstInt { dst, val } => {
                    let _ = writeln!(out, "        i64.const {val}\n        local.set $r{dst}");
                }
                SsaInstr::ConstFloat { dst, val } => {
                    let bits = i64::from_le_bytes(val.to_le_bytes());
                    let _ = writeln!(out, "        i64.const {bits}\n        local.set $r{dst}");
                }
                SsaInstr::ConstBool { dst, val } => {
                    let v = if *val { 1 } else { 0 };
                    let _ = writeln!(out, "        i64.const {v}\n        local.set $r{dst}");
                }
                SsaInstr::ConstStr { dst, val } => {
                    let packed = wasi_strs
                        .get(val)
                        .map(|&(off, len)| ((len as i64) << 32) | (off as i64))
                        .unwrap_or(0);
                    let _ = writeln!(out, "        i64.const {packed}\n        local.set $r{dst}");
                }
                SsaInstr::IntToFloat { dst, src } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{src}\n        f64.convert_i64_s\n        i64.reinterpret_f64\n        local.set $r{dst}"
                    );
                }
                SsaInstr::LoadLocal { dst, slot, .. } => {
                    let sn = slot_ref(*slot);
                    let _ = writeln!(out, "        local.get {sn}\n        local.set $r{dst}");
                }
                SsaInstr::StoreLocal { slot, val, .. } => {
                    let sn = slot_ref(*slot);
                    let _ = writeln!(out, "        local.get $r{val}\n        local.set {sn}");
                }
                SsaInstr::BinOp {
                    dst,
                    op,
                    lhs,
                    rhs,
                    ty,
                } if *ty == SsaType::F64 => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{lhs}\n        f64.reinterpret_i64\n        local.get $r{rhs}\n        f64.reinterpret_i64"
                    );
                    let mop = match op {
                        SsaBinOp::Add => "f64.add\n        i64.reinterpret_f64",
                        SsaBinOp::Sub => "f64.sub\n        i64.reinterpret_f64",
                        SsaBinOp::Mul => "f64.mul\n        i64.reinterpret_f64",
                        SsaBinOp::Div => "f64.div\n        i64.reinterpret_f64",
                        SsaBinOp::Eq => "f64.eq\n        i64.extend_i32_u",
                        SsaBinOp::Ne => "f64.ne\n        i64.extend_i32_u",
                        SsaBinOp::Lt => "f64.lt\n        i64.extend_i32_u",
                        SsaBinOp::Le => "f64.le\n        i64.extend_i32_u",
                        SsaBinOp::Gt => "f64.gt\n        i64.extend_i32_u",
                        SsaBinOp::Ge => "f64.ge\n        i64.extend_i32_u",
                        _ => "unreachable",
                    };
                    let _ = writeln!(out, "        {mop}\n        local.set $r{dst}");
                }
                SsaInstr::BinOp {
                    dst, op, lhs, rhs, ..
                } => {
                    if matches!(op, SsaBinOp::Div | SsaBinOp::Mod) {
                        let _ = writeln!(out, "        local.get $r{rhs}");
                        out.push_str("        i64.eqz\n        if\n          unreachable\n        end\n");
                    }
                    let _ = writeln!(out, "        local.get $r{lhs}");
                    match op {
                        SsaBinOp::And | SsaBinOp::Or => {
                            out.push_str("        i64.const 0\n        i64.ne\n");
                            let _ = writeln!(out, "        local.get $r{rhs}");
                            out.push_str("        i64.const 0\n        i64.ne\n");
                            out.push_str(if *op == SsaBinOp::And {
                                "        i32.and\n        i64.extend_i32_u\n"
                            } else {
                                "        i32.or\n        i64.extend_i32_u\n"
                            });
                        }
                        SsaBinOp::Add => {
                            let _ = writeln!(out, "        local.get $r{rhs}\n        i64.add");
                        }
                        SsaBinOp::Sub => {
                            let _ = writeln!(out, "        local.get $r{rhs}\n        i64.sub");
                        }
                        SsaBinOp::Mul => {
                            let _ = writeln!(out, "        local.get $r{rhs}\n        i64.mul");
                        }
                        SsaBinOp::Div => {
                            let _ = writeln!(out, "        local.get $r{rhs}\n        i64.div_s");
                        }
                        SsaBinOp::Mod => {
                            let _ = writeln!(out, "        local.get $r{rhs}\n        i64.rem_s");
                        }
                        SsaBinOp::Eq => {
                            let _ = writeln!(
                                out,
                                "        local.get $r{rhs}\n        i64.eq\n        i64.extend_i32_u"
                            );
                        }
                        SsaBinOp::Ne => {
                            let _ = writeln!(
                                out,
                                "        local.get $r{rhs}\n        i64.ne\n        i64.extend_i32_u"
                            );
                        }
                        SsaBinOp::Lt => {
                            let _ = writeln!(
                                out,
                                "        local.get $r{rhs}\n        i64.lt_s\n        i64.extend_i32_u"
                            );
                        }
                        SsaBinOp::Le => {
                            let _ = writeln!(
                                out,
                                "        local.get $r{rhs}\n        i64.le_s\n        i64.extend_i32_u"
                            );
                        }
                        SsaBinOp::Gt => {
                            let _ = writeln!(
                                out,
                                "        local.get $r{rhs}\n        i64.gt_s\n        i64.extend_i32_u"
                            );
                        }
                        SsaBinOp::Ge => {
                            let _ = writeln!(
                                out,
                                "        local.get $r{rhs}\n        i64.ge_s\n        i64.extend_i32_u"
                            );
                        }
                    }
                    let _ = writeln!(out, "        local.set $r{dst}");
                    match op {
                        SsaBinOp::Add => {
                            let _ = writeln!(
                                out,
                                "        local.get $r{dst}\n        local.get $r{lhs}\n        i64.xor\n\
                                 \x20       local.get $r{dst}\n        local.get $r{rhs}\n        i64.xor\n\
                                 \x20       i64.and\n        i64.const 0\n        i64.lt_s\n\
                                 \x20       if\n          unreachable\n        end"
                            );
                        }
                        SsaBinOp::Sub => {
                            let _ = writeln!(
                                out,
                                "        local.get $r{lhs}\n        local.get $r{rhs}\n        i64.xor\n\
                                 \x20       local.get $r{lhs}\n        local.get $r{dst}\n        i64.xor\n\
                                 \x20       i64.and\n        i64.const 0\n        i64.lt_s\n\
                                 \x20       if\n          unreachable\n        end"
                            );
                        }
                        SsaBinOp::Mul => {
                            let _ = writeln!(
                                out,
                                "        local.get $r{rhs}\n        i64.const 0\n        i64.ne\n        if\n\
                                 \x20         local.get $r{rhs}\n          i64.const -1\n          i64.eq\n          if\n\
                                 \x20           local.get $r{lhs}\n            i64.const -9223372036854775808\n            i64.eq\n            if\n              unreachable\n            end\n\
                                 \x20         else\n\
                                 \x20           local.get $r{dst}\n            local.get $r{rhs}\n            i64.div_s\n            local.get $r{lhs}\n            i64.ne\n            if\n              unreachable\n            end\n\
                                 \x20         end\n        end"
                            );
                        }
                        _ => {}
                    }
                }
                SsaInstr::UnaryOp { dst, op, src, ty } => {
                    if *ty == SsaType::F64 && *op == SsaUnaryOp::Neg {
                        let _ = writeln!(
                            out,
                            "        local.get $r{src}\n        f64.reinterpret_i64\n        f64.neg\n        i64.reinterpret_f64\n        local.set $r{dst}"
                        );
                    } else {
                        match op {
                            SsaUnaryOp::Neg => {
                                let _ = writeln!(
                                    out,
                                    "        local.get $r{src}\n        i64.const -9223372036854775808\n        i64.eq\n\
                                     \x20       if\n          unreachable\n        end\n\
                                     \x20       i64.const 0\n        local.get $r{src}\n        i64.sub"
                                );
                            }
                            SsaUnaryOp::Not => {
                                let _ = writeln!(
                                    out,
                                    "        local.get $r{src}\n        i64.eqz\n        i64.extend_i32_u"
                                );
                            }
                        }
                        let _ = writeln!(out, "        local.set $r{dst}");
                    }
                }
                SsaInstr::Call {
                    dst,
                    callee,
                    args,
                    ret_ty,
                } => {
                    for a in args {
                        let _ = writeln!(out, "        local.get $r{a}");
                    }
                    let _ = writeln!(out, "        call ${callee}");
                    if let Some(d) = dst {
                        let _ = writeln!(out, "        local.set $r{d}");
                    } else if *ret_ty != SsaType::Void {
                        out.push_str("        drop\n");
                    }
                }
                SsaInstr::SendConsole { val, ty } => {
                    if *ty == SsaType::Str {
                        let _ = writeln!(
                            out,
                            "        i32.const 0\n        local.get $r{val}\n        i32.wrap_i64\n        i32.store\n\
                             \x20       i32.const 4\n        local.get $r{val}\n        i64.const 32\n        i64.shr_u\n        i32.wrap_i64\n        i32.store\n\
                             \x20       i32.const 1\n        i32.const 0\n        i32.const 1\n        i32.const 8\n        call $wasi_fd_write\n        drop"
                        );
                    } else if *ty == SsaType::Bool {
                        let _ = writeln!(
                            out,
                            "        local.get $r{val}\n        call $wasi_print_bool"
                        );
                    } else if *ty == SsaType::F64 {
                        let _ = writeln!(
                            out,
                            "        local.get $r{val}\n        call $wasi_print_f64"
                        );
                    } else {
                        let _ = writeln!(
                            out,
                            "        local.get $r{val}\n        call $wasi_print_i64"
                        );
                    }
                }
                SsaInstr::RecordLit { dst, fields, .. } => {
                    let bytes = (fields.len().max(1) * 8) as i32;
                    let _ = writeln!(
                        out,
                        "        i32.const {bytes}\n        call $__mulk_alloc\n        local.set $__tp"
                    );
                    for (fi, fr) in fields.iter().enumerate() {
                        let _ = writeln!(
                            out,
                            "        local.get $__tp\n        local.get $r{fr}\n        i64.store offset={}",
                            fi * 8
                        );
                    }
                    let _ = writeln!(
                        out,
                        "        local.get $__tp\n        i64.extend_i32_u\n        local.set $r{dst}"
                    );
                }
                SsaInstr::FieldGet {
                    dst,
                    obj,
                    field_idx,
                    ..
                } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{obj}\n        i32.wrap_i64\n        i64.load offset={}\n        local.set $r{dst}",
                        (*field_idx as usize) * 8
                    );
                }
                SsaInstr::FieldSet {
                    dst,
                    obj,
                    rec_id,
                    field_idx,
                    val,
                } => {
                    let nf = ssa.records[*rec_id as usize].fields.len();
                    let bytes = (nf.max(1) * 8) as i32;
                    let _ = writeln!(
                        out,
                        "        i32.const {bytes}\n        call $__mulk_alloc\n        local.set $__tp\n        local.get $r{obj}\n        i32.wrap_i64\n        local.set $__tb"
                    );
                    for i in 0..nf {
                        let off = i * 8;
                        if i == *field_idx as usize {
                            let _ = writeln!(
                                out,
                                "        local.get $__tp\n        local.get $r{val}\n        i64.store offset={off}"
                            );
                        } else {
                            let _ = writeln!(
                                out,
                                "        local.get $__tp\n        local.get $__tb\n        i64.load offset={off}\n        i64.store offset={off}"
                            );
                        }
                    }
                    let _ = writeln!(
                        out,
                        "        local.get $__tp\n        i64.extend_i32_u\n        local.set $r{dst}"
                    );
                }
                SsaInstr::EnumConstruct {
                    dst, tag, fields, ..
                } => {
                    let bytes = ((1 + fields.len()) * 8) as i32;
                    let _ = writeln!(
                        out,
                        "        i32.const {bytes}\n        call $__mulk_alloc\n        local.set $__tp\n        local.get $__tp\n        i64.const {tag}\n        i64.store offset=0"
                    );
                    for (fi, fr) in fields.iter().enumerate() {
                        let _ = writeln!(
                            out,
                            "        local.get $__tp\n        local.get $r{fr}\n        i64.store offset={}",
                            (1 + fi) * 8
                        );
                    }
                    let _ = writeln!(
                        out,
                        "        local.get $__tp\n        i64.extend_i32_u\n        local.set $r{dst}"
                    );
                }
                SsaInstr::EnumTag { dst, obj, .. } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{obj}\n        i32.wrap_i64\n        i64.load offset=0\n        local.set $r{dst}"
                    );
                }
                SsaInstr::EnumFieldGet {
                    dst,
                    obj,
                    field_idx,
                    ..
                } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{obj}\n        i32.wrap_i64\n        i64.load offset={}\n        local.set $r{dst}",
                        (1 + *field_idx as usize) * 8
                    );
                }
                SsaInstr::ArrayLit { dst, elems, .. } => {
                    let len = elems.len() as i64;
                    let cap = len.max(4);
                    let _ = writeln!(
                        out,
                        "        i32.const 24\n        call $__mulk_alloc\n        local.set $__tp\n        i32.const {}\n        call $__mulk_alloc\n        local.set $__tb\n        local.get $__tp\n        local.get $__tb\n        i32.store offset=0\n        local.get $__tp\n        i64.const {len}\n        i64.store offset=8\n        local.get $__tp\n        i64.const {cap}\n        i64.store offset=16",
                        cap * 8
                    );
                    for (i, er) in elems.iter().enumerate() {
                        let _ = writeln!(
                            out,
                            "        local.get $__tb\n        local.get $r{er}\n        i64.store offset={}",
                            i * 8
                        );
                    }
                    let _ = writeln!(
                        out,
                        "        local.get $__tp\n        i64.extend_i32_u\n        local.set $r{dst}"
                    );
                }
                SsaInstr::ListNew { dst, .. } => {
                    out.push_str(
                        "        i32.const 24\n        call $__mulk_alloc\n        local.set $__tp\n        i32.const 64\n        call $__mulk_alloc\n        local.set $__tb\n        local.get $__tp\n        local.get $__tb\n        i32.store offset=0\n        local.get $__tp\n        i64.const 0\n        i64.store offset=8\n        local.get $__tp\n        i64.const 8\n        i64.store offset=16\n",
                    );
                    let _ = writeln!(
                        out,
                        "        local.get $__tp\n        i64.extend_i32_u\n        local.set $r{dst}"
                    );
                }
                SsaInstr::ArrayLen { dst, arr, .. } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{arr}\n        i32.wrap_i64\n        i64.load offset=8\n        local.set $r{dst}"
                    );
                }
                SsaInstr::ArrayGet { dst, arr, idx, .. } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{arr}\n        i32.wrap_i64\n        local.set $__tp\n        local.get $__tp\n        i64.load offset=8\n        local.set $__tmp_v\n        local.get $r{idx}\n        i64.const 0\n        i64.lt_s\n        local.get $r{idx}\n        local.get $__tmp_v\n        i64.ge_s\n        i32.or\n        if\n          unreachable\n        end\n        local.get $__tp\n        i32.load offset=0\n        local.get $r{idx}\n        i32.wrap_i64\n        i32.const 8\n        i32.mul\n        i32.add\n        i64.load offset=0\n        local.set $r{dst}"
                    );
                }
                SsaInstr::ArraySet { arr, idx, val, .. } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{arr}\n        i32.wrap_i64\n        local.set $__tp\n        local.get $__tp\n        i64.load offset=8\n        local.set $__tmp_v\n        local.get $r{idx}\n        i64.const 0\n        i64.lt_s\n        local.get $r{idx}\n        local.get $__tmp_v\n        i64.ge_s\n        i32.or\n        if\n          unreachable\n        end\n        local.get $__tp\n        i32.load offset=0\n        local.get $r{idx}\n        i32.wrap_i64\n        i32.const 8\n        i32.mul\n        i32.add\n        local.get $r{val}\n        i64.store offset=0"
                    );
                }
                SsaInstr::ListPush { arr, val, .. } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{arr}\n        i32.wrap_i64\n        local.set $__tp\n        local.get $__tp\n        i64.load offset=8\n        local.set $__tmp_v\n        local.get $__tmp_v\n        local.get $__tp\n        i64.load offset=16\n        i64.ge_s\n        if\n          local.get $__tp\n          i64.load offset=16\n          i32.wrap_i64\n          i32.const 2\n          i32.mul\n          local.set $__tc\n          local.get $__tp\n          local.get $__tc\n          i64.extend_i32_u\n          i64.store offset=16\n          local.get $__tc\n          i32.const 8\n          i32.mul\n          call $__mulk_alloc\n          local.set $__tb\n          local.get $__tp\n          i32.load offset=0\n          local.set $__tc\n          i32.const 0\n          local.set $__td\n          (block $cp_done (loop $cp_lp\n            (br_if $cp_done (i32.ge_s (local.get $__td) (i32.wrap_i64 (local.get $__tmp_v))))\n            (i64.store (i32.add (local.get $__tb) (i32.mul (local.get $__td) (i32.const 8))) (i64.load (i32.add (local.get $__tc) (i32.mul (local.get $__td) (i32.const 8)))))\n            (local.set $__td (i32.add (local.get $__td) (i32.const 1)))\n            (br $cp_lp)))\n          local.get $__tp\n          local.get $__tb\n          i32.store offset=0\n        end\n        local.get $__tp\n        i32.load offset=0\n        local.get $__tmp_v\n        i32.wrap_i64\n        i32.const 8\n        i32.mul\n        i32.add\n        local.get $r{val}\n        i64.store offset=0\n        local.get $__tp\n        local.get $__tmp_v\n        i64.const 1\n        i64.add\n        i64.store offset=8"
                    );
                }
                SsaInstr::ClosureMake {
                    dst,
                    helper_fn,
                    captures,
                    ..
                } => {
                    let ti = closure_table.get(helper_fn).copied().unwrap_or(0);
                    if !captures.is_empty() {
                        let _ = writeln!(
                            out,
                            "        i32.const {}\n        call $__mulk_alloc\n        local.set $__tb",
                            captures.len() * 8
                        );
                        for (ci, cr) in captures.iter().enumerate() {
                            let _ = writeln!(
                                out,
                                "        local.get $__tb\n        local.get $r{cr}\n        i64.store offset={}",
                                ci * 8
                            );
                        }
                    } else {
                        out.push_str("        i32.const 0\n        local.set $__tb\n");
                    }
                    let _ = writeln!(
                        out,
                        "        i32.const 16\n        call $__mulk_alloc\n        local.set $__tp\n        local.get $__tp\n        i64.const {ti}\n        i64.store offset=0\n        local.get $__tp\n        local.get $__tb\n        i64.extend_i32_u\n        i64.store offset=8\n        local.get $__tp\n        i64.extend_i32_u\n        local.set $r{dst}"
                    );
                }
                SsaInstr::ClosureCall {
                    dst,
                    callee,
                    fn_id,
                    args,
                    ret_ty,
                } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{callee}\n        i32.wrap_i64\n        local.set $__tp\n        local.get $__tp\n        i64.load offset=8"
                    );
                    for a in args {
                        let _ = writeln!(out, "        local.get $r{a}");
                    }
                    let _ = writeln!(
                        out,
                        "        local.get $__tp\n        i64.load offset=0\n        i32.wrap_i64\n        call_indirect (type $ssa_cls_sig_{fn_id})"
                    );
                    if let Some(d) = dst {
                        let _ = writeln!(out, "        local.set $r{d}");
                    } else if *ret_ty != SsaType::Void {
                        out.push_str("        drop\n");
                    }
                }
                SsaInstr::OptNone { dst, .. } => {
                    let _ = writeln!(
                        out,
                        "        i32.const 16\n        call $__mulk_alloc\n        local.set $__tp\n        local.get $__tp\n        i64.const 0\n        i64.store offset=0\n        local.get $__tp\n        i64.const 0\n        i64.store offset=8\n        local.get $__tp\n        i64.extend_i32_u\n        local.set $r{dst}"
                    );
                }
                SsaInstr::OptSome { dst, val, .. } => {
                    let _ = writeln!(
                        out,
                        "        i32.const 16\n        call $__mulk_alloc\n        local.set $__tp\n        local.get $__tp\n        i64.const 1\n        i64.store offset=0\n        local.get $__tp\n        local.get $r{val}\n        i64.store offset=8\n        local.get $__tp\n        i64.extend_i32_u\n        local.set $r{dst}"
                    );
                }
                SsaInstr::OptIsSome { dst, opt, .. } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{opt}\n        i32.wrap_i64\n        i64.load offset=0\n        local.set $r{dst}"
                    );
                }
                SsaInstr::OptUnwrap { dst, opt, .. } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{opt}\n        i32.wrap_i64\n        local.set $__tp\n        local.get $__tp\n        i64.load offset=0\n        i64.eqz\n        if\n          unreachable\n        end\n        local.get $__tp\n        i64.load offset=8\n        local.set $r{dst}"
                    );
                }
                SsaInstr::BytesNew { dst } => {
                    out.push_str(
                        "        i32.const 24\n        call $__mulk_alloc\n        local.set $__tp\n        i32.const 32\n        call $__mulk_alloc\n        local.set $__tb\n        local.get $__tp\n        local.get $__tb\n        i32.store offset=0\n        local.get $__tp\n        i64.const 0\n        i64.store offset=8\n        local.get $__tp\n        i64.const 32\n        i64.store offset=16\n",
                    );
                    let _ = writeln!(
                        out,
                        "        local.get $__tp\n        i64.extend_i32_u\n        local.set $r{dst}"
                    );
                }
                SsaInstr::BytesPush { buf, val, .. } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{val}\n        i64.const 0\n        i64.lt_s\n        local.get $r{val}\n        i64.const 255\n        i64.gt_s\n        i32.or\n        if\n          unreachable\n        end\n        local.get $r{buf}\n        i32.wrap_i64\n        local.set $__tp\n        local.get $__tp\n        i64.load offset=8\n        local.set $__tmp_v\n        local.get $__tmp_v\n        local.get $__tp\n        i64.load offset=16\n        i64.ge_s\n        if\n          local.get $__tp\n          i64.load offset=16\n          i32.wrap_i64\n          i32.const 2\n          i32.mul\n          local.set $__tc\n          local.get $__tp\n          local.get $__tc\n          i64.extend_i32_u\n          i64.store offset=16\n          local.get $__tc\n          call $__mulk_alloc\n          local.set $__tb\n          local.get $__tp\n          i32.load offset=0\n          local.set $__tc\n          i32.const 0\n          local.set $__td\n          (block $bcp_done (loop $bcp_lp\n            (br_if $bcp_done (i32.ge_s (local.get $__td) (i32.wrap_i64 (local.get $__tmp_v))))\n            (i32.store8 (i32.add (local.get $__tb) (local.get $__td)) (i32.load8_u (i32.add (local.get $__tc) (local.get $__td))))\n            (local.set $__td (i32.add (local.get $__td) (i32.const 1)))\n            (br $bcp_lp)))\n          local.get $__tp\n          local.get $__tb\n          i32.store offset=0\n        end\n        local.get $__tp\n        i32.load offset=0\n        local.get $__tmp_v\n        i32.wrap_i64\n        i32.add\n        local.get $r{val}\n        i32.wrap_i64\n        i32.store8 offset=0\n        local.get $__tp\n        local.get $__tmp_v\n        i64.const 1\n        i64.add\n        i64.store offset=8"
                    );
                }
                SsaInstr::BytesLen { dst, buf } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{buf}\n        i32.wrap_i64\n        i64.load offset=8\n        local.set $r{dst}"
                    );
                }
                SsaInstr::BytesGet { dst, buf, idx, .. } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{buf}\n        i32.wrap_i64\n        local.set $__tp\n        local.get $__tp\n        i64.load offset=8\n        local.set $__tmp_v\n        local.get $r{idx}\n        i64.const 0\n        i64.lt_s\n        local.get $r{idx}\n        local.get $__tmp_v\n        i64.ge_s\n        i32.or\n        if\n          unreachable\n        end\n        local.get $__tp\n        i32.load offset=0\n        local.get $r{idx}\n        i32.wrap_i64\n        i32.add\n        i32.load8_u offset=0\n        i64.extend_i32_u\n        local.set $r{dst}"
                    );
                }
                SsaInstr::BytesSet { buf, idx, val, .. } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{buf}\n        i32.wrap_i64\n        local.set $__tp\n        local.get $__tp\n        i64.load offset=8\n        local.set $__tmp_v\n        local.get $r{idx}\n        i64.const 0\n        i64.lt_s\n        local.get $r{idx}\n        local.get $__tmp_v\n        i64.ge_s\n        i32.or\n        local.get $r{val}\n        i64.const 0\n        i64.lt_s\n        local.get $r{val}\n        i64.const 255\n        i64.gt_s\n        i32.or\n        i32.or\n        if\n          unreachable\n        end\n        local.get $__tp\n        i32.load offset=0\n        local.get $r{idx}\n        i32.wrap_i64\n        i32.add\n        local.get $r{val}\n        i32.wrap_i64\n        i32.store8 offset=0"
                    );
                }
                SsaInstr::AtomicNew { dst, init } => {
                    let _ = writeln!(
                        out,
                        "        i32.const 8\n        call $__mulk_alloc\n        local.set $__tp\n        local.get $__tp\n        local.get $r{init}\n        i64.store offset=0\n        local.get $__tp\n        i64.extend_i32_u\n        local.set $r{dst}"
                    );
                }
                SsaInstr::AtomicLoad { dst, atom } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{atom}\n        i32.wrap_i64\n        i64.load offset=0\n        local.set $r{dst}"
                    );
                }
                SsaInstr::AtomicStore { atom, val } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{atom}\n        i32.wrap_i64\n        local.get $r{val}\n        i64.store offset=0"
                    );
                }
                SsaInstr::AtomicAdd {
                    dst,
                    atom,
                    delta,
                    checked,
                    ..
                } => {
                    let _ = writeln!(
                        out,
                        "        local.get $r{atom}\n        i32.wrap_i64\n        local.set $__tp\n        local.get $__tp\n        i64.load offset=0\n        local.set $r{dst}\n        local.get $r{dst}\n        local.get $r{delta}\n        i64.add\n        local.set $__tmp_v"
                    );
                    if *checked {
                        let _ = writeln!(
                            out,
                            "        local.get $__tmp_v\n        local.get $r{dst}\n        i64.xor\n        local.get $__tmp_v\n        local.get $r{delta}\n        i64.xor\n        i64.and\n        i64.const 0\n        i64.lt_s\n        if\n          unreachable\n        end"
                        );
                    }
                    let _ = writeln!(
                        out,
                        "        local.get $__tp\n        local.get $__tmp_v\n        i64.store offset=0\n        local.get $__tmp_v\n        local.set $r{dst}"
                    );
                }
                #[allow(unreachable_patterns)]
                _ => {
                    out.push_str("        unreachable\n");
                }
            }
        }
        match &bb.term {
            SsaTerm::Jump { target } => {
                let _ = writeln!(
                    out,
                    "        i64.const {target}\n        local.set $__pc\n        br $cont"
                );
            }
            SsaTerm::Branch {
                cond,
                then_bb,
                else_bb,
            } => {
                let _ = writeln!(out, "        local.get $r{cond}");
                let _ = writeln!(
                    out,
                    "        i64.const 0\n        i64.ne\n        if\n          i64.const {then_bb}\n          local.set $__pc\n        else\n          i64.const {else_bb}\n          local.set $__pc\n        end\n        br $cont"
                );
            }
            SsaTerm::Switch {
                scrutinee,
                cases,
                default_bb,
            } => {
                let _ = writeln!(
                    out,
                    "        i64.const {default_bb}\n        local.set $__pc"
                );
                for (val, tgt) in cases {
                    let _ = writeln!(
                        out,
                        "        local.get $r{scrutinee}\n        i64.const {val}\n        i64.eq\n        if\n          i64.const {tgt}\n          local.set $__pc\n          br 2\n        end"
                    );
                }
                out.push_str("        br $cont\n");
            }
            SsaTerm::Return { val: Some(r) } => {
                let _ = writeln!(out, "        local.get $r{r}\n        return");
            }
            SsaTerm::Return { val: None } => {
                out.push_str("        return\n");
            }
            SsaTerm::Unreachable => {
                out.push_str("        unreachable\n");
            }
        }
        out.push_str("      end\n");
    }
    out.push_str("    )\n");
    if func.ret_ty != SsaType::Void {
        out.push_str("    i64.const 0\n");
    }
}

fn compile_ssa_wasm_body(func: &SsaFunction, ctx: &SsaWasmCtx<'_>) -> Vec<u8> {
    let mut body = Vec::new();
    let cap_cnt = if func.is_closure {
        func.capture_tys.len() as u32
    } else {
        0
    };
    let wasm_param_cnt = (if func.is_closure { 1 } else { 0 }) + func.params.len() as u32;
    let extra_slot_cnt = (func.locals.len() as u32).saturating_sub(func.params.len() as u32);
    let reg_cnt = ssa_reg_count(func);
    let reg_base = wasm_param_cnt + extra_slot_cnt;
    let pc_local = reg_base + reg_cnt;
    let tmp_v = pc_local + 1;
    let tmp_ptr = pc_local + 2;
    let tmp_b = pc_local + 3;
    let tmp_c = pc_local + 4;
    let tmp_d = pc_local + 5;
    let total_extra_i64 = extra_slot_cnt + reg_cnt + 2;

    push_uleb(&mut body, 2); // 2 local groups: i64, i32
    push_uleb(&mut body, total_extra_i64 as u64);
    body.push(0x7e); // i64 locals
    push_uleb(&mut body, 4);
    body.push(0x7f); // 4 x i32 scratch locals

    let mut code = Vec::new();
    let reg_idx = |r: SsaReg| -> u64 { (reg_base + r) as u64 };
    let slot_local = |slot: u32| -> u64 {
        if func.is_closure {
            let p_cnt = func.params.len() as u32;
            if slot < cap_cnt {
                (wasm_param_cnt + slot) as u64
            } else if slot < cap_cnt + p_cnt {
                (1 + (slot - cap_cnt)) as u64
            } else {
                (wasm_param_cnt + cap_cnt + (slot - cap_cnt - p_cnt)) as u64
            }
        } else if slot < wasm_param_cnt {
            slot as u64
        } else {
            (wasm_param_cnt + (slot - wasm_param_cnt)) as u64
        }
    };
    let call_alloc = |code: &mut Vec<u8>, bytes: i32| {
        code.push(0x41);
        push_sleb(code, bytes as i64);
        code.push(0x10);
        push_uleb(code, ctx.alloc_idx.expect("__mulk_alloc idx required"));
    };

    if func.is_closure && cap_cnt > 0 {
        for ci in 0..cap_cnt {
            code.extend_from_slice(&[0x20, 0x00, 0xa7, 0x29, 0x03]); // local.get 0 (__env); i32.wrap_i64; i64.load align=3
            push_uleb(&mut code, (ci * 8) as u64);
            code.push(0x21);
            push_uleb(&mut code, slot_local(ci));
        }
    }

    // pc = 0
    code.push(0x42);
    push_sleb(&mut code, 0);
    code.push(0x21);
    push_uleb(&mut code, pc_local as u64);

    // loop $cfg_loop
    code.extend_from_slice(&[0x03, 0x40]);
    for bb in &func.blocks {
        // if $__pc == bb.id
        code.push(0x20);
        push_uleb(&mut code, pc_local as u64);
        code.push(0x42);
        push_sleb(&mut code, bb.id as i64);
        code.push(0x51); // i64.eq
        code.extend_from_slice(&[0x04, 0x40]);

        for instr in &bb.instrs {
            match instr {
                SsaInstr::ConstInt { dst, val } => {
                    code.push(0x42);
                    push_sleb(&mut code, *val);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::ConstFloat { dst, val } => {
                    code.push(0x42);
                    push_sleb(&mut code, i64::from_le_bytes(val.to_le_bytes()));
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::ConstBool { dst, val } => {
                    code.push(0x42);
                    push_sleb(&mut code, if *val { 1 } else { 0 });
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::ConstStr { dst, val } => {
                    let packed = ctx
                        .wasi_strs
                        .get(val)
                        .map(|&(off, len)| ((len as i64) << 32) | (off as i64))
                        .unwrap_or(0);
                    code.push(0x42);
                    push_sleb(&mut code, packed);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::IntToFloat { dst, src } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*src));
                    code.extend_from_slice(&[0xb9, 0xbd, 0x21]); // f64.convert_i64_s; i64.reinterpret_f64; local.set
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::LoadLocal { dst, slot, .. } => {
                    code.push(0x20);
                    push_uleb(&mut code, slot_local(*slot));
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::StoreLocal { slot, val, .. } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*val));
                    code.push(0x21);
                    push_uleb(&mut code, slot_local(*slot));
                }
                SsaInstr::BinOp {
                    dst,
                    op,
                    lhs,
                    rhs,
                    ty,
                } if *ty == SsaType::F64 => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*lhs));
                    code.push(0xbf); // f64.reinterpret_i64
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*rhs));
                    code.push(0xbf); // f64.reinterpret_i64
                    match op {
                        SsaBinOp::Add => code.extend_from_slice(&[0xa0, 0xbd]),
                        SsaBinOp::Sub => code.extend_from_slice(&[0xa1, 0xbd]),
                        SsaBinOp::Mul => code.extend_from_slice(&[0xa2, 0xbd]),
                        SsaBinOp::Div => code.extend_from_slice(&[0xa3, 0xbd]),
                        SsaBinOp::Eq => code.extend_from_slice(&[0x61, 0xad]),
                        SsaBinOp::Ne => code.extend_from_slice(&[0x62, 0xad]),
                        SsaBinOp::Lt => code.extend_from_slice(&[0x63, 0xad]),
                        SsaBinOp::Gt => code.extend_from_slice(&[0x64, 0xad]),
                        SsaBinOp::Le => code.extend_from_slice(&[0x65, 0xad]),
                        SsaBinOp::Ge => code.extend_from_slice(&[0x66, 0xad]),
                        _ => code.push(0x00),
                    }
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::BinOp {
                    dst, op, lhs, rhs, ..
                } => {
                    if matches!(op, SsaBinOp::Div | SsaBinOp::Mod) {
                        code.push(0x20);
                        push_uleb(&mut code, reg_idx(*rhs));
                        code.extend_from_slice(&[0x50, 0x04, 0x40, 0x00, 0x0b]); // i64.eqz; if unreachable end
                    }
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*lhs));
                    match op {
                        SsaBinOp::And | SsaBinOp::Or => {
                            code.extend_from_slice(&[0x42, 0x00, 0x52]); // lhs != 0
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*rhs));
                            code.extend_from_slice(&[0x42, 0x00, 0x52]); // rhs != 0
                            code.push(if *op == SsaBinOp::And { 0x71 } else { 0x72 });
                            code.push(0xad); // i64.extend_i32_u
                        }
                        _ => {
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*rhs));
                            match op {
                                SsaBinOp::Add => code.push(0x7c),
                                SsaBinOp::Sub => code.push(0x7d),
                                SsaBinOp::Mul => code.push(0x7e),
                                SsaBinOp::Div => code.push(0x7f),
                                SsaBinOp::Mod => code.push(0x81),
                                SsaBinOp::Eq => code.extend_from_slice(&[0x51, 0xad]),
                                SsaBinOp::Ne => code.extend_from_slice(&[0x52, 0xad]),
                                SsaBinOp::Lt => code.extend_from_slice(&[0x53, 0xad]),
                                SsaBinOp::Gt => code.extend_from_slice(&[0x55, 0xad]),
                                SsaBinOp::Le => code.extend_from_slice(&[0x57, 0xad]),
                                SsaBinOp::Ge => code.extend_from_slice(&[0x59, 0xad]),
                                _ => {}
                            }
                        }
                    }
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                    match op {
                        SsaBinOp::Add => {
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*dst));
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*lhs));
                            code.push(0x85);
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*dst));
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*rhs));
                            code.extend_from_slice(&[0x85, 0x83, 0x42, 0x00, 0x53, 0x04, 0x40, 0x00, 0x0b]);
                        }
                        SsaBinOp::Sub => {
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*lhs));
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*rhs));
                            code.push(0x85);
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*lhs));
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*dst));
                            code.extend_from_slice(&[0x85, 0x83, 0x42, 0x00, 0x53, 0x04, 0x40, 0x00, 0x0b]);
                        }
                        SsaBinOp::Mul => {
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*rhs));
                            code.extend_from_slice(&[0x42, 0x00, 0x52, 0x04, 0x40]);
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*rhs));
                            code.extend_from_slice(&[0x42, 0x7f, 0x51, 0x04, 0x40]);
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*lhs));
                            code.push(0x42);
                            push_sleb(&mut code, i64::MIN);
                            code.extend_from_slice(&[0x51, 0x04, 0x40, 0x00, 0x0b, 0x05]);
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*dst));
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*rhs));
                            code.push(0x7f);
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*lhs));
                            code.extend_from_slice(&[0x52, 0x04, 0x40, 0x00, 0x0b, 0x0b, 0x0b]);
                        }
                        _ => {}
                    }
                }
                SsaInstr::UnaryOp { dst, op, src, ty } => {
                    if *ty == SsaType::F64 && *op == SsaUnaryOp::Neg {
                        code.push(0x20);
                        push_uleb(&mut code, reg_idx(*src));
                        code.extend_from_slice(&[0xbf, 0x9a, 0xbd]); // f64.reinterpret_i64; f64.neg; i64.reinterpret_f64
                    } else {
                        match op {
                            SsaUnaryOp::Neg => {
                                code.push(0x20);
                                push_uleb(&mut code, reg_idx(*src));
                                code.push(0x42);
                                push_sleb(&mut code, i64::MIN);
                                code.extend_from_slice(&[0x51, 0x04, 0x40, 0x00, 0x0b]);
                                code.extend_from_slice(&[0x42, 0x00]); // i64.const 0
                                code.push(0x20);
                                push_uleb(&mut code, reg_idx(*src));
                                code.push(0x7d); // i64.sub
                            }
                            SsaUnaryOp::Not => {
                                code.push(0x20);
                                push_uleb(&mut code, reg_idx(*src));
                                code.extend_from_slice(&[0x50, 0xad]); // i64.eqz; i64.extend_i32_u
                            }
                        }
                    }
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::Call {
                    dst, callee, args, ..
                } => {
                    for a in args {
                        code.push(0x20);
                        push_uleb(&mut code, reg_idx(*a));
                    }
                    if let Some(&(fn_idx, has_ret)) = ctx.fns.get(callee) {
                        code.push(0x10);
                        push_uleb(&mut code, fn_idx as u64);
                        if let Some(d) = dst {
                            if has_ret {
                                code.push(0x21);
                                push_uleb(&mut code, reg_idx(*d));
                            }
                        } else if has_ret {
                            code.push(0x1a); // drop
                        }
                    } else if let Some(d) = dst {
                        code.extend_from_slice(&[0x42, 0x00, 0x21]);
                        push_uleb(&mut code, reg_idx(*d));
                    }
                }
                SsaInstr::SendConsole { val, ty } => {
                    if *ty == SsaType::Str {
                        if let Some(fw_idx) = ctx.fd_write_slot {
                            // iov[0].buf = low 32 bits of reg
                            code.extend_from_slice(&[0x41, 0x00, 0x20]);
                            push_uleb(&mut code, reg_idx(*val));
                            code.extend_from_slice(&[0xa7, 0x36, 0x02, 0x00]);
                            // iov[0].len = high 32 bits of reg
                            code.extend_from_slice(&[0x41, 0x04, 0x20]);
                            push_uleb(&mut code, reg_idx(*val));
                            code.push(0x42);
                            push_sleb(&mut code, 32);
                            code.extend_from_slice(&[0x88, 0xa7, 0x36, 0x02, 0x00]);
                            // fd_write(1, 0, 1, 8); drop
                            code.extend_from_slice(&[0x41, 0x01, 0x41, 0x00, 0x41, 0x01, 0x41, 0x08, 0x10]);
                            push_uleb(&mut code, fw_idx);
                            code.push(0x1a);
                        }
                    } else if *ty == SsaType::Bool {
                        if let Some(b_idx) = ctx.print_bool_idx {
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*val));
                            code.push(0x10);
                            push_uleb(&mut code, b_idx);
                        }
                    } else if *ty == SsaType::F64 {
                        if let Some(f_idx) = ctx.print_f64_idx {
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*val));
                            code.push(0x10);
                            push_uleb(&mut code, f_idx);
                        }
                    } else if let Some(p_idx) = ctx.print_i64_idx {
                        code.push(0x20);
                        push_uleb(&mut code, reg_idx(*val));
                        code.push(0x10);
                        push_uleb(&mut code, p_idx);
                    }
                }
                SsaInstr::RecordLit { dst, fields, .. } => {
                    call_alloc(&mut code, (fields.len().max(1) * 8) as i32);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    for (fi, fr) in fields.iter().enumerate() {
                        code.push(0x20);
                        push_uleb(&mut code, tmp_ptr as u64);
                        code.push(0x20);
                        push_uleb(&mut code, reg_idx(*fr));
                        code.extend_from_slice(&[0x37, 0x03]); // i64.store align=3
                        push_uleb(&mut code, (fi * 8) as u64);
                    }
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0xad); // i64.extend_i32_u
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::FieldGet {
                    dst,
                    obj,
                    field_idx,
                    ..
                } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*obj));
                    code.extend_from_slice(&[0xa7, 0x29, 0x03]); // i32.wrap_i64; i64.load align=3
                    push_uleb(&mut code, (*field_idx as u64) * 8);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::FieldSet {
                    dst,
                    obj,
                    rec_id,
                    field_idx,
                    val,
                } => {
                    let nf = ctx.ssa.records[*rec_id as usize].fields.len();
                    call_alloc(&mut code, (nf.max(1) * 8) as i32);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*obj));
                    code.push(0xa7);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_b as u64);
                    for i in 0..nf {
                        let off = (i * 8) as u64;
                        code.push(0x20);
                        push_uleb(&mut code, tmp_ptr as u64);
                        if i == *field_idx as usize {
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*val));
                        } else {
                            code.push(0x20);
                            push_uleb(&mut code, tmp_b as u64);
                            code.extend_from_slice(&[0x29, 0x03]);
                            push_uleb(&mut code, off);
                        }
                        code.extend_from_slice(&[0x37, 0x03]);
                        push_uleb(&mut code, off);
                    }
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0xad);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::EnumConstruct {
                    dst, tag, fields, ..
                } => {
                    call_alloc(&mut code, ((1 + fields.len()) * 8) as i32);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x42);
                    push_sleb(&mut code, *tag);
                    code.extend_from_slice(&[0x37, 0x03, 0x00]); // offset=0
                    for (fi, fr) in fields.iter().enumerate() {
                        code.push(0x20);
                        push_uleb(&mut code, tmp_ptr as u64);
                        code.push(0x20);
                        push_uleb(&mut code, reg_idx(*fr));
                        code.extend_from_slice(&[0x37, 0x03]);
                        push_uleb(&mut code, ((1 + fi) * 8) as u64);
                    }
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0xad);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::EnumTag { dst, obj, .. } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*obj));
                    code.extend_from_slice(&[0xa7, 0x29, 0x03, 0x00, 0x21]);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::EnumFieldGet {
                    dst,
                    obj,
                    field_idx,
                    ..
                } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*obj));
                    code.extend_from_slice(&[0xa7, 0x29, 0x03]);
                    push_uleb(&mut code, ((1 + *field_idx) as u64) * 8);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::ArrayLit { dst, elems, .. } => {
                    let len = elems.len() as i64;
                    let cap = len.max(4);
                    call_alloc(&mut code, 24);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    call_alloc(&mut code, (cap * 8) as i32);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_b as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_b as u64);
                    code.extend_from_slice(&[0x36, 0x02, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x42);
                    push_sleb(&mut code, len);
                    code.extend_from_slice(&[0x37, 0x03, 0x08]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x42);
                    push_sleb(&mut code, cap);
                    code.extend_from_slice(&[0x37, 0x03, 0x10]);
                    for (i, er) in elems.iter().enumerate() {
                        code.push(0x20);
                        push_uleb(&mut code, tmp_b as u64);
                        code.push(0x20);
                        push_uleb(&mut code, reg_idx(*er));
                        code.extend_from_slice(&[0x37, 0x03]);
                        push_uleb(&mut code, (i * 8) as u64);
                    }
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0xad);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::ListNew { dst, .. } => {
                    call_alloc(&mut code, 24);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    call_alloc(&mut code, 64);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_b as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_b as u64);
                    code.extend_from_slice(&[0x36, 0x02, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x42, 0x00, 0x37, 0x03, 0x08]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x42, 0x08, 0x37, 0x03, 0x10]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0xad);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::ArrayLen { dst, arr, .. } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*arr));
                    code.extend_from_slice(&[0xa7, 0x29, 0x03, 0x08, 0x21]);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::ArrayGet { dst, arr, idx, .. } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*arr));
                    code.push(0xa7);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x08, 0x21]);
                    push_uleb(&mut code, tmp_v as u64);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.extend_from_slice(&[0x42, 0x00, 0x53]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.extend_from_slice(&[0x59, 0x72, 0x04, 0x40, 0x00, 0x0b]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x28, 0x02, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.extend_from_slice(&[0xa7, 0x41, 0x08, 0x6c, 0x6a, 0x29, 0x03, 0x00, 0x21]);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::ArraySet { arr, idx, val, .. } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*arr));
                    code.push(0xa7);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x08, 0x21]);
                    push_uleb(&mut code, tmp_v as u64);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.extend_from_slice(&[0x42, 0x00, 0x53]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.extend_from_slice(&[0x59, 0x72, 0x04, 0x40, 0x00, 0x0b]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x28, 0x02, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.extend_from_slice(&[0xa7, 0x41, 0x08, 0x6c, 0x6a]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*val));
                    code.extend_from_slice(&[0x37, 0x03, 0x00]);
                }
                SsaInstr::ListPush { arr, val, .. } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*arr));
                    code.push(0xa7);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x08, 0x21]);
                    push_uleb(&mut code, tmp_v as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x10, 0x59, 0x04, 0x40]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x10, 0xa7, 0x41, 0x02, 0x6c, 0x21]);
                    push_uleb(&mut code, tmp_c as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_c as u64);
                    code.extend_from_slice(&[0xad, 0x37, 0x03, 0x10]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_c as u64);
                    code.extend_from_slice(&[0x41, 0x08, 0x6c, 0x10]);
                    push_uleb(&mut code, ctx.alloc_idx.expect("__mulk_alloc idx required"));
                    code.push(0x21);
                    push_uleb(&mut code, tmp_b as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x28, 0x02, 0x00, 0x21]);
                    push_uleb(&mut code, tmp_c as u64);
                    code.push(0x41);
                    push_sleb(&mut code, 0);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_d as u64);
                    code.extend_from_slice(&[0x02, 0x40, 0x03, 0x40]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_d as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.extend_from_slice(&[0xa7, 0x4e, 0x0d, 0x01]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_b as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_d as u64);
                    code.extend_from_slice(&[0x41, 0x08, 0x6c, 0x6a]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_c as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_d as u64);
                    code.extend_from_slice(&[0x41, 0x08, 0x6c, 0x6a, 0x29, 0x03, 0x00, 0x37, 0x03, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_d as u64);
                    code.extend_from_slice(&[0x41, 0x01, 0x6a, 0x21]);
                    push_uleb(&mut code, tmp_d as u64);
                    code.extend_from_slice(&[0x0c, 0x00, 0x0b, 0x0b]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_b as u64);
                    code.extend_from_slice(&[0x36, 0x02, 0x00, 0x0b]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x28, 0x02, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.extend_from_slice(&[0xa7, 0x41, 0x08, 0x6c, 0x6a]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*val));
                    code.extend_from_slice(&[0x37, 0x03, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.extend_from_slice(&[0x42, 0x01, 0x7c, 0x37, 0x03, 0x08]);
                }
                SsaInstr::ClosureMake {
                    dst,
                    helper_fn,
                    captures,
                    ..
                } => {
                    let ti = ctx.closure_table.get(helper_fn).copied().unwrap_or(0) as i64;
                    if !captures.is_empty() {
                        call_alloc(&mut code, (captures.len() * 8) as i32);
                        code.push(0x21);
                        push_uleb(&mut code, tmp_b as u64);
                        for (ci, cr) in captures.iter().enumerate() {
                            code.push(0x20);
                            push_uleb(&mut code, tmp_b as u64);
                            code.push(0x20);
                            push_uleb(&mut code, reg_idx(*cr));
                            code.extend_from_slice(&[0x37, 0x03]);
                            push_uleb(&mut code, (ci * 8) as u64);
                        }
                    } else {
                        code.extend_from_slice(&[0x41, 0x00, 0x21]);
                        push_uleb(&mut code, tmp_b as u64);
                    }
                    call_alloc(&mut code, 16);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x42);
                    push_sleb(&mut code, ti);
                    code.extend_from_slice(&[0x37, 0x03, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_b as u64);
                    code.extend_from_slice(&[0xad, 0x37, 0x03, 0x08]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0xad);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::ClosureCall {
                    dst,
                    callee,
                    fn_id,
                    args,
                    ret_ty,
                } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*callee));
                    code.push(0xa7);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x08]); // push env (i64)
                    for a in args {
                        code.push(0x20);
                        push_uleb(&mut code, reg_idx(*a));
                    }
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x00, 0xa7, 0x11]); // table idx (i32); call_indirect
                    push_uleb(&mut code, ctx.closure_type_ids[*fn_id as usize]);
                    code.push(0x00); // table 0
                    if let Some(d) = dst {
                        code.push(0x21);
                        push_uleb(&mut code, reg_idx(*d));
                    } else if *ret_ty != SsaType::Void {
                        code.push(0x1a);
                    }
                }
                SsaInstr::OptNone { dst, .. } => {
                    call_alloc(&mut code, 16);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x42, 0x00, 0x37, 0x03, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x42, 0x00, 0x37, 0x03, 0x08]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0xad);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::OptSome { dst, val, .. } => {
                    call_alloc(&mut code, 16);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x42, 0x01, 0x37, 0x03, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*val));
                    code.extend_from_slice(&[0x37, 0x03, 0x08]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0xad);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::OptIsSome { dst, opt, .. } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*opt));
                    code.extend_from_slice(&[0xa7, 0x29, 0x03, 0x00, 0x21]);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::OptUnwrap { dst, opt, .. } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*opt));
                    code.push(0xa7);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x00, 0x50, 0x04, 0x40, 0x00, 0x0b]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x08, 0x21]);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::BytesNew { dst } => {
                    call_alloc(&mut code, 24);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    call_alloc(&mut code, 32);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_b as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_b as u64);
                    code.extend_from_slice(&[0x36, 0x02, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x42, 0x00, 0x37, 0x03, 0x08]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x42);
                    push_sleb(&mut code, 32);
                    code.extend_from_slice(&[0x37, 0x03, 0x10]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0xad);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::BytesPush { buf, val, .. } => {
                    // Range check 0 <= val <= 255
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*val));
                    code.extend_from_slice(&[0x42, 0x00, 0x53]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*val));
                    code.push(0x42);
                    push_sleb(&mut code, 255);
                    code.extend_from_slice(&[0x55, 0x72, 0x04, 0x40, 0x00, 0x0b]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*buf));
                    code.push(0xa7);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x08, 0x21]);
                    push_uleb(&mut code, tmp_v as u64);
                    // if len >= cap
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x10, 0x59, 0x04, 0x40]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x10, 0xa7, 0x41, 0x02, 0x6c, 0x21]);
                    push_uleb(&mut code, tmp_c as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_c as u64);
                    code.extend_from_slice(&[0xad, 0x37, 0x03, 0x10]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_c as u64);
                    code.push(0x10);
                    push_uleb(&mut code, ctx.alloc_idx.expect("__mulk_alloc idx required"));
                    code.push(0x21);
                    push_uleb(&mut code, tmp_b as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x28, 0x02, 0x00, 0x21]);
                    push_uleb(&mut code, tmp_c as u64);
                    code.push(0x41);
                    push_sleb(&mut code, 0);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_d as u64);
                    code.extend_from_slice(&[0x02, 0x40, 0x03, 0x40]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_d as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.extend_from_slice(&[0xa7, 0x4e, 0x0d, 0x01]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_b as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_d as u64);
                    code.push(0x6a);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_c as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_d as u64);
                    code.extend_from_slice(&[0x6a, 0x2d, 0x00, 0x00, 0x3a, 0x00, 0x00]); // i32.load8_u; i32.store8
                    code.push(0x20);
                    push_uleb(&mut code, tmp_d as u64);
                    code.extend_from_slice(&[0x41, 0x01, 0x6a, 0x21]);
                    push_uleb(&mut code, tmp_d as u64);
                    code.extend_from_slice(&[0x0c, 0x00, 0x0b, 0x0b]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_b as u64);
                    code.extend_from_slice(&[0x36, 0x02, 0x00, 0x0b]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x28, 0x02, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.extend_from_slice(&[0xa7, 0x6a]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*val));
                    code.extend_from_slice(&[0xa7, 0x3a, 0x00, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.extend_from_slice(&[0x42, 0x01, 0x7c, 0x37, 0x03, 0x08]);
                }
                SsaInstr::BytesLen { dst, buf } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*buf));
                    code.extend_from_slice(&[0xa7, 0x29, 0x03, 0x08, 0x21]);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::BytesGet { dst, buf, idx, .. } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*buf));
                    code.push(0xa7);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x08, 0x21]);
                    push_uleb(&mut code, tmp_v as u64);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.extend_from_slice(&[0x42, 0x00, 0x53]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.extend_from_slice(&[0x59, 0x72, 0x04, 0x40, 0x00, 0x0b]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x28, 0x02, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.extend_from_slice(&[0xa7, 0x6a, 0x2d, 0x00, 0x00, 0xad, 0x21]);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::BytesSet { buf, idx, val, .. } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*buf));
                    code.push(0xa7);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x08, 0x21]);
                    push_uleb(&mut code, tmp_v as u64);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.extend_from_slice(&[0x42, 0x00, 0x53]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.extend_from_slice(&[0x59, 0x72]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*val));
                    code.extend_from_slice(&[0x42, 0x00, 0x53]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*val));
                    code.push(0x42);
                    push_sleb(&mut code, 255);
                    code.extend_from_slice(&[0x55, 0x72, 0x72, 0x04, 0x40, 0x00, 0x0b]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x28, 0x02, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*idx));
                    code.push(0xa7);
                    code.push(0x6a);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*val));
                    code.extend_from_slice(&[0xa7, 0x3a, 0x00, 0x00]);
                }
                SsaInstr::AtomicNew { dst, init } => {
                    call_alloc(&mut code, 8);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*init));
                    code.extend_from_slice(&[0x37, 0x03, 0x00]);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0xad);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::AtomicLoad { dst, atom } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*atom));
                    code.extend_from_slice(&[0xa7, 0x29, 0x03, 0x00, 0x21]);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                SsaInstr::AtomicStore { atom, val } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*atom));
                    code.push(0xa7);
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*val));
                    code.extend_from_slice(&[0x37, 0x03, 0x00]);
                }
                SsaInstr::AtomicAdd {
                    dst,
                    atom,
                    delta,
                    checked,
                    ..
                } => {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*atom));
                    code.push(0xa7);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.extend_from_slice(&[0x29, 0x03, 0x00, 0x21]);
                    push_uleb(&mut code, reg_idx(*dst));
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*dst));
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*delta));
                    code.push(0x7c);
                    code.push(0x21);
                    push_uleb(&mut code, tmp_v as u64);
                    if *checked {
                        code.push(0x20);
                        push_uleb(&mut code, tmp_v as u64);
                        code.push(0x20);
                        push_uleb(&mut code, reg_idx(*dst));
                        code.push(0x85);
                        code.push(0x20);
                        push_uleb(&mut code, tmp_v as u64);
                        code.push(0x20);
                        push_uleb(&mut code, reg_idx(*delta));
                        code.extend_from_slice(&[0x85, 0x83, 0x42, 0x00, 0x53, 0x04, 0x40, 0x00, 0x0b]);
                    }
                    code.push(0x20);
                    push_uleb(&mut code, tmp_ptr as u64);
                    code.push(0x20);
                    push_uleb(&mut code, tmp_v as u64);
                    code.extend_from_slice(&[0x37, 0x03, 0x00, 0x20]);
                    push_uleb(&mut code, tmp_v as u64);
                    code.push(0x21);
                    push_uleb(&mut code, reg_idx(*dst));
                }
                #[allow(unreachable_patterns)]
                _ => {
                    code.push(0x00);
                }
            }
        }
        match &bb.term {
            SsaTerm::Jump { target } => {
                code.push(0x42);
                push_sleb(&mut code, *target as i64);
                code.push(0x21);
                push_uleb(&mut code, pc_local as u64);
                code.extend_from_slice(&[0x0c, 0x01]); // br 1 (re-enter $cfg_loop)
            }
            SsaTerm::Branch {
                cond,
                then_bb,
                else_bb,
            } => {
                code.push(0x20);
                push_uleb(&mut code, reg_idx(*cond));
                code.extend_from_slice(&[0x42, 0x00, 0x52]); // cond != 0
                code.extend_from_slice(&[0x04, 0x40]); // if
                code.push(0x42);
                push_sleb(&mut code, *then_bb as i64);
                code.push(0x21);
                push_uleb(&mut code, pc_local as u64);
                code.push(0x05); // else
                code.push(0x42);
                push_sleb(&mut code, *else_bb as i64);
                code.push(0x21);
                push_uleb(&mut code, pc_local as u64);
                code.push(0x0b); // end if
                code.extend_from_slice(&[0x0c, 0x01]); // br 1 (re-enter $cfg_loop)
            }
            SsaTerm::Switch {
                scrutinee,
                cases,
                default_bb,
            } => {
                code.push(0x42);
                push_sleb(&mut code, *default_bb as i64);
                code.push(0x21);
                push_uleb(&mut code, pc_local as u64);
                for (val, tgt) in cases {
                    code.push(0x20);
                    push_uleb(&mut code, reg_idx(*scrutinee));
                    code.push(0x42);
                    push_sleb(&mut code, *val);
                    code.push(0x51); // i64.eq
                    code.extend_from_slice(&[0x04, 0x40]); // if
                    code.push(0x42);
                    push_sleb(&mut code, *tgt as i64);
                    code.push(0x21);
                    push_uleb(&mut code, pc_local as u64);
                    code.extend_from_slice(&[0x0c, 0x02]); // br 2 (re-enter $cfg_loop)
                    code.push(0x0b); // end if
                }
                code.extend_from_slice(&[0x0c, 0x01]); // br 1 (default_bb)
            }
            SsaTerm::Return { val: Some(r) } => {
                code.push(0x20);
                push_uleb(&mut code, reg_idx(*r));
                code.push(0x0f); // return
            }
            SsaTerm::Return { val: None } => {
                code.push(0x0f); // return
            }
            SsaTerm::Unreachable => {
                code.push(0x00);
            }
        }
        code.push(0x0b); // end if
    }
    code.push(0x0b); // end loop
    if func.ret_ty != SsaType::Void {
        code.extend_from_slice(&[0x42, 0x00]); // default i64.const 0 on loop fallthrough
    }
    code.push(0x0b); // end func

    body.extend_from_slice(&code);
    body
}
