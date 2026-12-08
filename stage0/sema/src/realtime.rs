use std::collections::{HashMap, HashSet};

use mulk_ast::*;

const HEAP_APIS: &[&str] = &["alloc", "malloc", "calloc", "realloc", "Box", "Vec", "heap", "newHeap"];
const BLOCKING_LOCK_APIS: &[&str] = &[
    "lock", "mutex", "condvar", "sleep", "wait", "blockOn", "join",
    "withLock", "withRead", "withWrite", "update",
];
const UNBOUNDED_SYSCALL_APIS: &[&str] = &[
    "openFile", "readFile", "writeFile", "dnsLookup", "tcpConnect", "accept", "exec", "spawn",
];
const HARD_RT_BLOCKING_IO_APIS: &[&str] = &[
    "httpGet", "httpPost", "fetch", "pgConnect", "pgQuery", "pgExec", "sqliteOpen", "sqliteExec",
    "redisConnect", "redisGet", "redisSet", "connect",
];
const IMPLICIT_ABORT_APIS: &[&str] = &["panic", "abort", "unwrap", "unreachable"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WcetTarget {
    Arm64AppleDarwin,
    Aarch64LinuxJetson,
    X86_64Linux,
    RiscV32,
    ThumbV8M,
}

#[derive(Debug, Clone, Copy)]
pub struct WcetProfile {
    pub name: &'static str,
    pub stmt_ns: u64,
    pub expr_ns: u64,
    pub loop_iter_ns: u64,
    pub send_ns: u64,
    pub call_overhead_ns: u64,
    pub crypto_ns: u64,
    pub npu_ns: u64,
}

impl WcetTarget {
    pub fn from_triple(target: Option<&str>) -> Self {
        match target.unwrap_or("") {
            t if t.contains("aarch64-linux") || t.contains("jetson") => Self::Aarch64LinuxJetson,
            t if t.contains("x86_64") => Self::X86_64Linux,
            t if t.contains("riscv32") || t.contains("riscv") => Self::RiscV32,
            t if t.contains("thumb") || t.contains("cortex") => Self::ThumbV8M,
            _ if cfg!(all(target_arch = "aarch64", target_os = "linux")) => Self::Aarch64LinuxJetson,
            _ if cfg!(target_arch = "x86_64") => Self::X86_64Linux,
            _ => Self::Arm64AppleDarwin,
        }
    }

    pub fn profile(self) -> WcetProfile {
        match self {
            Self::Arm64AppleDarwin => WcetProfile {
                name: "arm64-apple-darwin",
                stmt_ns: 10,
                expr_ns: 10,
                loop_iter_ns: 5,
                send_ns: 500,
                call_overhead_ns: 150,
                crypto_ns: 2500,
                npu_ns: 1000,
            },
            Self::Aarch64LinuxJetson => WcetProfile {
                name: "aarch64-linux-gnu (Jetson Orin)",
                stmt_ns: 12,
                expr_ns: 12,
                loop_iter_ns: 6,
                send_ns: 650,
                call_overhead_ns: 180,
                crypto_ns: 3200,
                npu_ns: 1200,
            },
            Self::X86_64Linux => WcetProfile {
                name: "x86_64-unknown-linux-gnu",
                stmt_ns: 10,
                expr_ns: 10,
                loop_iter_ns: 5,
                send_ns: 550,
                call_overhead_ns: 150,
                crypto_ns: 2400,
                npu_ns: 1100,
            },
            Self::RiscV32 => WcetProfile {
                name: "riscv32imac-unknown-none-elf",
                stmt_ns: 35,
                expr_ns: 30,
                loop_iter_ns: 20,
                send_ns: 1800,
                call_overhead_ns: 420,
                crypto_ns: 18000,
                npu_ns: 8500,
            },
            Self::ThumbV8M => WcetProfile {
                name: "thumbv8m.main-none-eabihf",
                stmt_ns: 30,
                expr_ns: 25,
                loop_iter_ns: 18,
                send_ns: 1500,
                call_overhead_ns: 380,
                crypto_ns: 14000,
                npu_ns: 7500,
            },
        }
    }
}

pub fn check_realtime(module: &Module, diags: &mut Vec<Diagnostic>) {
    let _ = check_realtime_for_target(module, None, diags);
}

pub fn check_realtime_for_target(
    module: &Module,
    target: Option<&str>,
    diags: &mut Vec<Diagnostic>,
) -> Option<u64> {
    check_realtime_program_for_target(module, &[], target, diags)
}

pub fn check_realtime_program_for_target(
    module: &Module,
    imported: &[Module],
    target: Option<&str>,
    diags: &mut Vec<Diagnostic>,
) -> Option<u64> {
    let empty_wcets = HashMap::new();
    check_realtime_program_with_ffi_for_target(module, imported, target, &[], &empty_wcets, diags)
}

pub fn check_realtime_program_with_ffi_for_target(
    module: &Module,
    imported: &[Module],
    target: Option<&str>,
    c_symbols: &[String],
    c_wcets: &HashMap<String, u64>,
    diags: &mut Vec<Diagnostic>,
) -> Option<u64> {
    let profile = WcetTarget::from_triple(target).profile();
    let mut first_wcet_ns = None;
    let c_symbol_set: HashSet<&str> = c_symbols.iter().map(|s| s.as_str()).collect();
    let mut func_map: HashMap<String, &FuncDecl> = HashMap::new();
    let mut qualified_func_map: HashMap<(String, String), &FuncDecl> = HashMap::new();
    for imp in imported {
        let mod_segs: &[String] = imp
            .path
            .as_ref()
            .map(|p| p.path.as_slice())
            .unwrap_or(&[]);
        let mod_full = mod_segs.join(".");
        let short_mod = mod_segs.last().map(|s| s.as_str()).unwrap_or("");
        for item in &imp.items {
            if let Item::Func(f) = item {
                func_map.insert(f.name.clone(), f);
                if !mod_full.is_empty() {
                    qualified_func_map.insert((mod_full.clone(), f.name.clone()), f);
                    qualified_func_map.insert((short_mod.to_string(), f.name.clone()), f);
                }
            }
        }
    }
    for item in &module.items {
        if let Item::Func(f) = item {
            func_map.insert(f.name.clone(), f);
        }
    }

    for item in &module.items {
        match item {
            Item::Task(t) => {
                if let Some(mem) = &t.memory {
                    if !matches!(mem.as_str(), "noHeap" | "arena" | "heap") {
                        diags.push(
                            Diagnostic::error(
                                "E0408",
                                format!("unknown memory policy `{}` in task `{}` (expected `noHeap`, `arena`, or `heap`)", mem, t.name),
                                t.span,
                            ),
                        );
                    }
                }
                let is_rt = t.every.is_some() || t.memory.as_deref() == Some("noHeap");
                if is_rt {
                    let mut checker = RtChecker {
                        func_map: &func_map,
                        qualified_func_map: &qualified_func_map,
                        c_symbol_set: &c_symbol_set,
                        c_wcets,
                        arena_vars: HashSet::new(),
                        is_hard_rt: t.every.is_some(),
                        profile,
                        diags,
                    };
                    let mut call_stack = Vec::new();
                    let wcet_ns = checker.verify_block(&t.body, &mut call_stack);
                    if first_wcet_ns.is_none() {
                        first_wcet_ns = Some(wcet_ns);
                    }

                    if let Some(every_expr) = &t.every {
                        if let Some(deadline_ns) = parse_time_ns(every_expr) {
                            if wcet_ns > deadline_ns {
                                checker.diags.push(
                                    Diagnostic::error(
                                        "E0407",
                                        format!(
                                            "static WCET estimate ({} ns on `{}`) exceeds `every:` deadline ({} ns) in task `{}`",
                                            wcet_ns, profile.name, deadline_ns, t.name
                                        ),
                                        every_expr.span,
                                    )
                                    .with_hint("reduce loop trip counts, offload heavy work, or widen `every:` deadline"),
                                );
                            }
                        }
                    }
                }
            }
            Item::Func(f) => {
                if let Some(mem) = &f.memory {
                    if !matches!(mem.as_str(), "noHeap" | "arena" | "heap") {
                        diags.push(
                            Diagnostic::error(
                                "E0408",
                                format!("unknown memory policy `{}` in func `{}` (expected `noHeap`, `arena`, or `heap`)", mem, f.name),
                                f.span,
                            ),
                        );
                    }
                }
                if f.memory.as_deref() == Some("noHeap") {
                    let mut arena_vars = HashSet::new();
                    for p in &f.params {
                        if p.ty.name == "StaticArena" {
                            arena_vars.insert(p.name.clone());
                        }
                    }
                    let mut checker = RtChecker {
                        func_map: &func_map,
                        qualified_func_map: &qualified_func_map,
                        c_symbol_set: &c_symbol_set,
                        c_wcets,
                        arena_vars,
                        is_hard_rt: false,
                        profile,
                        diags,
                    };
                    let mut call_stack = vec![f.name.clone()];
                    let _ = checker.verify_block(&f.body, &mut call_stack);
                }
            }
            Item::Impl(im) => {
                for f in &im.methods {
                    if f.memory.as_deref() == Some("noHeap") {
                        let mut arena_vars = HashSet::new();
                        for p in &f.params {
                            if p.ty.name == "StaticArena" {
                                arena_vars.insert(p.name.clone());
                            }
                        }
                        let mut checker = RtChecker {
                            func_map: &func_map,
                            qualified_func_map: &qualified_func_map,
                            c_symbol_set: &c_symbol_set,
                            c_wcets,
                            arena_vars,
                            is_hard_rt: false,
                            profile,
                            diags,
                        };
                        let mut call_stack = vec![f.name.clone()];
                        let _ = checker.verify_block(&f.body, &mut call_stack);
                    }
                }
            }
            Item::Record(_) | Item::Enum(_) | Item::Trait(_) | Item::Test(_) => {}
            Item::Route(rt) => {
                let mut checker = RtChecker {
                    func_map: &func_map,
                    qualified_func_map: &qualified_func_map,
                    c_symbol_set: &c_symbol_set,
                    c_wcets,
                    arena_vars: HashSet::new(),
                    is_hard_rt: false,
                    profile,
                    diags,
                };
                let mut call_stack = vec![rt.path.clone()];
                let _ = checker.verify_block(&rt.body, &mut call_stack);
            }
        }
    }
    first_wcet_ns
}

struct RtChecker<'a> {
    func_map: &'a HashMap<String, &'a FuncDecl>,
    qualified_func_map: &'a HashMap<(String, String), &'a FuncDecl>,
    c_symbol_set: &'a HashSet<&'a str>,
    c_wcets: &'a HashMap<String, u64>,
    arena_vars: HashSet<String>,
    is_hard_rt: bool,
    profile: WcetProfile,
    diags: &'a mut Vec<Diagnostic>,
}

impl<'a> RtChecker<'a> {
    fn verify_block(&mut self, block: &Block, call_stack: &mut Vec<String>) -> u64 {
        let mut cost = 0u64;
        for stmt in &block.stmts {
            cost = cost.saturating_add(self.verify_stmt(stmt, call_stack));
        }
        cost
    }

    fn verify_stmt(&mut self, stmt: &Stmt, call_stack: &mut Vec<String>) -> u64 {
        match stmt {
            Stmt::Let { name, ty, value, .. } => {
                if ty.as_ref().is_some_and(|t| t.name == "StaticArena")
                    || matches!(&value.kind, ExprKind::Call { callee, .. } if call_leaf_name(callee).is_some_and(|n| n == "staticArena" || n == "StaticArena"))
                {
                    self.arena_vars.insert(name.clone());
                }
                10u64.saturating_add(self.verify_expr(value, call_stack))
            }
            Stmt::Assign { target, value, .. } => 10u64
                .saturating_add(self.verify_expr(target, call_stack))
                .saturating_add(self.verify_expr(value, call_stack)),
            Stmt::Send { value, target, .. } => self
                .profile
                .send_ns
                .saturating_add(self.verify_expr(value, call_stack))
                .saturating_add(self.verify_expr(target, call_stack)),
            Stmt::Return { value, .. } => {
                10u64.saturating_add(value.as_ref().map_or(0, |v| self.verify_expr(v, call_stack)))
            }
            Stmt::For {
                start,
                end,
                inclusive,
                body,
                ..
            } => {
                let s_cost = self.verify_expr(start, call_stack);
                let e_cost = self.verify_expr(end, call_stack);
                let trips = match (eval_const_int(start), eval_const_int(end)) {
                    (Some(a), Some(b)) => {
                        let span = if *inclusive { b - a + 1 } else { b - a };
                        if span < 0 {
                            0
                        } else {
                            span as u64
                        }
                    }
                    _ => {
                        self.diags.push(
                            Diagnostic::error(
                                "E0402",
                                "loop bounds in real-time / `noHeap` task must be statically bounded integer constants",
                                end.span,
                            )
                            .with_hint("use constant bounds such as `for i in 0..<16`"),
                        );
                        1
                    }
                };
                let body_cost = self.verify_block(body, call_stack);
                s_cost
                    .saturating_add(e_cost)
                    .saturating_add(trips.saturating_mul(body_cost.saturating_add(self.profile.loop_iter_ns)))
            }
            Stmt::ForEach { iter, body, span, .. } => {
                let it_cost = self.verify_expr(iter, call_stack);
                self.diags.push(
                    Diagnostic::error(
                        "E0402",
                        "dynamic collection `for ... in` loop forbidden in real-time / `noHeap` context",
                        *span,
                    )
                    .with_hint("use constant bounded range `for i in 0..<N` or switch function/task to `memory: heap` or `memory: arena`"),
                );
                let b_cost = self.verify_block(body, call_stack);
                30u64.saturating_add(it_cost).saturating_add(b_cost)
            }
            Stmt::While { cond, body, span } => {
                let c_cost = self.verify_expr(cond, call_stack);
                self.diags.push(
                    Diagnostic::error(
                        "E0402",
                        "unbounded `while` loop forbidden in real-time / `noHeap` task",
                        *span,
                    )
                    .with_hint("use a statically bounded `for i in 0..<N` loop instead"),
                );
                c_cost.saturating_add(self.verify_block(body, call_stack))
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => 1,
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                let c = self.verify_expr(cond, call_stack);
                let t = self.verify_block(then_block, call_stack);
                let e = else_block
                    .as_ref()
                    .map_or(0, |b| self.verify_block(b, call_stack));
                c.saturating_add(t.max(e)).saturating_add(10)
            }
            Stmt::IfLet {
                expr,
                then_block,
                else_block,
                ..
            } => {
                let c = self.verify_expr(expr, call_stack);
                let t = self.verify_block(then_block, call_stack);
                let e = else_block
                    .as_ref()
                    .map_or(0, |b| self.verify_block(b, call_stack));
                c.saturating_add(t.max(e)).saturating_add(15)
            }
            Stmt::Structured {
                kind,
                deadline,
                body,
                span,
            } => {
                if matches!(kind, ConcurrencyKind::Parallel | ConcurrencyKind::Race | ConcurrencyKind::Supervise) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0404",
                            "structured `parallel`/`race`/`supervise` concurrency is forbidden inside hard real-time `every:` / `noHeap` code",
                            *span,
                        )
                        .with_hint("move thread/worker fan-out out of the deterministic control loop or use wait-free `latest ... or ...` / `Channel`"),
                    );
                }
                let d_cost = deadline.as_ref().map_or(0, |d| self.verify_expr(d, call_stack));
                let b_cost = self.verify_block(body, call_stack);
                d_cost.saturating_add(b_cost).saturating_add(25)
            }
            Stmt::Block(b) | Stmt::Cleanup { body: b, .. } => self.verify_block(b, call_stack),
            Stmt::Expr { expr, .. } => self.verify_expr(expr, call_stack),
        }
    }

    fn verify_expr(&mut self, expr: &Expr, call_stack: &mut Vec<String>) -> u64 {
        match &expr.kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::Bool(_)
            | ExprKind::String(_)
            | ExprKind::Ident(_)
            | ExprKind::LeadingDot(_) => 2,
            ExprKind::Closure { body, .. } | ExprKind::Block(body) => self.verify_block(body, call_stack),
            ExprKind::List(items) => items
                .iter()
                .fold(5u64, |acc, it| acc.saturating_add(self.verify_expr(it, call_stack))),
            ExprKind::RecordLit { fields, .. } => fields
                .iter()
                .fold(5u64, |acc, (_, v)| acc.saturating_add(self.verify_expr(v, call_stack))),
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner) => 5u64.saturating_add(self.verify_expr(inner, call_stack)),
            ExprKind::Binary { op, left, right } => {
                if matches!(op, BinaryOp::Div | BinaryOp::Mod) && is_zero_literal(right) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0406",
                            "division/modulo by zero triggers an implicit runtime abort",
                            right.span,
                        )
                        .with_hint("guard divisors with a non-zero check before dividing"),
                    );
                }
                10u64
                    .saturating_add(self.verify_expr(left, call_stack))
                    .saturating_add(self.verify_expr(right, call_stack))
            }
            ExprKind::Member { target, .. }
            | ExprKind::OptionalChain { target, .. } => 5u64.saturating_add(self.verify_expr(target, call_stack)),
            ExprKind::Index { target, index } => 10u64
                .saturating_add(self.verify_expr(target, call_stack))
                .saturating_add(self.verify_expr(index, call_stack)),
            ExprKind::Latest {
                expr: primary,
                fallback,
            }
            | ExprKind::Coalesce {
                opt: primary,
                fallback,
            }
            | ExprKind::OrFail {
                expr: primary,
                err: fallback,
            } => {
                // Wait-free latest-value mailbox read or zero-cost optional unwrap
                let p = self.verify_expr(primary, call_stack);
                let f = self.verify_expr(fallback, call_stack);
                250u64.saturating_add(p.max(f))
            }
            ExprKind::Match { subject, arms } => {
                let s = self.verify_expr(subject, call_stack);
                let arm_max = arms
                    .iter()
                    .map(|a| self.verify_expr(&a.body, call_stack))
                    .max()
                    .unwrap_or(0);
                15u64.saturating_add(s).saturating_add(arm_max)
            }
            ExprKind::Call { callee, args } => {
                let mut total = self.verify_expr(callee, call_stack);
                for arg in args {
                    total = total.saturating_add(self.verify_expr(&arg.value, call_stack));
                }

                let is_arena_alloc = matches!(
                    &callee.kind,
                    ExprKind::Member { target, member }
                        if member == "alloc"
                            && matches!(&target.kind, ExprKind::Ident(v) if self.arena_vars.contains(v))
                );
                let is_own_alloc = matches!(
                    &callee.kind,
                    ExprKind::Member { target, member }
                        if member == "new"
                            && matches!(&target.kind, ExprKind::Ident(v)
                                if matches!(v.as_str(), "Own" | "List" | "Map" | "Set" | "Text" | "TextBuf" | "Bytes"))
                );
                if is_own_alloc {
                    let tname = match &callee.kind {
                        ExprKind::Member { target, .. } => match &target.kind {
                            ExprKind::Ident(v) => v.as_str(),
                            _ => "Own",
                        },
                        _ => "Own",
                    };
                    self.diags.push(
                        Diagnostic::error(
                            "E0401",
                            format!("`{}.new(...)` heap allocation forbidden in `noHeap` / real-time context", tname),
                            callee.span,
                        )
                        .with_hint("use stack variables, fixed arrays, or `StaticArena`, or switch function/task to `memory: heap` or `memory: arena`"),
                    );
                }
                if let Some(name) = call_leaf_name(callee) {
                    if HEAP_APIS.contains(&name) && !is_arena_alloc {
                        self.diags.push(
                            Diagnostic::error(
                                "E0401",
                                format!("heap allocation primitive `{}` forbidden in `noHeap` / real-time context", name),
                                callee.span,
                            )
                            .with_hint("use stack variables, fixed arrays, or `StaticArena`"),
                        );
                    }
                    let is_orm_join = name == "join"
                        && matches!(&callee.kind, ExprKind::Member { target, .. } if format!("{:?}", target).contains("\"from\"") || format!("{:?}", target).contains("\"scoped\""));
                    if BLOCKING_LOCK_APIS.contains(&name) && !is_orm_join {
                        self.diags.push(
                            Diagnostic::error(
                                "E0404",
                                format!("blocking synchronization `{}` forbidden in hard real-time context", name),
                                callee.span,
                            )
                            .with_hint("use `latest ... or ...` or wait-free SPSC channels"),
                        );
                    }
                    if UNBOUNDED_SYSCALL_APIS.contains(&name)
                        || (self.is_hard_rt && HARD_RT_BLOCKING_IO_APIS.contains(&name))
                    {
                        self.diags.push(
                            Diagnostic::error(
                                "E0405",
                                format!("unbounded blocking syscall `{}` forbidden in hard real-time context", name),
                                callee.span,
                            )
                            .with_hint("move blocking I/O to a non-realtime supervisor task"),
                        );
                    }
                    if IMPLICIT_ABORT_APIS.contains(&name) {
                        self.diags.push(
                            Diagnostic::error(
                                "E0406",
                                format!("implicit abort primitive `{}` forbidden in hard real-time context", name),
                                callee.span,
                            )
                            .with_hint("handle errors explicitly using `Optional` or `Result`"),
                        );
                    }

                    // Recursion check + transitive WCET accumulation for local & imported functions
                    let resolved_fn: Option<(String, &FuncDecl)> = match &callee.kind {
                        ExprKind::Ident(fn_name) => self
                            .func_map
                            .get(fn_name.as_str())
                            .copied()
                            .map(|f| (fn_name.clone(), f)),
                        ExprKind::Member { target, member } => {
                            if let ExprKind::Ident(mod_alias) = &target.kind {
                                self.qualified_func_map
                                    .get(&(mod_alias.clone(), member.clone()))
                                    .copied()
                                    .map(|f| (format!("{}.{}", mod_alias, member), f))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    };
                    let is_local_mulk = resolved_fn.is_some();
                    if let Some((call_key, target_fn)) = resolved_fn {
                        let seen: HashSet<&str> = call_stack.iter().map(|s| s.as_str()).collect();
                        if seen.contains(call_key.as_str()) {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0403",
                                    format!("recursion detected calling `{}` inside real-time context", call_key),
                                    callee.span,
                                )
                                .with_hint("replace recursion with a statically bounded `for` loop"),
                            );
                        } else {
                            call_stack.push(call_key);
                            let fn_cost = self.verify_block(&target_fn.body, call_stack);
                            call_stack.pop();
                            total = total.saturating_add(fn_cost);
                        }
                    }

                    if !is_local_mulk {
                        if let Some(&ffi_ns) = self.c_wcets.get(name) {
                            total = total.saturating_add(ffi_ns);
                        } else if self.is_hard_rt && self.c_symbol_set.contains(name) {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0407",
                                    format!(
                                        "unannotated C FFI call `{}` lacks a `@wcet(ns: N)` bound in hard real-time context",
                                        name
                                    ),
                                    callee.span,
                                )
                                .with_hint("annotate `import c` with `@wcet(ns: N)` or move FFI out of the `every:` loop"),
                            );
                        }
                    }

                    let intrinsic_ns = match name {
                        "encrypt" | "seal" | "aeadSeal" => self.profile.crypto_ns,
                        "hash" | "sha256" | "blake3" | "hmac" => self.profile.crypto_ns / 2,
                        "predict" | "matmul" => self.profile.npu_ns,
                        _ => self.profile.call_overhead_ns,
                    };
                    total = total.saturating_add(intrinsic_ns);
                }
                total
            }
        }
    }
}

fn call_leaf_name(callee: &Expr) -> Option<&str> {
    match &callee.kind {
        ExprKind::Ident(s) => Some(s.as_str()),
        ExprKind::Member { member, .. } => Some(member.as_str()),
        _ => None,
    }
}

fn eval_const_int(expr: &Expr) -> Option<i64> {
    match &expr.kind {
        ExprKind::Int { raw, unit: None } => raw.replace('_', "").parse::<i64>().ok(),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr: inner,
        } => eval_const_int(inner).map(|v| -v),
        ExprKind::Paren(inner) => eval_const_int(inner),
        _ => None,
    }
}

fn is_zero_literal(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int { raw, .. } => raw.replace('_', "").parse::<i64>().ok() == Some(0),
        ExprKind::Float { raw, .. } => raw.replace('_', "").parse::<f64>().ok() == Some(0.0),
        ExprKind::Paren(inner) => is_zero_literal(inner),
        _ => false,
    }
}

fn parse_time_ns(expr: &Expr) -> Option<u64> {
    match &expr.kind {
        ExprKind::Int {
            raw,
            unit: Some(unit),
        } => {
            let v = raw.replace('_', "").parse::<u64>().ok()?;
            match unit.as_str() {
                "ns" => Some(v),
                "us" | "Microseconds" => Some(v.saturating_mul(1_000)),
                "ms" | "Milliseconds" => Some(v.saturating_mul(1_000_000)),
                "s" | "Seconds" => Some(v.saturating_mul(1_000_000_000)),
                _ => None,
            }
        }
        ExprKind::Float {
            raw,
            unit: Some(unit),
        } => {
            let v = raw.replace('_', "").parse::<f64>().ok()?;
            let mult = match unit.as_str() {
                "ns" => 1.0,
                "us" | "Microseconds" => 1_000.0,
                "ms" | "Milliseconds" => 1_000_000.0,
                "s" | "Seconds" => 1_000_000_000.0,
                _ => return None,
            };
            if v >= 0.0 {
                Some((v * mult) as u64)
            } else {
                None
            }
        }
        _ => None,
    }
}
