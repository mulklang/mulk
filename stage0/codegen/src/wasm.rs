use std::collections::{HashMap, HashSet};

use mulk_ast::{BinaryOp, Block, Expr, ExprKind, FuncDecl, Item, Module, Stmt, UnaryOp};

use crate::ir::verify_backend_ir;

#[derive(Debug, Default, Clone, Copy)]
struct WasiImports {
    fd_write: bool,
    clock: bool,
    random: bool,
    args: bool,
    environ: bool,
    http: bool,
    sockets: bool,
}

impl WasiImports {
    fn any_mem(self) -> bool {
        self.fd_write || self.clock || self.random || self.args || self.environ || self.http || self.sockets
    }

    fn count(self) -> usize {
        usize::from(self.fd_write)
            + usize::from(self.clock)
            + usize::from(self.random)
            + usize::from(self.args)
            + usize::from(self.environ)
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
    for it in &module.items {
        match it {
            Item::Func(f) => collect_wasi_uses_block(&f.body, &mut uses),
            Item::Task(t) => collect_wasi_uses_block(&t.body, &mut uses),
            _ => {}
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
        http: alloc(uses.http),
        sockets: alloc(uses.sockets),
    };
    (slots, next as usize)
}

fn select_wasm_start_target(module: &Module) -> Option<(String, usize, bool)> {
    let mut unit_idx = 0usize;
    let mut main_target: Option<(String, usize, bool)> = None;
    let mut first_task: Option<(String, usize, bool)> = None;
    let mut first_zero_arg_fn: Option<(String, usize, bool)> = None;

    for item in &module.items {
        match item {
            Item::Func(f) => {
                if f.params.is_empty() {
                    let entry = (f.name.clone(), unit_idx, f.return_type.is_some());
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
                let entry = (t.name.clone(), unit_idx, false);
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

/// Emits human-readable WAT (`wasm32-wasip3`) text representation for inspection/debugging.
pub fn emit_wat_wasip3(module: &Module) -> String {
    let ir = verify_backend_ir(module, &[], Some("wasm32-wasip3"));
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
    let (str_data, str_map) = collect_wasi_strings(module);
    let uses = collect_wasi_uses(module, !str_map.is_empty());
    let fn_indices = collect_fn_indices(module, uses.count());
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
    if uses.http {
        out.push_str("  (import \"wasi:http/outgoing-handler@0.2.0\" \"handle\" (func $wasi_http_handle (param i32 i32) (result i32)))\n");
    }
    if uses.sockets {
        out.push_str("  (import \"wasi:sockets/tcp@0.2.0\" \"start-connect\" (func $wasi_tcp_connect (param i32 i32 i32) (result i32)))\n");
    }
    out.push_str("  (memory (export \"memory\") 1)\n");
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
                let mut wat_fn = Vec::new();
                let mut wat_ctx = WatEmitCtx {
                    fns: &fn_indices,
                    wasi_strs: &str_map,
                    str_vars: HashMap::new(),
                    locals: HashMap::new(),
                    extra: Vec::new(),
                    out: &mut wat_fn,
                };
                for p in &f.params {
                    wat_ctx.locals.insert(p.name.clone(), wat_ctx.locals.len());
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
                let mut wat_fn = Vec::new();
                let mut wat_ctx = WatEmitCtx {
                    fns: &fn_indices,
                    wasi_strs: &str_map,
                    str_vars: HashMap::new(),
                    locals: HashMap::new(),
                    extra: Vec::new(),
                    out: &mut wat_fn,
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
            _ => {}
        }
    }

    if uses.fd_write {
        out.push_str(
            "  (func $wasi_print_i64 (param $val i64)\n\
             \x20   (local $pos i32) (local $neg i32) (local $n i64) (local $d i32) (local $len i32)\n\
             \x20   (local.set $pos (i32.const 95))\n\
             \x20   (i32.store8 (i32.const 95) (i32.const 10))\n\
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
             \x20   (local.set $len (i32.sub (i32.const 96) (local.get $pos)))\n\
             \x20   (i32.store (i32.const 0) (local.get $pos))\n\
             \x20   (i32.store (i32.const 4) (local.get $len))\n\
             \x20   (drop (call $wasi_fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8)))\n\
             \x20 )\n",
        );
    }

    if !exports.iter().any(|n| n == "_start") {
        let start_target = select_wasm_start_target(module);
        out.push_str("  (func $_start (export \"_start\")\n");
        if let Some((entry, _, has_ret)) = start_target {
            if has_ret {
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
    out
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
    str_vars: HashMap<String, String>,
    locals: HashMap<String, usize>,
    extra: Vec<String>,
    out: &'a mut Vec<String>,
}

fn emit_wat_block(block: &Block, ctx: &mut WatEmitCtx<'_>, indent: usize) {
    let pad = " ".repeat(indent);
    for st in &block.stmts {
        match st {
            Stmt::Let { name, value, .. } => {
                match &value.kind {
                    ExprKind::String(s) => {
                        ctx.str_vars.insert(name.clone(), s.clone());
                    }
                    ExprKind::Ident(v) if ctx.str_vars.contains_key(v) => {
                        if let Some(s) = ctx.str_vars.get(v).cloned() {
                            ctx.str_vars.insert(name.clone(), s);
                        }
                    }
                    _ => {
                        ctx.str_vars.remove(name);
                    }
                }
                if !ctx.locals.contains_key(name) {
                    let id = ctx.locals.len();
                    ctx.locals.insert(name.clone(), id);
                    ctx.extra.push(name.clone());
                }
                emit_wat_expr(value, ctx.fns, &ctx.locals, ctx.out, indent);
                ctx.out.push(format!("{}local.set ${}", pad, name));
            }
            Stmt::Assign { target, value, .. } => {
                if let ExprKind::Ident(n) = &target.kind {
                    if !ctx.locals.contains_key(n) {
                        let id = ctx.locals.len();
                        ctx.locals.insert(n.clone(), id);
                        ctx.extra.push(n.clone());
                    }
                    emit_wat_expr(value, ctx.fns, &ctx.locals, ctx.out, indent);
                    ctx.out.push(format!("{}local.set ${}", pad, n));
                }
            }
            Stmt::Return { value: Some(v), .. } => {
                emit_wat_expr(v, ctx.fns, &ctx.locals, ctx.out, indent);
                ctx.out.push(format!("{}return", pad));
            }
            Stmt::Return { value: None, .. } => ctx.out.push(format!("{}return", pad)),
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                emit_wat_expr(cond, ctx.fns, &ctx.locals, ctx.out, indent);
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
                emit_wat_expr(cond, ctx.fns, &ctx.locals, ctx.out, indent + 4);
                ctx.out.push(format!("{}    i64.eqz", pad));
                ctx.out.push(format!("{}    br_if $brk", pad));
                emit_wat_block(body, ctx, indent + 4);
                ctx.out.push(format!("{}    br $cont", pad));
                ctx.out.push(format!("{}  end", pad));
                ctx.out.push(format!("{}end", pad));
            }
            Stmt::ForEach { body, .. } => {
                emit_wat_block(body, ctx, indent);
            }
            Stmt::For {
                var,
                start,
                end,
                inclusive,
                body,
                ..
            } => {
                if !ctx.locals.contains_key(var) {
                    let id = ctx.locals.len();
                    ctx.locals.insert(var.clone(), id);
                    ctx.extra.push(var.clone());
                }
                emit_wat_expr(start, ctx.fns, &ctx.locals, ctx.out, indent);
                ctx.out.push(format!("{}local.set ${}", pad, var));
                ctx.out.push(format!("{}block $brk", pad));
                ctx.out.push(format!("{}  loop $cont", pad));
                ctx.out.push(format!("{}    local.get ${}", pad, var));
                emit_wat_expr(end, ctx.fns, &ctx.locals, ctx.out, indent + 4);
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
            Stmt::Block(b) | Stmt::Structured { body: b, .. } | Stmt::Cleanup { body: b, .. } => {
                emit_wat_block(b, ctx, indent);
            }
            Stmt::Expr { expr, .. } => {
                if let ExprKind::Call { callee, .. } = &expr.kind {
                    if let ExprKind::Ident(n) = &callee.kind {
                        if let Some((_, has_ret)) = ctx.fns.get(n) {
                            emit_wat_expr(expr, ctx.fns, &ctx.locals, ctx.out, indent);
                            if *has_ret {
                                ctx.out.push(format!("{}drop", pad));
                            }
                            continue;
                        }
                    }
                }
                emit_wat_expr(expr, ctx.fns, &ctx.locals, ctx.out, indent);
                ctx.out.push(format!("{}drop", pad));
            }
            Stmt::Send { target, value, .. } => {
                if matches!(&target.kind, ExprKind::Ident(id) if id == "console" || id == "stdout") {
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
                        }
                    } else {
                        emit_wat_expr(value, ctx.fns, &ctx.locals, ctx.out, indent);
                        ctx.out.push(format!("{}call $wasi_print_i64", pad));
                    }
                }
            }
            _ => {}
        }
    }
}

fn emit_wat_expr(
    expr: &Expr,
    fns: &HashMap<String, (usize, bool)>,
    locals: &HashMap<String, usize>,
    out: &mut Vec<String>,
    indent: usize,
) {
    let pad = " ".repeat(indent);
    match &expr.kind {
        ExprKind::Int { raw, .. } => {
            let v = raw.replace('_', "").parse::<i64>().unwrap_or(0);
            out.push(format!("{}i64.const {}", pad, v));
        }
        ExprKind::Bool(b) => out.push(format!("{}i64.const {}", pad, if *b { 1 } else { 0 })),
        ExprKind::Ident(s) => {
            if locals.contains_key(s) {
                out.push(format!("{}local.get ${}", pad, s));
            } else {
                out.push(format!("{}i64.const 0", pad));
            }
        }
        ExprKind::Paren(inner) | ExprKind::Ownership { expr: inner, .. } | ExprKind::Secret(inner) => {
            emit_wat_expr(inner, fns, locals, out, indent);
        }
        ExprKind::Unary { op, expr: inner } => match op {
            UnaryOp::Neg => {
                out.push(format!("{}i64.const 0", pad));
                emit_wat_expr(inner, fns, locals, out, indent);
                out.push(format!("{}i64.sub", pad));
            }
            UnaryOp::Not => {
                emit_wat_expr(inner, fns, locals, out, indent);
                out.push(format!("{}i64.eqz", pad));
                out.push(format!("{}i64.extend_i32_u", pad));
            }
        },
        ExprKind::Binary { op, left, right } => {
            emit_wat_expr(left, fns, locals, out, indent);
            emit_wat_expr(right, fns, locals, out, indent);
            let instr = match op {
                BinaryOp::Add => "i64.add",
                BinaryOp::Sub => "i64.sub",
                BinaryOp::Mul => "i64.mul",
                BinaryOp::Div => "i64.div_s",
                BinaryOp::Mod => "i64.rem_s",
                BinaryOp::Eq => "i64.eq\n    i64.extend_i32_u",
                BinaryOp::Ne => "i64.ne\n    i64.extend_i32_u",
                BinaryOp::Lt => "i64.lt_s\n    i64.extend_i32_u",
                BinaryOp::Le => "i64.le_s\n    i64.extend_i32_u",
                BinaryOp::Gt => "i64.gt_s\n    i64.extend_i32_u",
                BinaryOp::Ge => "i64.ge_s\n    i64.extend_i32_u",
                BinaryOp::And => "i64.and",
                BinaryOp::Or => "i64.or",
            };
            out.push(format!("{}{}", pad, instr));
        }
        ExprKind::Call { callee, args } => {
            if let ExprKind::Ident(n) = &callee.kind {
                if n == "monotonicNs" && args.is_empty() {
                    out.push(format!("{}i32.const 1", pad));
                    out.push(format!("{}i64.const 0", pad));
                    out.push(format!("{}i32.const 16", pad));
                    out.push(format!("{}call $wasi_clock_time_get", pad));
                    out.push(format!("{}drop", pad));
                    out.push(format!("{}i32.const 16", pad));
                    out.push(format!("{}i64.load", pad));
                    return;
                }
                if (n == "csprngU64" || n == "randomU64") && args.is_empty() {
                    out.push(format!("{}i32.const 24", pad));
                    out.push(format!("{}i32.const 8", pad));
                    out.push(format!("{}call $wasi_random_get", pad));
                    out.push(format!("{}drop", pad));
                    out.push(format!("{}i32.const 24", pad));
                    out.push(format!("{}i64.load", pad));
                    return;
                }
                if (n == "osArgsCount" || n == "osArgCount" || n == "argsCount") && args.is_empty() {
                    out.push(format!("{}i32.const 32", pad));
                    out.push(format!("{}i32.const 36", pad));
                    out.push(format!("{}call $wasi_args_sizes_get", pad));
                    out.push(format!("{}drop", pad));
                    out.push(format!("{}i32.const 32", pad));
                    out.push(format!("{}i64.load32_u", pad));
                    return;
                }
                if (n == "osEnvCount" || n == "envCount") && args.is_empty() {
                    out.push(format!("{}i32.const 40", pad));
                    out.push(format!("{}i32.const 44", pad));
                    out.push(format!("{}call $wasi_environ_sizes_get", pad));
                    out.push(format!("{}drop", pad));
                    out.push(format!("{}i32.const 40", pad));
                    out.push(format!("{}i64.load32_u", pad));
                    return;
                }
                if n == "httpGetStatus" || n == "httpPostJson" {
                    out.push(format!("{}i32.const 48", pad));
                    out.push(format!("{}i32.const 0", pad));
                    out.push(format!("{}call $wasi_http_handle", pad));
                    out.push(format!("{}i64.extend_i32_s", pad));
                    return;
                }
                if n == "tcpConnect" {
                    out.push(format!("{}i32.const 48", pad));
                    if args.len() >= 2 {
                        emit_wat_expr(&args[1].value, fns, locals, out, indent);
                        out.push(format!("{}i32.wrap_i64", pad));
                    } else {
                        out.push(format!("{}i32.const 80", pad));
                    }
                    out.push(format!("{}i32.const 56", pad));
                    out.push(format!("{}call $wasi_tcp_connect", pad));
                    out.push(format!("{}i64.extend_i32_s", pad));
                    return;
                }
                if fns.contains_key(n) {
                    for a in args {
                        emit_wat_expr(&a.value, fns, locals, out, indent);
                    }
                    out.push(format!("{}call ${}", pad, n));
                    return;
                }
            }
            out.push(format!("{}i64.const 0", pad));
        }
        _ => out.push(format!("{}i64.const 0", pad)),
    }
}

/// Emits a valid WebAssembly v1 binary module (`\0asm\x01\0\0\0`) targeting `wasm32-wasip3`.
/// Compiles functions/tasks (`params`, locals, arithmetic, `if`/`else`, `for`/`while`, `return`, `call`) plus WASI `_start`.
pub fn emit_wasm_wasip3(module: &Module) -> Vec<u8> {
    let ir = verify_backend_ir(module, &[], Some("wasm32-wasip3"));
    let _ = &ir.tasks;

    let mut wasm = vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
    let (wasi_data, wasi_strs) = collect_wasi_strings(module);
    let has_wasi_io = !wasi_strs.is_empty();
    let uses = collect_wasi_uses(module, has_wasi_io);
    let _unused_mem_check = uses.any_mem();
    let (slots, import_offset) = assign_wasi_slots(uses);
    let fn_indices = collect_fn_indices(module, import_offset);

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
    let sig_i64_to_void = if has_print_i64 {
        Some(intern_raw_sig(vec![0x7e], vec![]))
    } else {
        None
    };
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
    let sig_i32_i32_to_i32 = if uses.random || uses.args || uses.environ || uses.http {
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
    let user_and_start_fns = units.len() + usize::from(!has_explicit_start);
    let print_i64_fn_idx = if has_print_i64 {
        Some((import_offset + user_and_start_fns) as u64)
    } else {
        None
    };
    let total_fns = user_and_start_fns + usize::from(has_print_i64);
    let mut func_sec = Vec::new();
    push_uleb(&mut func_sec, total_fns as u64);
    for tid in &fn_type_ids {
        push_uleb(&mut func_sec, *tid);
    }
    if !has_explicit_start {
        push_uleb(&mut func_sec, void_sig);
    }
    if let Some(psig) = sig_i64_to_void {
        push_uleb(&mut func_sec, psig);
    }
    emit_wasm_section(&mut wasm, 3, &func_sec);

    // Section 5: Memory (1 x 64 KiB page for WASI linear I/O & scratchpad — required by WASI hosts)
    let has_mem = true;
    emit_wasm_section(&mut wasm, 5, &[0x01, 0x00, 0x01]);

    // Section 7: Export
    let mut exp_sec = Vec::new();
    let exp_count = user_and_start_fns + usize::from(has_mem);
    push_uleb(&mut exp_sec, exp_count as u64);
    for (idx, name) in names.iter().enumerate() {
        push_wasm_str(&mut exp_sec, name);
        exp_sec.push(0x00);
        push_uleb(&mut exp_sec, (idx + import_offset) as u64);
    }
    if !has_explicit_start {
        push_wasm_str(&mut exp_sec, "_start");
        exp_sec.push(0x00);
        push_uleb(&mut exp_sec, (units.len() + import_offset) as u64);
    }
    push_wasm_str(&mut exp_sec, "memory");
    exp_sec.extend_from_slice(&[0x02, 0x00]);
    emit_wasm_section(&mut wasm, 7, &exp_sec);

    // Section 10: Code
    let mut code_sec = Vec::new();
    push_uleb(&mut code_sec, total_fns as u64);
    for u in &units {
        let body = match u {
            WasmUnit::Func(f) => compile_wasm_body(
                &f.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
                &f.body,
                f.return_type.is_some(),
                &fn_indices,
                &wasi_strs,
                &slots,
                print_i64_fn_idx,
            ),
            WasmUnit::Task(t) => compile_wasm_body(&[], &t.body, false, &fn_indices, &wasi_strs, &slots, print_i64_fn_idx),
            WasmUnit::EmptyStart => vec![0x00, 0x0b],
        };
        push_uleb(&mut code_sec, body.len() as u64);
        code_sec.extend_from_slice(&body);
    }
    if !has_explicit_start {
        let mut start_body = vec![0x00];
        if let Some((_, start_unit_idx, has_ret)) = select_wasm_start_target(module) {
            let call_idx = (start_unit_idx + import_offset) as u64;
            start_body.push(0x10);
            push_uleb(&mut start_body, call_idx);
            if has_ret {
                start_body.push(0x1a); // drop
            }
        }
        start_body.push(0x0b);
        push_uleb(&mut code_sec, start_body.len() as u64);
        code_sec.extend_from_slice(&start_body);
    }
    if let Some(fw_slot) = slots.fd_write {
        let pbody = compile_wasi_print_i64_body(fw_slot);
        push_uleb(&mut code_sec, pbody.len() as u64);
        code_sec.extend_from_slice(&pbody);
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

    wasm
}

struct WasmCodegen<'a> {
    fns: &'a HashMap<String, (usize, bool)>,
    wasi_strs: &'a HashMap<String, (u32, u32)>,
    wasi_slots: &'a WasiImportSlots,
    print_i64_idx: Option<u64>,
    str_vars: HashMap<String, String>,
    locals: HashMap<String, u32>,
    extra_locals: u32,
    code: Vec<u8>,
    temp_seq: usize,
    loop_depths: Vec<(usize, usize)>, // (continue_depth_from_top, break_depth_from_top) tracked via block nesting
    nest_depth: usize,
}

impl<'a> WasmCodegen<'a> {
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

    fn emit_block(&mut self, block: &Block) {
        for st in &block.stmts {
            self.emit_stmt(st);
        }
    }

    fn emit_stmt(&mut self, st: &Stmt) {
        match st {
            Stmt::Let { name, value, .. } => {
                if let ExprKind::String(s) = &value.kind {
                    self.str_vars.insert(name.clone(), s.clone());
                }
                let id = self.alloc_local(name);
                self.emit_expr(value);
                self.code.push(0x21); // local.set
                push_uleb(&mut self.code, id as u64);
            }
            Stmt::Assign { target, value, .. } => {
                if let ExprKind::Ident(n) = &target.kind {
                    let id = self.alloc_local(n);
                    self.emit_expr(value);
                    self.code.push(0x21);
                    push_uleb(&mut self.code, id as u64);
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
            Stmt::ForEach { body, .. } => self.emit_block(body),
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
            Stmt::Block(b)
            | Stmt::Structured { body: b, .. }
            | Stmt::Cleanup { body: b, .. } => self.emit_block(b),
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
            Stmt::Send { target, value, .. } => {
                if matches!(&target.kind, ExprKind::Ident(id) if id == "console" || id == "stdout") {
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
                        }
                    } else if let Some(pidx) = self.print_i64_idx {
                        self.emit_expr(value);
                        self.code.push(0x10);
                        push_uleb(&mut self.code, pidx);
                    }
                }
            }
            Stmt::IfLet { .. } => {}
        }
    }

    fn emit_expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Int { raw, .. } => {
                let v = raw.replace('_', "").parse::<i64>().unwrap_or(0);
                self.code.push(0x42);
                push_sleb(&mut self.code, v);
            }
            ExprKind::Bool(b) => {
                self.code.push(0x42);
                push_sleb(&mut self.code, i64::from(*b));
            }
            ExprKind::Ident(s) => {
                if let Some(&id) = self.locals.get(s) {
                    self.code.push(0x20); // local.get
                    push_uleb(&mut self.code, id as u64);
                } else {
                    self.code.extend_from_slice(&[0x42, 0x00]);
                }
            }
            ExprKind::Paren(inner)
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner) => self.emit_expr(inner),
            ExprKind::Unary { op, expr: inner } => match op {
                UnaryOp::Neg => {
                    self.code.extend_from_slice(&[0x42, 0x00]);
                    self.emit_expr(inner);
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
                    BinaryOp::Add => self.code.push(0x7c),
                    BinaryOp::Sub => self.code.push(0x7d),
                    BinaryOp::Mul => self.code.push(0x7e),
                    BinaryOp::Div => self.code.push(0x7f),
                    BinaryOp::Mod => self.code.push(0x81),
                    BinaryOp::Eq => self.code.extend_from_slice(&[0x51, 0xad]),
                    BinaryOp::Ne => self.code.extend_from_slice(&[0x52, 0xad]),
                    BinaryOp::Lt => self.code.extend_from_slice(&[0x53, 0xad]),
                    BinaryOp::Gt => self.code.extend_from_slice(&[0x55, 0xad]),
                    BinaryOp::Le => self.code.extend_from_slice(&[0x57, 0xad]),
                    BinaryOp::Ge => self.code.extend_from_slice(&[0x59, 0xad]),
                    BinaryOp::And => self.code.push(0x83),
                    BinaryOp::Or => self.code.push(0x84),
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
                }
                self.code.extend_from_slice(&[0x42, 0x00]);
            }
            _ => self.code.extend_from_slice(&[0x42, 0x00]),
        }
    }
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

fn compile_wasm_body(
    param_names: &[String],
    block: &Block,
    returns_i64: bool,
    fns: &HashMap<String, (usize, bool)>,
    wasi_strs: &HashMap<String, (u32, u32)>,
    wasi_slots: &WasiImportSlots,
    print_i64_idx: Option<u64>,
) -> Vec<u8> {
    let mut locals = HashMap::new();
    for (i, n) in param_names.iter().enumerate() {
        locals.insert(n.clone(), i as u32);
    }
    let mut cg = WasmCodegen {
        fns,
        wasi_strs,
        wasi_slots,
        print_i64_idx,
        str_vars: HashMap::new(),
        locals,
        extra_locals: 0,
        code: Vec::new(),
        temp_seq: 0,
        loop_depths: Vec::new(),
        nest_depth: 0,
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
    let _ = HashSet::<usize>::new();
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
